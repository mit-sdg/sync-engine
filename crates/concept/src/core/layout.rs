//! Reads the header and sections of a `.concept` file.

use source::{IndentUnit, Indentation, IndentationProblem, Strings, without_comment};

use super::grammar;
use crate::Position;
use crate::problem::{Problem, ProblemKind, ProblemKind::*};
use crate::recover;
use crate::written::Text;

pub struct Line<'a> {
    pub source: source::Line<'a>,
    pub depth: usize,
    pub bad_indent: bool,
    parsed: &'a str,
}

impl<'a> Line<'a> {
    pub fn parsed_text(&self) -> &'a str {
        self.parsed
    }

    pub fn is_blank(&self) -> bool {
        self.parsed.is_empty()
    }

    pub fn check_depth(&self, expected: usize, problems: &mut Vec<Problem>) {
        if !self.bad_indent
            && let Some(problem) = IndentationProblem::between(self.depth, expected)
        {
            problems.push(ProblemKind::from(problem).at(self.margin()));
        }
    }

    pub fn position(&self, offset: usize) -> Position {
        self.source.position(offset)
    }

    fn margin(&self) -> Position {
        Position {
            line: self.source.number,
            column: 1,
        }
    }
}

fn parsed_text(text: &str) -> &str {
    without_comment(text, Strings::None)
}

fn read_line<'a>(
    source: source::Line<'a>,
    indentation: &mut Indentation,
    first: bool,
    section: Option<SectionName>,
    next_unit: impl FnOnce(&str) -> Option<IndentUnit>,
) -> (Line<'a>, Option<Problem>) {
    let parsed = parsed_text(source.text);
    // At behavior depth, `--` can start a line of prose.
    let has_text = !parsed.is_empty()
        || (matches!(section, Some(SectionName::Actions | SectionName::Queries))
            && indentation
                .unit()
                .is_some_and(|unit| source.recovered_depth(unit) >= 2));
    let (depth, what) = if !source.is_indented() || !has_text {
        (0, None)
    } else if first {
        (0, Some(IndentedFirstLine(parsed.to_owned())))
    } else if matches!(
        section,
        None | Some(SectionName::Purpose | SectionName::Principle)
    ) {
        (0, None)
    } else {
        let indent = indentation.measure(source, || next_unit(parsed));
        (indent.depth, indent.problem.map(ProblemKind::from))
    };
    let line = Line {
        source,
        depth,
        bad_indent: what.is_some(),
        parsed,
    };
    let problem = what.map(|what| what.at(line.margin()));
    (line, problem)
}

fn next_indent<'a>(
    line: &str,
    mut following: impl Iterator<Item = source::Line<'a>>,
) -> Option<IndentUnit> {
    let next = following.find(|line| !parsed_text(line.text).is_empty())?;
    let unit = next.indent_unit()?;
    // An opener at depth one can establish the unit from its child at depth two.
    if line.ends_with(" with")
        && let IndentUnit::Spaces(width) = unit
        && width.get().is_multiple_of(2)
    {
        return IndentUnit::from_spaces(width.get() / 2);
    }
    Some(unit)
}

/// Sections in their required order.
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

/// A section heading and its contents.
pub struct Section<'a> {
    name: SectionName,
    at: Position,
    pub lines: Vec<Line<'a>>,
}

/// A concept's header and sections.
pub struct Layout<'a> {
    pub header: Option<Line<'a>>,
    sections: Vec<Section<'a>>,
}

impl<'a> Layout<'a> {
    pub fn section(&self, name: SectionName) -> Option<&Section<'a>> {
        self.sections(name).next()
    }

    pub fn sections(&self, name: SectionName) -> impl Iterator<Item = &Section<'a>> {
        self.sections
            .iter()
            .filter(move |section| section.name == name)
    }
}

/// Reads a concept's layout.
pub fn read<'a>(source: &'a str, problems: &mut Vec<Problem>) -> Layout<'a> {
    let heading = |text: &str| SectionName::heading(text).or_else(|| recover::line::heading(text));
    let mut lines = source::lines(source)
        .skip_while(|line| parsed_text(line.text).is_empty())
        .peekable();
    let mut indentation = Indentation::default();
    let header = lines
        .next_if(|line| {
            let text = parsed_text(line.text);
            grammar::starts_header(text) || heading(text).is_none()
        })
        .map(|source| {
            let (line, problem) = read_line(source, &mut indentation, true, None, |_| None);
            problems.extend(problem);
            line
        });
    let mut sections: Vec<Section> = Vec::new();
    let mut current: Option<usize> = None;
    let mut previous = None;
    let mut skipping = false;
    let mut first = header.is_none();
    let mut continues_classification = false;
    while let Some(source) = lines.next() {
        let section = current
            .filter(|_| !skipping)
            .map(|index| sections[index].name);
        let indented = source.is_indented();
        if !indented && source.text.starts_with("--") {
            continue;
        }
        let prose = matches!(section, Some(SectionName::Purpose | SectionName::Principle));
        let infer_unit = |text: &str| next_indent(text, lines.clone());
        let first = std::mem::take(&mut first);
        let (line, problem) = read_line(source, &mut indentation, first, section, infer_unit);
        let text = line.parsed_text();
        let behavior_line = matches!(section, Some(SectionName::Actions | SectionName::Queries))
            && !indented
            && (grammar::starts_signature(text) || grammar::starts_directive(text));
        let name = if behavior_line {
            None
        } else if !indented || first {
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
        if state_line {
            indentation.infer_unit(|| infer_unit(text));
        }
        let body = name.is_none() && (line.is_blank() || indented || state_line || behavior_line);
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
                sections[index].lines.push(line);
            } else if !line.is_blank() {
                problems.push(LineOutsideSection.at(line.position(0)));
                skipping = true;
            }
            continue;
        }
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
                Some(index) if matches!(name, SectionName::Purpose | SectionName::Principle) => {
                    index
                }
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

impl Section<'_> {
    pub fn prose(&self) -> Text {
        Text {
            text: prose(&self.lines),
            at: self.at,
        }
    }
}

/// Section prose.
fn prose(lines: &[Line<'_>]) -> String {
    lines
        .split(|line| line.source.text.is_empty())
        .filter(|paragraph| !paragraph.is_empty())
        .map(|paragraph| {
            paragraph
                .iter()
                .map(|line| line.source.text)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}
