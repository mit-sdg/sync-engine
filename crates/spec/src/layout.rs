//! Reads lines, indentation, comments, the header line, and sections.

use crate::errors::{self, Diagnostic, Position};
use crate::hints::one_edit_apart;
use crate::written::Text;

/// One line of a `.concept` file, with its indentation and trailing spaces removed.
pub struct Line {
    /// Line number, starting at 1.
    pub number: usize,
    /// Indentation level: two spaces per level.
    pub depth: usize,
    /// How many leading characters were removed, for columns in messages.
    pub indent: usize,
    /// Whether layout already reported this indentation.
    pub bad_indent: bool,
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
    // An immediate line at the same depth means only the jumped line shifted.
    // Otherwise, keep the shift through siblings until a shallower line.
    let mut previous_jump = false;
    let mut shifts = Vec::new();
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
        } else {
            // Recover tabs as two spaces and other whitespace as one.
            let width = indent + leading.chars().filter(|&c| c == '\t').count();
            let nonstandard = leading.chars().any(|c| c != ' ');
            let written = if nonstandard {
                (width / 2).max(1)
            } else {
                width.div_ceil(2)
            };
            if std::mem::take(&mut previous_jump)
                && shifts.last().is_some_and(|&(start, _)| written == start)
            {
                shifts.pop();
            }
            while shifts.last().is_some_and(|&(start, _)| written < start) {
                shifts.pop();
            }
            let shift = shifts.last().map_or(0, |&(_, shift)| shift);
            let depth = written - shift;
            let next = previous_depth + 1;
            if nonstandard {
                (depth.min(next), Some(errors::tab_in_indentation(at)))
            } else if !indent.is_multiple_of(2) {
                (depth.min(next), Some(errors::odd_indentation(at, indent)))
            } else if depth > next {
                shifts.push((written, written - next));
                previous_jump = true;
                (next, Some(errors::indentation_jump(at)))
            } else {
                (depth, None)
            }
        };
        if !parsed.is_empty() {
            previous_depth = depth;
        }
        (
            Line {
                number,
                depth,
                indent,
                bad_indent: diagnostic.is_some(),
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

    fn heading(text: &str) -> Option<Self> {
        let first = text.split_whitespace().next()?;
        Self::ALL
            .into_iter()
            .find(|name| name.keyword() == first)
            .or_else(|| {
                let lower = text.to_lowercase();
                Self::ALL
                    .into_iter()
                    .find(|name| lower == name.keyword() || one_edit_apart(&lower, name.keyword()))
            })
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
        self.sections(name).next()
    }

    pub fn sections(&self, name: SectionName) -> impl Iterator<Item = &Section> {
        self.sections
            .iter()
            .filter(move |section| section.name == name)
    }
}

/// Reads the header and the sections. Indented lines belong to the section above them.
pub fn read(source: &str, diagnostics: &mut Vec<Diagnostic>) -> Layout {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut lines = read_lines(source)
        .skip_while(|(line, _)| line.is_blank())
        .peekable();
    let header = lines
        .next_if(|(line, _)| SectionName::heading(line.parsed_text()).is_none())
        .map(|(line, diagnostic)| {
            diagnostics.extend(diagnostic);
            line
        });
    let mut sections: Vec<Section> = Vec::new();
    let mut current: Option<usize> = None;
    let mut previous = None;
    let mut skipping = false;
    for (line, diagnostic) in lines {
        let body = line.is_blank() || line.depth > 0;
        if body && skipping {
            continue;
        }
        if body {
            if let Some(index) = current {
                if sections[index].name >= SectionName::State {
                    diagnostics.extend(diagnostic);
                }
                sections[index].lines.push(line);
            } else if !line.is_blank() {
                diagnostics.push(errors::line_outside_section(line.position(0)));
                skipping = true;
            }
            continue;
        }
        diagnostics.extend(diagnostic);
        let at = line.position(0);
        let text = line.parsed_text();
        let name = SectionName::heading(text);
        let keyword = name.map(SectionName::keyword);
        let exact = keyword == Some(text);
        if !exact {
            diagnostics.push(errors::unknown_section(at, text, keyword));
        }
        skipping = name.is_none();
        if let Some(name) = name {
            let existing = sections.iter().position(|section| section.name == name);
            if existing.is_some() {
                if exact {
                    diagnostics.push(errors::duplicate_section(at, name.keyword()));
                }
            } else if previous.is_some_and(|previous| previous > name) {
                diagnostics.push(errors::section_out_of_order(at, name.keyword()));
            }
            current = Some(match existing {
                Some(index) if name != SectionName::State => index,
                _ => {
                    let index = sections.len();
                    sections.push(Section {
                        name,
                        at,
                        lines: Vec::new(),
                    });
                    index
                }
            });
            previous = Some(name);
        }
    }
    let header_at = header
        .as_ref()
        .map_or(Position { line: 1, column: 1 }, |line| line.position(0));
    if header.is_none() {
        diagnostics.push(errors::missing_header(header_at));
    }
    for name in SectionName::ALL {
        if name != SectionName::Queries && !sections.iter().any(|section| section.name == name) {
            diagnostics.push(errors::missing_section(header_at, name.keyword()));
        }
    }
    Layout { header, sections }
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
            at: self
                .lines
                .iter()
                .find(|line| !line.is_blank())
                .map_or(self.at, |line| line.position(0)),
        }
    }
}

/// Prose: lines joined into paragraphs, with blank lines between paragraphs.
fn prose(lines: &[Line]) -> String {
    lines
        .split(|line| line.text.is_empty())
        .filter(|paragraph| !paragraph.is_empty())
        .map(|paragraph| {
            paragraph
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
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

#[cfg(test)]
mod tests {
    use super::{SectionName, read};
    use crate::Kind;

    #[test]
    fn a_misspelled_first_heading_keeps_its_body_when_the_header_is_missing() {
        let source = "purpse\n  Let authors publish drafts.\nprinciple\nstate\nactions\n";
        let reading = crate::read(source);
        let located: Vec<_> = reading
            .diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.at.line, diagnostic.at.column, diagnostic.kind))
            .collect();
        assert_eq!(
            located,
            [(1, 1, Kind::UnknownSection), (1, 1, Kind::MissingHeader)]
        );

        let layout = read(source, &mut Vec::new());
        let purpose = layout.section(SectionName::Purpose).unwrap().prose();
        assert_eq!(purpose.text, "Let authors publish drafts.");
    }
}
