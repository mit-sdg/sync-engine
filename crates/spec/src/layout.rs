//! Reads lines, indentation, comments, the header line, and sections.

use crate::errors::{self, Diagnostic, Position};
use crate::hints;
use crate::written::Text;

/// One line of a `.concept` file, with its indentation and comment removed.
pub struct Line {
    /// Line number, starting at 1.
    pub number: usize,
    /// Indentation level: two spaces per level.
    pub depth: usize,
    /// How many leading characters were removed, for columns in messages.
    pub indent: usize,
    /// The text after the indentation, without its comment or trailing spaces.
    /// Empty for a blank or comment-only line.
    pub text: String,
}

impl Line {
    pub fn is_blank(&self) -> bool {
        self.text.is_empty()
    }

    /// The position of a byte offset within `text`.
    pub fn position(&self, offset: usize) -> Position {
        let before = self.text.get(..offset).unwrap_or(&self.text);
        Position {
            line: self.number,
            column: self.indent + 1 + before.chars().count(),
        }
    }
}

/// Splits `source` into lines and reports indentation problems.
///
/// Blank and comment-only lines keep the depth of the line before them, so they
/// never open or close a block.
fn read_lines(source: &str, diagnostics: &mut Vec<Diagnostic>) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut previous_depth = 0;
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        let content = without_comment(raw).trim_end();
        let text = content.trim_start();
        let leading = &content[..content.len() - text.len()];
        if text.is_empty() {
            lines.push(Line {
                number,
                depth: previous_depth,
                indent: 0,
                text: String::new(),
            });
            continue;
        }
        let at = Position {
            line: number,
            column: 1,
        };
        let indent = leading.chars().count();
        let depth = if leading.chars().any(|c| c != ' ') {
            diagnostics.push(errors::tab_in_indentation(at));
            // Recover tabs as two spaces and other whitespace as one.
            let width: usize = leading.chars().map(|c| if c == '\t' { 2 } else { 1 }).sum();
            (width / 2).max(1)
        } else if !indent.is_multiple_of(2) {
            // Read the line at the next level down if it would otherwise jump.
            diagnostics.push(errors::odd_indentation(at, indent));
            indent.div_ceil(2).min(previous_depth + 1)
        } else {
            let depth = indent / 2;
            if depth > previous_depth + 1 {
                diagnostics.push(errors::indentation_jump(at));
            }
            depth
        };
        previous_depth = depth;
        lines.push(Line {
            number,
            depth,
            indent,
            text: text.to_string(),
        });
    }
    lines
}

fn without_comment(line: &str) -> &str {
    match line.find("--") {
        Some(start) => &line[..start],
        None => line,
    }
}

/// The sections, in the order they must appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionName {
    Purpose,
    Principle,
    State,
    Actions,
    Queries,
}

impl SectionName {
    const ALL: [Self; 5] = [
        Self::Purpose,
        Self::Principle,
        Self::State,
        Self::Actions,
        Self::Queries,
    ];

    fn keyword(self) -> &'static str {
        match self {
            Self::Purpose => "purpose",
            Self::Principle => "principle",
            Self::State => "state",
            Self::Actions => "actions",
            Self::Queries => "queries",
        }
    }

    fn named(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|name| name.keyword() == text)
    }
}

/// A section keyword and the lines indented under it.
pub struct Section {
    name: SectionName,
    at: Position,
    pub lines: Vec<Line>,
}

/// The header line, and the sections in the order they were written.
pub struct Layout {
    pub header: Option<Line>,
    sections: Vec<Section>,
}

impl Layout {
    pub fn section(&self, name: SectionName) -> Option<&Section> {
        self.sections.iter().find(|section| section.name == name)
    }
}

/// Reads the header and the sections. Indented lines belong to the section above them.
pub fn read(source: &str, diagnostics: &mut Vec<Diagnostic>) -> Layout {
    let mut header = None;
    let mut sections: Vec<Section> = Vec::new();
    let mut lines = read_lines(source, diagnostics).into_iter().peekable();
    while lines.peek().is_some_and(Line::is_blank) {
        lines.next();
    }
    let indented_header = lines
        .peek()
        .filter(|line| line.indent > 0 && line.text.split_whitespace().next() == Some("concept"))
        .map(|line| line.number);
    let header_indent_reported = indented_header.is_some_and(|line| {
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.at.line == line)
    });
    if indented_header.is_some() {
        // Report a missing header only if its indentation has not already been reported.
        lines.next();
    }
    let keywords = SectionName::ALL.map(SectionName::keyword);
    for line in lines {
        if line.is_blank() || line.depth > 0 {
            if let Some(section) = sections.last_mut() {
                section.lines.push(line);
            } else if !line.is_blank() {
                diagnostics.push(errors::line_outside_section(line.position(0)));
            }
            continue;
        }
        let name = SectionName::named(&line.text);
        if header.is_none() && indented_header.is_none() && sections.is_empty() && name.is_none() {
            header = Some(line);
            continue;
        }
        let at = line.position(0);
        let name = name.or_else(|| {
            let near = hints::near_section(&line.text, &keywords);
            diagnostics.push(errors::unknown_section(at, &line.text, near));
            // Keep the body of a section whose keyword was misspelled.
            near.and_then(SectionName::named)
        });
        if let Some(name) = name {
            sections.push(Section {
                name,
                at,
                lines: Vec::new(),
            });
        }
    }
    let header_at = header.as_ref().map_or(
        Position {
            line: indented_header.unwrap_or(1),
            column: 1,
        },
        |line| line.position(0),
    );
    if header.is_none() && !header_indent_reported {
        diagnostics.push(errors::missing_header(header_at));
    }
    check_order(&sections, header_at, diagnostics);
    Layout { header, sections }
}

/// Sections appear once each, in order, and all but `queries` are present.
fn check_order(sections: &[Section], header_at: Position, diagnostics: &mut Vec<Diagnostic>) {
    for (index, section) in sections.iter().enumerate() {
        let earlier = &sections[..index];
        if earlier.iter().any(|other| other.name == section.name) {
            diagnostics.push(errors::duplicate_section(
                section.at,
                section.name.keyword(),
            ));
        } else if earlier.iter().any(|other| other.name > section.name) {
            diagnostics.push(errors::section_out_of_order(
                section.at,
                section.name.keyword(),
            ));
        }
    }
    for name in SectionName::ALL {
        if name != SectionName::Queries && !sections.iter().any(|section| section.name == name) {
            diagnostics.push(errors::missing_section(header_at, name.keyword()));
        }
    }
}

impl Section {
    pub fn prose(&self) -> Text {
        Text {
            text: prose(&self.lines),
            at: self.at,
        }
    }

    pub fn raw(&self) -> Text {
        Text {
            text: raw(&self.lines),
            at: self.at,
        }
    }
}

/// Prose: lines joined into paragraphs, with blank lines between paragraphs.
fn prose(lines: &[Line]) -> String {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in lines {
        if line.is_blank() {
            if !current.is_empty() {
                paragraphs.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(&line.text);
        }
    }
    if !current.is_empty() {
        paragraphs.push(current.join(" "));
    }
    paragraphs.join("\n\n")
}

/// Raw text: the lines as written, with indentation relative to the section.
fn raw(lines: &[Line]) -> String {
    let kept: Vec<String> = lines
        .iter()
        .map(|line| {
            if line.is_blank() {
                String::new()
            } else {
                format!("{}{}", "  ".repeat(line.depth.saturating_sub(1)), line.text)
            }
        })
        .collect();
    kept.join("\n").trim_matches('\n').to_string()
}
