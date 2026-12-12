use std::{cmp::Ordering, num::NonZeroUsize};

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

    /// The unit this line can establish at depth one.
    pub fn indent_unit(&self) -> Option<IndentUnit> {
        match self.leading.as_bytes().first()? {
            b' ' if self.leading.bytes().all(|byte| byte == b' ') => {
                IndentUnit::from_spaces(self.leading.len())
            }
            b'\t' if self.leading.bytes().all(|byte| byte == b'\t') => Some(IndentUnit::Tab),
            _ => None,
        }
    }

    /// The depth to use even if the indentation is invalid.
    pub fn recovered_depth(&self, unit: IndentUnit) -> usize {
        if !self.is_indented() {
            return 0;
        }
        let tabs = self.leading.bytes().filter(|&byte| byte == b'\t').count();
        let depth = match unit {
            IndentUnit::Spaces(width) => tabs + (self.leading.chars().count() - tabs) / width,
            IndentUnit::Tab => tabs,
        };
        depth.max(1)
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

/// The indentation used for one level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentUnit {
    Spaces(NonZeroUsize),
    Tab,
}

impl IndentUnit {
    pub fn from_spaces(spaces: usize) -> Option<Self> {
        NonZeroUsize::new(spaces).map(Self::Spaces)
    }

    /// Guesses a unit from the remaining significant lines.
    pub fn guess<'a>(lines: impl Iterator<Item = Line<'a>>) -> Option<Self> {
        let mut indents = lines.filter_map(|line| line.indent_unit());
        // The first usable indent chooses the style if the file mixes both.
        let Self::Spaces(width) = indents.next()? else {
            return Some(Self::Tab);
        };
        let mut divisor = width.get();
        for indent in indents {
            if let Self::Spaces(spaces) = indent {
                let mut remainder = spaces.get();
                while remainder != 0 {
                    (divisor, remainder) = (remainder, divisor % remainder);
                }
            }
        }
        Self::from_spaces(divisor)
    }
}

/// An indentation problem, without diagnostic wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentationProblem {
    Mixed,
    InvalidCharacter,
    NotMultiple { spaces: usize, width: NonZeroUsize },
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
}

impl Indentation {
    /// The unit established so far, if any.
    pub fn unit(&self) -> Option<IndentUnit> {
        self.unit
    }

    /// Recovers a unit when none has been established.
    pub fn infer_unit(&mut self, infer: impl FnOnce() -> Option<IndentUnit>) {
        if self.unit.is_none() {
            self.unit = infer();
        }
    }

    /// Measures a significant line. The fallback recovers the unit when the
    /// first indent is invalid and the reader can infer it from another line.
    pub fn measure(
        &mut self,
        line: Line<'_>,
        fallback: impl FnOnce() -> Option<IndentUnit>,
    ) -> Indent {
        if !line.is_indented() {
            return Indent::default();
        }
        let written = line.indent_unit();
        let established = self.unit;
        self.infer_unit(|| written.or_else(fallback));
        let problem = match (written, self.unit) {
            (None, _)
                if line
                    .leading
                    .bytes()
                    .any(|byte| !matches!(byte, b' ' | b'\t')) =>
            {
                Some(IndentationProblem::InvalidCharacter)
            }
            (None, _)
            | (Some(IndentUnit::Tab), Some(IndentUnit::Spaces(_)))
            | (Some(IndentUnit::Spaces(_)), Some(IndentUnit::Tab)) => {
                Some(IndentationProblem::Mixed)
            }
            (Some(IndentUnit::Spaces(spaces)), Some(IndentUnit::Spaces(width)))
                if !spaces.get().is_multiple_of(width.get()) =>
            {
                Some(IndentationProblem::NotMultiple {
                    spaces: spaces.get(),
                    width,
                })
            }
            _ => None,
        };
        Indent {
            depth: established
                .or(written)
                .map_or(1, |unit| line.recovered_depth(unit)),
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
