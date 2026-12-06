//! Reads lines, indentation, comments, the header line, and sections.

use crate::errors::{self, Diagnostic, Position};
use crate::hints;
use crate::written::Text;

/// One line of a `.concept` file, with its indentation and trailing spaces removed.
pub struct Line {
    /// Line number, starting at 1.
    pub number: usize,
    /// Indentation level: two spaces per level.
    pub depth: usize,
    /// How many leading characters were removed, for columns in messages.
    pub indent: usize,
    /// The full text after the indentation.
    pub text: String,
}

impl Line {
    pub fn parsed_text(&self) -> &str {
        without_comment(&self.text)
    }

    /// Blank for indentation and parsed sections.
    pub fn is_blank(&self) -> bool {
        self.parsed_text().is_empty()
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

/// Reads indentation with each line so diagnostics can be skipped with discarded lines.
fn read_lines(source: &str) -> impl Iterator<Item = (Line, Option<Diagnostic>)> {
    let mut first = true;
    let mut previous_depth = 0;
    source.lines().enumerate().map(move |(index, raw)| {
        let number = index + 1;
        let content = raw.trim_end();
        let text = content.trim_start();
        let parsed = without_comment(text);
        let leading = &content[..content.len() - text.len()];
        let at = Position {
            line: number,
            column: 1,
        };
        let indent = leading.chars().count();
        let (depth, diagnostic) = if parsed.is_empty() {
            (0, None)
        } else if std::mem::take(&mut first) {
            (
                0,
                (indent > 0).then(|| errors::indented_first_line(at, parsed)),
            )
        } else if leading.chars().any(|c| c != ' ') {
            // Recover tabs as two spaces and other whitespace as one.
            let width: usize = leading.chars().map(|c| if c == '\t' { 2 } else { 1 }).sum();
            ((width / 2).max(1), Some(errors::tab_in_indentation(at)))
        } else if !indent.is_multiple_of(2) {
            // Read the line at the next level down if it would otherwise jump.
            (
                indent.div_ceil(2).min(previous_depth + 1),
                Some(errors::odd_indentation(at, indent)),
            )
        } else {
            let depth = indent / 2;
            (
                depth,
                (depth > previous_depth + 1).then(|| errors::indentation_jump(at)),
            )
        };
        if !parsed.is_empty() {
            previous_depth = depth;
        }
        (
            Line {
                number,
                depth,
                indent,
                text: text.into(),
            },
            diagnostic,
        )
    })
}

fn without_comment(line: &str) -> &str {
    match line.find("--") {
        Some(start) => line[..start].trim_end(),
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
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut lines = read_lines(source)
        .skip_while(|(line, _)| line.is_blank())
        .peekable();
    let keywords = SectionName::ALL.map(SectionName::keyword);
    let header = lines
        .next_if(|(line, _)| hints::near_section(line.parsed_text(), &keywords).is_none())
        .map(|(line, diagnostic)| {
            diagnostics.extend(diagnostic);
            line
        });
    let mut sections: Vec<Section> = Vec::new();
    let mut skipping = false;
    for (line, diagnostic) in lines {
        let body = line.is_blank() || line.depth > 0;
        if body && skipping {
            continue;
        }
        diagnostics.extend(diagnostic);
        if body {
            if let Some(section) = sections.last_mut() {
                section.lines.push(line);
            } else if !line.is_blank() {
                diagnostics.push(errors::line_outside_section(line.position(0)));
                skipping = true;
            }
            continue;
        }
        let at = line.position(0);
        let text = line.parsed_text();
        let name = SectionName::named(text).or_else(|| {
            let near = hints::near_section(text, &keywords);
            diagnostics.push(errors::unknown_section(at, text, near));
            // Keep the body of a section whose keyword was misspelled.
            near.and_then(SectionName::named)
        });
        skipping = name.is_none();
        if let Some(name) = name {
            sections.push(Section {
                name,
                at,
                lines: Vec::new(),
            });
        }
    }
    let header_at = header
        .as_ref()
        .map_or(Position { line: 1, column: 1 }, |line| line.position(0));
    if header.is_none() {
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
        if line.text.is_empty() {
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

/// Raw text: comments removed, with indentation relative to the section.
fn raw(lines: &[Line]) -> String {
    let kept: Vec<String> = lines
        .iter()
        .map(|line| {
            let text = line.parsed_text();
            if text.is_empty() {
                String::new()
            } else {
                format!("{}{text}", "  ".repeat(line.depth.saturating_sub(1)))
            }
        })
        .collect();
    kept.join("\n").trim_matches('\n').to_string()
}
