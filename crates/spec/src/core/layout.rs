//! Reads lines, indentation, comments, the header line, and sections.

use crate::Position;
use crate::problem::{Problem, ProblemKind::*};
use crate::recover;
use crate::written::Text;

/// One line of a `.concept` file, with trailing spaces removed.
pub struct Line {
    /// Line number, starting at 1.
    pub number: usize,
    /// Written indentation in levels, estimated for bad indentation.
    pub depth: usize,
    leading: String,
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
            column: self.leading.chars().count() + 1 + before.chars().count(),
        }
    }
}

#[derive(Default)]
struct Indentation {
    unit: Option<usize>,
    seen: bool,
}

/// Reads indentation with each line so problems can be skipped with discarded lines.
fn read_line(
    number: usize,
    raw: &str,
    indentation: &mut Indentation,
    first: bool,
    skip_indent: bool,
    next_unit: impl FnOnce(&str) -> Option<usize>,
) -> (Line, Option<Problem>) {
    let content = raw.trim_end();
    let text = content.trim_start();
    let leading = &content[..content.len() - text.len()];
    let indent = leading.chars().count();
    let parsed = without_comment(text);
    let (depth, what) = if indent == 0 || parsed.is_empty() {
        (0, None)
    } else if first {
        // The header belongs at the margin, so it cannot establish an indent level.
        (0, Some(IndentedFirstLine(parsed.to_owned())))
    } else if skip_indent {
        (0, None)
    } else {
        let non_space = leading.chars().any(|c| c != ' ');
        let first_indent =
            !std::mem::replace(&mut indentation.seen, true) && indentation.unit.is_none();
        if first_indent {
            indentation.unit = if !non_space && matches!(indent, 2 | 4) {
                Some(indent)
            } else {
                next_unit(parsed)
            };
        }
        let width = indentation.unit.unwrap_or(2);
        let what = if non_space {
            Some(TabInIndentation(width))
        } else if first_indent && !matches!(indent, 2 | 4) {
            Some(IndentationUnit(indent))
        } else if !indent.is_multiple_of(width) {
            Some(OddIndentation(indent, width))
        } else {
            None
        };
        let depth = if what.is_some() {
            recover::structure::indentation(leading, indent, width)
        } else {
            indent / width
        };
        (depth, what)
    };
    (
        Line {
            number,
            depth,
            leading: leading.into(),
            bad_indent: what.is_some(),
            text: text.into(),
        },
        what.map(|what| {
            what.at(Position {
                line: number,
                column: 1,
            })
        }),
    )
}

fn next_indent<'a>(line: &str, following: impl Iterator<Item = (usize, &'a str)>) -> Option<usize> {
    let raw = following
        .map(|(_, raw)| raw)
        .find(|raw| !without_comment(raw.trim()).is_empty())?;
    let text = raw.trim_start();
    let leading = &raw[..raw.len() - text.len()];
    if !leading.bytes().all(|c| c == b' ') {
        return None;
    }
    let width = leading.len();
    // A first opener at the wrong depth normally has its first field next.
    let level = if line.ends_with(" with") && matches!(width, 4 | 8) {
        width / 2
    } else {
        width
    };
    matches!(level, 2 | 4).then_some(level)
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
    unit: usize,
}

impl Layout {
    pub fn section(&self, name: SectionName) -> Option<&Section> {
        self.sections(name).next()
    }

    pub fn raw(&self, name: SectionName) -> Option<Text> {
        self.section(name).map(|section| section.raw(self.unit))
    }

    pub fn sections(&self, name: SectionName) -> impl Iterator<Item = &Section> {
        self.sections
            .iter()
            .filter(move |section| section.name == name)
    }
}

/// Reads the header and the sections. Indented lines belong to the section above them.
pub fn read(source: &str, problems: &mut Vec<Problem>) -> Layout {
    let heading = |text: &str| SectionName::heading(text).or_else(|| recover::line::heading(text));
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut lines = source
        .lines()
        .enumerate()
        .skip_while(|(_, raw)| without_comment(raw.trim()).is_empty())
        .peekable();
    let mut indentation = Indentation::default();
    let header = lines
        .next_if(|(_, raw)| {
            let text = without_comment(raw.trim());
            super::grammar::starts_header(text) || heading(text).is_none()
        })
        .map(|(index, raw)| {
            let (line, problem) =
                read_line(index + 1, raw, &mut indentation, true, false, |_| None);
            problems.extend(problem);
            line
        });
    let mut sections: Vec<Section> = Vec::new();
    let mut current: Option<usize> = None;
    let mut previous = None;
    let mut skipping = false;
    let mut first = header.is_none();
    let mut raw_depth = 0;
    let mut continues_classification = false;
    while let Some((index, raw)) = lines.next() {
        let section = current
            .filter(|_| !skipping)
            .map(|index| sections[index].name);
        let raw_section = matches!(section, Some(SectionName::Actions | SectionName::Queries));
        if raw.starts_with("--") && !raw_section {
            continue;
        }
        let prose = matches!(section, Some(SectionName::Purpose | SectionName::Principle));
        let infer_unit = |text: &str| next_indent(text, lines.clone());
        let first = std::mem::take(&mut first);
        let (line, problem) = read_line(
            index + 1,
            raw,
            &mut indentation,
            first,
            prose || section.is_none(),
            infer_unit,
        );
        let text = line.parsed_text();
        let indented = !line.leading.is_empty();
        let name = if !indented || first {
            heading(text)
        } else if prose {
            SectionName::heading(text)
        } else {
            None
        };
        if let Some(name) = name
            && indented
            && prose
        {
            problems.push(IndentedSection(name.keyword()).at(line.position(0)));
        }
        let in_state = section == Some(SectionName::State);
        let first_word = text.split_whitespace().next();
        let capitalized = text.starts_with(char::is_uppercase);
        let rule = text.starts_with("Rule:");
        let state_line = in_state
            && !indented
            && name.is_none()
            && (matches!(
                first_word,
                Some("a" | "an" | "unique" | "is" | "or" | "and")
            ) || rule
                || (capitalized && continues_classification));
        if state_line && !indentation.seen && indentation.unit.is_none() {
            indentation.unit = infer_unit(text);
        }
        let body = name.is_none() && (line.is_blank() || indented || state_line);
        if body {
            if skipping {
                continue;
            }
            if let Some(index) = current {
                problems.extend(problem);
                if in_state && !line.is_blank() {
                    continues_classification = (text.ends_with(" is") || text.ends_with(','))
                        && (super::grammar::starts_classification(text)
                            || (capitalized && continues_classification && !rule)
                            || first_word == Some("is"));
                }
                if raw_section && !line.is_blank() {
                    if line.depth > raw_depth + 1 && !line.bad_indent {
                        problems.push(IndentedTooFar(line.depth - raw_depth - 1).at(Position {
                            line: line.number,
                            column: 1,
                        }));
                    }
                    raw_depth = line.depth;
                }
                sections[index].lines.push(line);
            } else if !line.is_blank() {
                problems.push(LineOutsideSection.at(line.position(0)));
                skipping = true;
            }
            continue;
        }
        raw_depth = 0;
        continues_classification = false;
        problems.extend(problem);
        let at = line.position(0);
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
    Layout {
        header,
        sections,
        unit: indentation.unit.unwrap_or(2),
    }
}

impl Section {
    pub fn prose(&self) -> Text {
        Text {
            text: prose(&self.lines),
            at: self.at,
        }
    }

    fn raw(&self, unit: usize) -> Text {
        Text {
            text: raw(&self.lines, unit),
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
fn raw(lines: &[Line], unit: usize) -> String {
    let kept: Vec<String> = lines
        .iter()
        .map(|line| {
            let text = line.parsed_text();
            if text.is_empty() {
                String::new()
            } else {
                let indent = line.leading.strip_prefix('\t').unwrap_or_else(|| {
                    let first_level = line
                        .leading
                        .char_indices()
                        .nth(unit)
                        .map_or(line.leading.len(), |(index, _)| index);
                    &line.leading[first_level..]
                });
                format!("{indent}{text}")
            }
        })
        .collect();
    kept.join("\n").trim_matches('\n').to_string()
}
