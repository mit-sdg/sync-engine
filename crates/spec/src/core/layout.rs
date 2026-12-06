//! Reads lines, indentation, comments, the header line, and sections.

use crate::Position;
use crate::problem::{Problem, ProblemKind::*};
use crate::written::Text;

/// One line of a `.concept` file, with its indentation and trailing spaces removed.
pub struct Line {
    /// Line number, starting at 1.
    pub number: usize,
    /// Written indentation: two spaces per level, estimated for bad indentation.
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

/// Reads indentation with each line so problems can be skipped with discarded lines.
fn read_lines(
    source: &str,
    estimate: fn(&str, usize) -> usize,
) -> impl Iterator<Item = (Line, Option<Problem>)> {
    let mut first = true;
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
        let (depth, problem) = if parsed.is_empty() {
            (0, None)
        } else if std::mem::take(&mut first) {
            (
                0,
                (indent > 0).then(|| IndentedFirstLine(parsed.to_owned()).at(at)),
            )
        } else {
            let what = if leading.chars().any(|c| c != ' ') {
                Some(TabInIndentation)
            } else if !indent.is_multiple_of(2) {
                Some(OddIndentation(indent))
            } else {
                None
            };
            match what {
                Some(what) => (estimate(leading, indent), Some(what.at(at))),
                None => (indent / 2, None),
            }
        };
        (
            Line {
                number,
                depth,
                indent,
                bad_indent: problem.is_some(),
                text: text.into(),
            },
            problem,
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
    const HEADINGS: [(Self, &'static str); 5] = [
        (Self::Purpose, "purpose"),
        (Self::Principle, "principle"),
        (Self::State, "state"),
        (Self::Actions, "actions"),
        (Self::Queries, "queries"),
    ];

    pub fn all() -> impl Iterator<Item = Self> {
        Self::HEADINGS.into_iter().map(|(name, _)| name)
    }

    pub fn keyword(self) -> &'static str {
        Self::HEADINGS[self as usize].1
    }

    fn heading(text: &str) -> Option<Self> {
        Self::all().find(|name| name.keyword() == text)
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
pub fn read(
    source: &str,
    problems: &mut Vec<Problem>,
    recover_heading: fn(&str) -> Option<SectionName>,
    estimate_indent: fn(&str, usize) -> usize,
) -> Layout {
    let heading = |text: &str| SectionName::heading(text).or_else(|| recover_heading(text));
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut lines = read_lines(source, estimate_indent)
        .skip_while(|(line, _)| line.is_blank())
        .peekable();
    let header = lines
        .next_if(|(line, _)| {
            let text = line.parsed_text();
            super::grammar::starts_header(text) || heading(text).is_none()
        })
        .map(|(line, problem)| {
            problems.extend(problem);
            line
        });
    let mut sections: Vec<Section> = Vec::new();
    let mut current: Option<usize> = None;
    let mut previous = None;
    let mut skipping = false;
    for (line, problem) in lines {
        let text = line.parsed_text();
        let state_line = !skipping
            && current.is_some_and(|index| sections[index].name == SectionName::State)
            && (matches!(text.split_whitespace().next(), Some("a" | "an" | "unique"))
                || text.starts_with("Rule:"));
        let body = line.is_blank() || line.depth > 0 || state_line;
        if body {
            if skipping {
                continue;
            }
            if let Some(index) = current {
                if sections[index].name >= SectionName::State {
                    problems.extend(problem);
                }
                sections[index].lines.push(line);
            } else if !line.is_blank() {
                problems.push(LineOutsideSection.at(line.position(0)));
                skipping = true;
            }
            continue;
        }
        problems.extend(problem);
        let at = line.position(0);
        let name = heading(text);
        let keyword = name.map(SectionName::keyword);
        let exact = keyword == Some(text);
        if !exact {
            problems.push(UnknownSection(text.to_owned(), keyword).at(at));
        }
        skipping = name.is_none();
        if let Some(name) = name {
            let existing = sections.iter().position(|section| section.name == name);
            if existing.is_some() && exact {
                problems.push(DuplicateSection(name.keyword()).at(at));
            } else if existing.is_none() && previous.is_some_and(|previous| previous > name) {
                problems.push(SectionOutOfOrder(name.keyword()).at(at));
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
        problems.push(MissingHeader.at(header_at));
    }
    for name in SectionName::all() {
        if name != SectionName::Queries && !sections.iter().any(|section| section.name == name) {
            problems.push(MissingSection(name.keyword()).at(header_at));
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
