use std::cmp::Ordering;

use crate::Position;

/// A physical source line with its text trimmed.
#[derive(Clone, Copy, Debug)]
pub struct Line<'a> {
    pub number: usize,
    pub text: &'a str,
    leading: &'a str,
}

impl Line<'_> {
    pub fn is_indented(&self) -> bool {
        !self.leading.is_empty()
    }

    /// Counts the leading spaces, or returns `None` for other whitespace.
    pub fn spaces(&self) -> Option<usize> {
        self.leading
            .bytes()
            .all(|c| c == b' ')
            .then_some(self.leading.len())
    }

    /// The depth to use even if the indentation is invalid.
    pub fn recovered_depth(&self, unit: IndentUnit) -> usize {
        if !self.is_indented() {
            return 0;
        }
        let tabs = self.leading.bytes().filter(|&c| c == b'\t').count();
        (tabs + (self.leading.chars().count() - tabs) / unit.spaces()).max(1)
    }

    /// The position at a byte offset into the trimmed text, or its end if invalid.
    pub fn position(&self, offset: usize) -> Position {
        let before = self.text.get(..offset).unwrap_or(self.text);
        Position {
            line: self.number,
            column: self.leading.chars().count() + 1 + before.chars().count(),
        }
    }
}

/// Splits text into numbered lines, ignoring an initial byte order mark.
pub fn lines(source: &str) -> impl Iterator<Item = Line<'_>> + Clone {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    source.lines().enumerate().map(|(index, raw)| {
        let content = raw.trim_end();
        let text = content.trim_start();
        Line {
            number: index + 1,
            text,
            leading: &content[..content.len() - text.len()],
        }
    })
}

/// The number of spaces in an indentation level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentUnit {
    Two = 2,
    Four = 4,
}

impl IndentUnit {
    pub fn from_spaces(spaces: usize) -> Option<Self> {
        match spaces {
            2 => Some(Self::Two),
            4 => Some(Self::Four),
            _ => None,
        }
    }

    pub fn spaces(self) -> usize {
        self as usize
    }
}

/// An indentation problem, without diagnostic wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentationProblem {
    NonSpace(IndentUnit),
    InvalidUnit(usize),
    NotMultiple(usize, IndentUnit),
    TooFar(usize),
    TooLittle(usize),
}

impl IndentationProblem {
    /// Compares the written depth with the depth expected by the reader.
    pub fn between(written: usize, expected: usize) -> Option<Self> {
        match written.cmp(&expected) {
            Ordering::Greater => Some(Self::TooFar(written - expected)),
            Ordering::Less => Some(Self::TooLittle(expected - written)),
            Ordering::Equal => None,
        }
    }
}

/// The depth and any problem found when measuring a line's indentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Indent {
    pub depth: usize,
    pub problem: Option<IndentationProblem>,
}

/// Tracks the indentation unit across a file's significant lines.
#[derive(Default)]
pub struct Indentation {
    unit: Option<IndentUnit>,
    seen: bool,
}

impl Indentation {
    /// The unit established so far, if any.
    pub fn unit(&self) -> Option<IndentUnit> {
        self.unit
    }

    /// Recovers a unit before any indented line has been measured.
    pub fn infer_unit(&mut self, infer: impl FnOnce() -> Option<IndentUnit>) {
        if !self.seen && self.unit.is_none() {
            self.unit = infer();
        }
    }

    /// Measures a significant line. The fallback is used only for an invalid
    /// first indent; without a recovered unit, measurements use two spaces.
    pub fn measure(
        &mut self,
        line: Line<'_>,
        fallback: impl FnOnce() -> Option<IndentUnit>,
    ) -> Indent {
        if !line.is_indented() {
            return Indent::default();
        }
        let spaces = line.spaces();
        let first_indent = !std::mem::replace(&mut self.seen, true) && self.unit.is_none();
        if first_indent {
            self.unit = spaces.and_then(IndentUnit::from_spaces).or_else(fallback);
        }
        let unit = self.unit.unwrap_or(IndentUnit::Two);
        let problem = match spaces {
            None => Some(IndentationProblem::NonSpace(unit)),
            Some(spaces) if first_indent && IndentUnit::from_spaces(spaces).is_none() => {
                Some(IndentationProblem::InvalidUnit(spaces))
            }
            Some(spaces) if !spaces.is_multiple_of(unit.spaces()) => {
                Some(IndentationProblem::NotMultiple(spaces, unit))
            }
            _ => None,
        };
        Indent {
            depth: line.recovered_depth(unit),
            problem,
        }
    }
}

/// Whether the text being scanned for comments has string literals.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Strings {
    None,
    DoubleQuoted,
}

/// Removes a trailing `--` comment, respecting backslash escapes in strings.
pub fn without_comment(line: &str, strings: Strings) -> &str {
    let mut characters = line.char_indices().peekable();
    let mut in_string = false;
    while let Some((start, character)) = characters.next() {
        match character {
            '"' if strings == Strings::DoubleQuoted => in_string = !in_string,
            '\\' if in_string => {
                characters.next();
            }
            '-' if !in_string && characters.peek().is_some_and(|&(_, next)| next == '-') => {
                return line[..start].trim_end();
            }
            _ => {}
        }
    }
    line
}
