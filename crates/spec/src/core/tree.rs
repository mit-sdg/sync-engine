//! Reads state blocks at consistent depths.

use crate::{
    Position,
    problem::{Problem, ProblemKind, ProblemKind::*},
    written::{Collection, FieldKind, Member, Text, TopLevel, Unrecognized},
};

use super::{
    grammar,
    layout::{Layout, SectionName},
    wrap::{self, ReadLine, RepairLine, StateForm},
};

#[derive(PartialEq, Eq)]
pub(crate) struct Forms {
    pub top: Option<TopLevel>,
    pub member: Option<Member>,
}

impl Forms {
    pub fn parse(text: &str, at: &dyn Fn(usize) -> Position) -> Option<Self> {
        let top = grammar::top_line(text, at);
        let member = grammar::member_line(text, at);
        (top.is_some() || member.is_some()).then_some(Self { top, member })
    }

    fn facts(&self, facts: &mut Facts) {
        facts.top = self.top.as_ref().map(|top| match top {
            TopLevel::Declaration(declaration) => Form::Block {
                scope: if declaration.is_singleton() {
                    Block::Other
                } else {
                    Block::Collection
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
        facts.needs_collection = matches!(
            self.member,
            Some(Member::Unique(_) | Member::Field(crate::written::Field { unique: true, .. }))
        );
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Block {
    Collection,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Form {
    Leaf,
    Block { scope: Block, with: bool },
    SeqFieldBlock,
    Unrecognized { opens: bool },
}

impl Form {
    pub fn block(self) -> Option<Block> {
        match self {
            Self::Block { scope, .. } => Some(scope),
            Self::SeqFieldBlock | Self::Unrecognized { opens: true } => Some(Block::Collection),
            _ => None,
        }
    }

    pub fn with_mismatch(self, children: bool) -> bool {
        matches!(self, Self::Block { with, .. } if with != children)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Facts {
    pub written: usize,
    pub reported: bool,
    pub top: Option<Form>,
    pub member: Option<Form>,
    pub needs_collection: bool,
    pub ends_with: bool,
}

impl Facts {
    fn new(line: &ReadLine<'_>) -> Self {
        let mut facts = Self {
            written: line.line.depth,
            reported: line.line.bad_indent,
            top: None,
            member: None,
            needs_collection: false,
            ends_with: false,
        };
        match &line.reading {
            StateForm::Parsed(forms) | StateForm::Edited(forms, ..) => forms.facts(&mut facts),
            StateForm::Unread { opens, .. } => facts.ends_with = *opens,
        }
        facts
    }

    pub fn form(self, depth: usize) -> Form {
        let (here, elsewhere) = if depth == 1 {
            (self.top, self.member)
        } else {
            (self.member, self.top)
        };
        here.or(elsewhere).unwrap_or(Form::Unrecognized {
            opens: self.ends_with,
        })
    }

    pub fn misplaced(self, parent: Option<Block>) -> bool {
        match parent {
            None => self.top.is_none() && self.member.is_some(),
            Some(scope) => {
                self.member.is_none() && self.top.is_some()
                    || self.needs_collection && scope != Block::Collection
            }
        }
    }
}

fn fits_as_written(lines: &[Facts]) -> bool {
    let mut stack: Vec<Option<Block>> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.written == 0 || line.written > stack.len() + 1 {
            return false;
        }
        stack.truncate(line.written - 1);
        let parent = stack.last().copied();
        let form = line.form(line.written);
        let children = lines
            .get(index + 1)
            .is_some_and(|next| next.written > line.written);
        if parent == Some(None) || line.misplaced(parent.flatten()) || form.with_mismatch(children)
        {
            return false;
        }
        stack.push(form.block());
    }
    true
}

pub(crate) struct Placement {
    pub depth: usize,
    pub correction: Option<ProblemKind>,
}

pub(crate) fn read(
    layout: &Layout,
    problems: &mut Vec<Problem>,
    repair: RepairLine,
    place: fn(&[Facts]) -> Vec<Placement>,
) -> Vec<TopLevel> {
    let mut state = Vec::new();
    for section in layout.sections(SectionName::State) {
        let written = wrap::read(section, repair);
        let facts: Vec<_> = written.iter().map(Facts::new).collect();
        let depths = if fits_as_written(&facts) {
            facts
                .iter()
                .map(|fact| Placement {
                    depth: fact.written,
                    correction: None,
                })
                .collect()
        } else {
            place(&facts)
        };
        let mut lines = written.into_iter().zip(facts).zip(depths).peekable();
        while let Some(line) = lines.next() {
            state.push(read_line(line, &mut lines, None, problems));
        }
    }
    state
}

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

type Placed<'a> = ((ReadLine<'a>, Facts), Placement);

fn read_line<'a, T: ReadForm>(
    ((line, fact), placement): Placed<'a>,
    lines: &mut std::iter::Peekable<impl Iterator<Item = Placed<'a>>>,
    parent: Option<Block>,
    problems: &mut Vec<Problem>,
) -> T {
    let depth = placement.depth;
    let at = line.line.position(0);
    let form = fact.form(depth);
    let misplaced = fact.misplaced(parent);
    let unrecognized = || UnrecognizedLine(depth == 1, Ok(line.text.to_string())).at(at);
    let reading = match line.reading {
        StateForm::Parsed(forms) => Ok(forms),
        StateForm::Edited(forms, at, edit) => {
            problems.push(UnrecognizedLine(depth == 1, Err(Box::new(edit))).at(at));
            Ok(forms)
        }
        StateForm::Unread { readings, .. } => {
            problems.push(unrecognized());
            Err(readings)
        }
    };
    problems.extend(
        placement
            .correction
            .map(|what| what.at(Position { column: 1, ..at })),
    );
    if misplaced {
        problems.push(unrecognized());
    }
    let deeper = |line: &Placed<'_>| line.1.depth > depth;
    let children = lines.peek().is_some_and(deeper);
    if form.with_mismatch(children) {
        let what = if children { MissingWith } else { EmptyWith };
        problems.push(what.at(at));
    } else if matches!(form, Form::SeqFieldBlock) {
        problems.push(SeqFieldBlock.at(at));
    }
    let mut members = Vec::new();
    while let Some(child) = lines.next_if(deeper) {
        members.push(read_line(child, lines, form.block(), problems));
    }
    let readings = match reading {
        Ok(forms) => match T::select(forms) {
            Some(mut reading) if !misplaced => {
                reading.attach(members);
                return reading;
            }
            reading => reading.into_iter().collect(),
        },
        Err(forms) => forms.into_iter().filter_map(T::select).collect(),
    };
    T::unrecognized(Unrecognized {
        text: Text {
            text: line.text.into_owned(),
            at,
        },
        readings,
        members,
    })
}
