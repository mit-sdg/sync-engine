//! Reads state line forms, then builds the blocks at the chosen depths.

mod structure;
mod wrap;

use crate::errors::{self, Diagnostic, Hint, Position};
use crate::layout::{Line, Section};
use crate::written::{Collection, Count, FieldKind, Member, Text, TopLevel, Unrecognized};
use crate::{grammar, hints};

use self::structure::{Block, BlockCorrection, Facts, Form};

#[derive(PartialEq, Eq)]
struct Forms {
    top: Option<TopLevel>,
    member: Option<Member>,
}

impl Forms {
    fn parse(text: &str, at: &dyn Fn(usize) -> Position) -> Option<Self> {
        let top = grammar::top_line(text, at);
        let member = grammar::member_line(text, at);
        (top.is_some() || member.is_some()).then_some(Self { top, member })
    }

    fn facts(&self, facts: &mut Facts) {
        facts.top = self.top.as_ref().map(|top| match top {
            TopLevel::Declaration(declaration) => Form::Block {
                scope: match declaration.count {
                    Count::One | Count::Optional if declaration.words.len() == 1 => Block::Other,
                    _ => Block::Collection,
                },
                with: declaration.with,
            },
            _ => Form::Leaf,
        });
        facts.member = self.member.as_ref().map(|member| match member {
            Member::Field(field) => match field.kind {
                FieldKind::Collection {
                    collection: Collection::Set,
                    ..
                } => Form::Block {
                    scope: Block::Collection,
                    with: field.with,
                },
                FieldKind::Collection {
                    collection: Collection::Seq,
                    ..
                } if field.with => Form::SeqFieldBlock,
                _ => Form::Leaf,
            },
            _ => Form::Leaf,
        });
        facts.needs_collection = match &self.member {
            Some(Member::Unique(_)) => true,
            Some(Member::Field(field)) => field.unique,
            _ => false,
        };
    }
}

enum Parsed {
    Recognized(Box<Forms>, Option<(Position, Hint)>),
    Unrecognized(Vec<Forms>),
}

impl Parsed {
    fn repair(text: &str, at: &dyn Fn(usize) -> Position, depth: usize) -> Self {
        // An edit must parse in the written position. A top-level reading
        // cannot outrank a repair to a field inside a block.
        match hints::repair(text, at, |text, at| {
            if depth <= 1 {
                grammar::top_line(text, at).map(|top| Forms {
                    top: Some(top),
                    member: None,
                })
            } else {
                grammar::member_line(text, at).map(|member| Forms {
                    top: None,
                    member: Some(member),
                })
            }
        }) {
            Ok(repair) => Self::Recognized(Box::new(repair.reading), Some((at(0), repair.hint))),
            Err(readings) => Self::Unrecognized(readings),
        }
    }
}

struct StateLine<'a> {
    line: &'a Line,
    text: String,
    parsed: Parsed,
}

impl StateLine<'_> {
    fn facts(&self) -> Facts {
        let mut facts = Facts {
            written: self.line.depth,
            reported: self.line.bad_indent,
            top: None,
            member: None,
            needs_collection: false,
            ends_with: self.text.ends_with(" with"),
        };
        if let Parsed::Recognized(forms, _) = &self.parsed {
            forms.facts(&mut facts);
        }
        facts
    }
}

pub fn read<'a>(
    sections: impl Iterator<Item = &'a Section>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<TopLevel> {
    let mut state = Vec::new();
    for section in sections {
        let significant: Vec<_> = section
            .lines
            .iter()
            .filter(|line| !line.is_blank())
            .collect();
        let lines = wrap::read(&significant);
        let facts: Vec<_> = lines.iter().map(StateLine::facts).collect();
        let depths = structure::choose(&facts);
        let placements = lines.into_iter().zip(&depths).enumerate();
        let mut reader = Reader {
            diagnostics,
            facts: &facts,
            depths: &depths,
        };
        let mut lines = placements.peekable();
        while let Some((index, (line, _))) = lines.next() {
            state.push(reader.read_line(index, line, None, &mut lines));
        }
    }
    state
}

type Placements<'a> = std::iter::Peekable<
    std::iter::Enumerate<
        std::iter::Zip<std::vec::IntoIter<StateLine<'a>>, std::slice::Iter<'a, usize>>,
    >,
>;

trait ReadForm: Sized {
    fn select(forms: Forms) -> Option<Self>;
    fn attach(&mut self, members: Vec<Member>);
    fn unrecognized(line: Unrecognized<Self>) -> Self;
}

impl ReadForm for TopLevel {
    fn select(forms: Forms) -> Option<Self> {
        forms.top
    }

    fn attach(&mut self, members: Vec<Member>) {
        if let Self::Declaration(declaration) = self {
            declaration.members = members;
        }
    }

    fn unrecognized(line: Unrecognized<Self>) -> Self {
        Self::Unrecognized(line)
    }
}

impl ReadForm for Member {
    fn select(forms: Forms) -> Option<Self> {
        forms.member
    }

    fn attach(&mut self, members: Vec<Member>) {
        if let Self::Field(field) = self {
            field.members = members;
        }
    }

    fn unrecognized(line: Unrecognized<Self>) -> Self {
        Self::Unrecognized(line)
    }
}

struct Reader<'a> {
    diagnostics: &'a mut Vec<Diagnostic>,
    facts: &'a [Facts],
    depths: &'a [usize],
}

impl Reader<'_> {
    fn read_line<T: ReadForm>(
        &mut self,
        index: usize,
        line: StateLine<'_>,
        parent: Option<Block>,
        lines: &mut Placements<'_>,
    ) -> T {
        let depth = self.depths[index];
        let fact = self.facts[index];
        let form = fact.form(depth);
        let misplaced = fact.misplaced(parent);
        let at = line.line.position(0);
        let mut readings = Vec::new();
        let reading = match line.parsed {
            Parsed::Recognized(forms, hint) => {
                if let Some((edited, hint)) = hint {
                    self.diagnostics.push(errors::unrecognized_line(
                        edited,
                        depth == 1,
                        Some(hint),
                    ));
                }
                let found = T::select(*forms);
                if misplaced {
                    readings.extend(found);
                    None
                } else {
                    found
                }
            }
            Parsed::Unrecognized(possible) => {
                readings.extend(possible.into_iter().filter_map(T::select));
                self.reject(at, &line.text, depth);
                None
            }
        };
        if !fact.reported && structure::starts_move(self.facts, index, self.depths) {
            self.diagnostics.push(errors::moved_indentation(
                Position {
                    line: at.line,
                    column: 1,
                },
                fact.written,
                depth,
            ));
        }
        if misplaced {
            self.reject(at, &line.text, depth);
        }
        let has_children = lines.peek().is_some_and(|(_, (_, next))| **next > depth);
        if let Some(correction) = form.correction(has_children) {
            self.diagnostics.push(match correction {
                BlockCorrection::EmptyWith => errors::empty_with(at),
                BlockCorrection::MissingWith => errors::missing_with(at),
                BlockCorrection::SeqFieldBlock => errors::seq_field_block(at),
            });
        }
        let mut members = Vec::new();
        while let Some((child, (line, _))) = lines.next_if(|(_, (_, next))| **next > depth) {
            members.push(self.read_line(child, line, form.block(), lines));
        }
        if let Some(mut reading) = reading {
            reading.attach(members);
            reading
        } else {
            T::unrecognized(Unrecognized {
                text: Text {
                    text: line.text,
                    at,
                },
                readings,
                members,
            })
        }
    }

    fn reject(&mut self, at: Position, text: &str, depth: usize) {
        let top = depth == 1;
        self.diagnostics.push(errors::unrecognized_line(
            at,
            top,
            hints::for_line(text, top),
        ));
    }
}
