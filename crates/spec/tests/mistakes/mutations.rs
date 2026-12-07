use std::ops::Range;

use spec::{
    Kind, Position,
    written::{Concept, FieldKind, Member, Name, TopLevel},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mistake {
    KeywordTypo,
    MissingWith,
    ExtraWith,
    MissingConjunction,
    Junk,
    LowercaseType,
    CapitalField,
    CapitalSignature,
    LowercaseRefusal,
    TooFar,
    TooLittle,
    Tab,
    BlockShift,
    ColumnOne,
    BrokenWrap,
    MissingKeyword,
    BlockToColumnOne,
    UnreadOwnerRepeatedValue,
    WholeFileWidth,
    SplitWrap,
    DamagedSingular,
}

#[derive(Clone, Copy)]
pub enum Expectation {
    Clean,
    ValidChange,
    Warning,
    Repair,
    Error,
    ErrorsOnEdits(Kind),
    OneIndentationUnit,
}

impl Expectation {
    pub fn same_schema(self) -> bool {
        matches!(self, Self::Clean | Self::Repair)
    }
}

const KEYWORD_TYPOS: [(&str, &str); 9] = [
    ("with", "wiht"),
    ("set", "sett"),
    ("seq", "sqe"),
    ("of", "fo"),
    ("is", "si"),
    ("or", "ro"),
    ("and", "adn"),
    ("unique", "uniqe"),
    ("optional", "optinal"),
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Role {
    Declaration,
    SetField,
    Containment,
    Classification,
    Rule,
    WrappedHead,
    WrappedContinuation,
    Unique,
    #[default]
    Other,
}

#[derive(Clone, Default)]
struct Form {
    role: Role,
    first_type: Option<usize>,
    field_name: Option<usize>,
    value: bool,
    words: usize,
    singleton_subset: bool,
    repeat_value: Option<(Position, String)>,
}

fn column(name: Option<&Name>) -> Option<usize> {
    name.map(|name| name.at.column)
}

fn mark_fields(members: &[Member], forms: &mut [Form]) {
    for member in members {
        match member {
            Member::Field(field) => {
                let index = field.at.line - 1;
                let first_type = match &field.kind {
                    FieldKind::Collection {
                        collection: spec::written::Collection::Set,
                        words,
                        ..
                    } => {
                        forms[index].role = Role::SetField;
                        words.first()
                    }
                    FieldKind::Value { words } | FieldKind::Collection { words, .. } => {
                        words.first()
                    }
                    FieldKind::Classification { type_name, values } => {
                        forms[index].role = Role::Classification;
                        if let Some(first) = values.first() {
                            let addition = if values.len() == 1 {
                                format!("{} or ", first.text)
                            } else {
                                format!("{}, ", first.text)
                            };
                            forms[index].repeat_value = Some((first.at, addition));
                        }
                        if let Some(last) = values.last().filter(|last| last.at.line > index + 1) {
                            forms[index].role = Role::WrappedHead;
                            for form in &mut forms[index + 1..last.at.line] {
                                form.role = Role::WrappedContinuation;
                            }
                        }
                        Some(type_name)
                    }
                };
                if let Some(first) = first_type {
                    forms[first.at.line - 1].first_type = column(Some(first));
                }
                forms[index].field_name = column(field.name.as_ref());
                if let FieldKind::Value { words } = &field.kind {
                    forms[index].value = true;
                    forms[index].words = words.len();
                }
                mark_fields(&field.members, forms);
            }
            Member::Rule(rule) => forms[rule.at.line - 1].role = Role::Rule,
            Member::Unique(line) => forms[line.at.line - 1].role = Role::Unique,
            Member::Unrecognized(text) => panic!("unrecognized control line {text:?}"),
        }
    }
}

pub struct StateLine<'a> {
    pub index: usize,
    pub owner: usize,
    raw: &'a str,
    content: &'a str,
    indent: usize,
    form: Form,
}

pub fn state_lines<'a>(lines: &[&'a str], state: &[TopLevel]) -> Vec<StateLine<'a>> {
    let mut forms = vec![Form::default(); lines.len()];
    for top in state {
        match top {
            TopLevel::Declaration(declaration) => {
                forms[declaration.at.line - 1] = Form {
                    role: Role::Declaration,
                    first_type: column(declaration.words.first()),
                    singleton_subset: declaration.words.len() == 2
                        && matches!(
                            declaration.count,
                            spec::written::Count::One | spec::written::Count::Optional
                        ),
                    ..Form::default()
                };
                mark_fields(&declaration.members, &mut forms);
            }
            TopLevel::Containment(rule) => {
                forms[rule.at.line - 1].role = Role::Containment;
                forms[rule.at.line - 1].first_type = column(rule.subject.first());
            }
            TopLevel::Rule(rule) => forms[rule.at.line - 1].role = Role::Rule,
            TopLevel::Unrecognized(text) => panic!("unrecognized control line {text:?}"),
        }
    }

    let heading = lines.iter().position(|line| *line == "state").unwrap();
    let mut ancestors: Vec<(usize, usize)> = Vec::new();
    let mut state_lines = Vec::new();
    for (index, &raw) in lines.iter().enumerate().skip(heading + 1) {
        let content = raw
            .split_once("--")
            .map_or(raw, |(code, _)| code)
            .trim_end();
        if content.is_empty() {
            continue;
        }
        let indent = content.len() - content.trim_start().len();
        if indent == 0 {
            break;
        }
        while ancestors.last().is_some_and(|&(_, depth)| depth >= indent) {
            ancestors.pop();
        }
        let owner = ancestors.last().map_or(heading, |&(index, _)| index);
        state_lines.push(StateLine {
            index,
            owner,
            raw,
            content,
            indent,
            form: forms[index].clone(),
        });
        ancestors.push((index, indent));
    }
    state_lines
}

pub struct Mutation {
    pub kind: Mistake,
    pub edits: Vec<(usize, String)>,
    pub expectation: Expectation,
    pub error_line: usize,
}

impl StateLine<'_> {
    fn replace(&self, kind: Mistake, range: Range<usize>, replacement: &str) -> Mutation {
        use Expectation::{Error, Repair, ValidChange};
        use Mistake::*;

        let expectation = match kind {
            Junk | ExtraWith if self.form.role == Role::Rule => ValidChange,
            TooFar if replacement == " " => Repair,
            CapitalSignature | LowercaseRefusal | ExtraWith | BrokenWrap | SplitWrap | TooFar
            | TooLittle | ColumnOne | BlockShift => Error,
            _ if matches!(
                self.form.role,
                Role::WrappedHead | Role::WrappedContinuation
            ) && kind != Tab =>
            {
                Error
            }
            _ => Repair,
        };
        let mut changed = self.raw.to_owned();
        changed.replace_range(range, replacement);
        Mutation {
            kind,
            edits: vec![(self.index, changed)],
            expectation,
            error_line: self.index + 1,
        }
    }

    fn change_case(
        &self,
        kind: Mistake,
        column: Option<usize>,
        change: impl FnOnce(char) -> String,
    ) -> Option<Mutation> {
        let (start, first) = self.raw.char_indices().nth(column?.checked_sub(1)?)?;
        Some(self.replace(kind, start..start + first.len_utf8(), &change(first)))
    }

    fn tokens(&self) -> impl Iterator<Item = (usize, &str)> {
        self.content.split_whitespace().scan(0, |offset, word| {
            let start = *offset + self.content[*offset..].find(word).unwrap();
            *offset = start + word.len();
            Some((start, word))
        })
    }

    fn append(&self, kind: Mistake, text: &str) -> Mutation {
        let end = self.content.len();
        self.replace(kind, end..end, text)
    }

    fn remove_words(
        &self,
        kind: Mistake,
        words: &'static [&'static str],
    ) -> impl Iterator<Item = Mutation> {
        self.tokens()
            .filter(move |&(_, word)| words.contains(&word))
            .map(move |(start, word)| {
                let after = &self.content[start + word.len()..];
                let end = self.content.len() - after.trim_start().len();
                let mut mutation = self.replace(kind, start..end, "");
                if (self.form.role == Role::Containment && word == "is")
                    || (matches!(word, "a" | "an") && after.trim_start().starts_with("unique "))
                {
                    // A containment can become a declaration; a field can become a unique line.
                    mutation.expectation = Expectation::Error;
                }
                mutation
            })
    }

    fn keyword_typos(&self) -> impl Iterator<Item = Mutation> {
        self.tokens().filter_map(move |(start, word)| {
            let (_, typo) = KEYWORD_TYPOS.iter().find(|(keyword, _)| word == *keyword)?;
            let mut mutation = self.replace(Mistake::KeywordTypo, start..start + word.len(), typo);
            if matches!(word, "unique" | "optional")
                && self.form.role != Role::Declaration
                && self.form.field_name.is_none()
                && self.content[start + word.len()..]
                    .trim_start()
                    .starts_with(char::is_uppercase)
                && matches!(self.content[..start].trim(), "a" | "an")
            {
                // The misspelling is now a written field name, not a syntax error.
                mutation.expectation = Expectation::Warning;
            }
            if self.form.singleton_subset && word == "optional" {
                mutation.expectation = Expectation::Error;
            }
            Some(mutation)
        })
    }
}

pub fn mutations(
    line: &StateLine,
    previous: Option<&StateLine>,
    following: &[StateLine],
) -> Vec<Mutation> {
    use Mistake::*;

    let children = following
        .iter()
        .take_while(|next| next.indent > line.indent);
    let has_children = children.clone().next().is_some();
    let mut mutations = vec![line.append(Junk, " !")];
    if !has_children {
        mutations.push(line.append(ExtraWith, " with"));
    }
    if line.form.role != Role::Rule {
        mutations.extend(line.keyword_typos());
        if has_children && let Some(name) = line.content.strip_suffix(" with") {
            mutations.push(line.replace(
                MissingWith,
                name.trim_end().len()..line.content.len(),
                "",
            ));
        }
        // The continuation controls where the missing conjunction should be reported.
        let conjunction = if line.form.role == Role::WrappedContinuation {
            BrokenWrap
        } else {
            MissingConjunction
        };
        mutations.extend(line.remove_words(conjunction, &["or", "and"]));
        // A wrapped head without `is` can be a valid field; only its continuation is wrong.
        let keywords: &[_] = if line.form.role == Role::WrappedHead {
            &["a", "an", "of"]
        } else {
            &["a", "an", "of", "is"]
        };
        mutations.extend(line.remove_words(MissingKeyword, keywords));
        if line.form.role == Role::Declaration {
            for (index, _) in line.content.match_indices(['(', ')']) {
                mutations.push(line.replace(DamagedSingular, index..index + 1, ""));
            }
        }
        // Lowercasing a qualifier can produce a written field name rather
        // than a misspelled type. At the top, a containment can also be read
        // as a misplaced classification.
        if !line.form.singleton_subset
            && !(line.form.value && line.form.words == 2 && line.form.field_name.is_none())
            && let Some(mut mutation) =
                line.change_case(LowercaseType, line.form.first_type, |first| {
                    first.to_lowercase().collect()
                })
        {
            if line.form.role == Role::Containment {
                mutation.expectation = Expectation::Error;
            }
            mutations.push(mutation);
        }
        if let Some(mut mutation) = line.change_case(CapitalField, line.form.field_name, |first| {
            first.to_uppercase().collect()
        }) {
            if line.form.value {
                // Capitalizing the name of a value field can spell a two-word
                // subset-member reference instead of a field with a written name.
                mutation.expectation = Expectation::Error;
            }
            mutations.push(mutation);
        }
    }

    mutations.extend(indentation_mistakes(line, previous, following, 2));
    if line.form.role == Role::SetField && has_children && line.indent == 4 {
        let only_field_of_singleton = previous
            .is_some_and(|parent| parent.index == line.owner && !parent.content.contains(" of "))
            && children.clone().count() == following.len();
        mutations.push(Mutation {
            kind: BlockToColumnOne,
            edits: std::iter::once(line)
                .chain(children.clone())
                .map(|line| (line.index, line.raw[4..].to_owned()))
                .collect(),
            expectation: if only_field_of_singleton {
                Expectation::Repair
            } else {
                Expectation::Error
            },
            error_line: line.index + 1,
        });
    }
    if let Some(name) = line.content.strip_suffix(" with") {
        for classification in children.clone().filter(|child| child.owner == line.index) {
            let Some((at, repeated)) = &classification.form.repeat_value else {
                continue;
            };
            let value_line = children
                .clone()
                .find(|child| child.index + 1 == at.line)
                .unwrap();
            let offset = value_line.raw.char_indices().nth(at.column - 1).unwrap().0;
            let mut values = value_line.raw.to_owned();
            values.insert_str(offset, repeated);
            let mut unread = line.raw.to_owned();
            unread.insert_str(name.len(), " ! ?");
            mutations.push(Mutation {
                kind: UnreadOwnerRepeatedValue,
                edits: vec![(line.index, unread), (value_line.index, values)],
                expectation: Expectation::ErrorsOnEdits(Kind::RepeatedClassificationValue),
                error_line: value_line.index + 1,
            });
        }
    }
    if line.form.role == Role::Declaration && has_children {
        // A one-level shift can legitimately turn a declaration into a set
        // field. Force a jump from the previous line while keeping the block intact.
        let extra = previous.map_or(4, |prev| {
            (prev.indent + 4).saturating_sub(line.indent).max(4)
        });
        let shift = " ".repeat(extra);
        mutations.push(Mutation {
            kind: BlockShift,
            edits: std::iter::once(line)
                .chain(children)
                .map(|line| (line.index, format!("{shift}{}", line.raw)))
                .collect(),
            expectation: Expectation::Error,
            error_line: line.index + 1,
        });
    }
    if line.form.role == Role::Classification && !has_children {
        for (offset, _) in line.tokens().skip(1) {
            let head = line.content[..offset].trim();
            let tail = &line.content[offset..];
            let continuation = " ".repeat(line.indent + 2);
            let mut split = line.replace(
                SplitWrap,
                line.indent..line.content.len(),
                &format!("{head}\n{continuation}{tail}"),
            );
            split.expectation = Expectation::Clean;
            mutations.push(split);
            if tail.split_whitespace().any(|word| word == "or") {
                let broken = format!("{head}\n{continuation}{}", tail.replacen("or ", "ro ", 1));
                let mut split = line.replace(SplitWrap, line.indent..line.content.len(), &broken);
                split.error_line += 1;
                mutations.push(split);
            }
        }
    }
    mutations
}

pub fn indentation_mistakes(
    line: &StateLine,
    previous: Option<&StateLine>,
    following: &[StateLine],
    unit: usize,
) -> Vec<Mutation> {
    use Mistake::*;
    let mut mutations = vec![
        line.replace(TooFar, 0..0, " "),
        line.replace(Tab, 0..unit, "\t"),
        line.replace(ColumnOne, 0..line.indent, ""),
    ];
    let has_children = following
        .first()
        .is_some_and(|next| next.indent > line.indent);
    // An extra level is unambiguous after a sibling that cannot take children.
    if !has_children
        && previous.is_some_and(|prev| {
            prev.indent == line.indent
                && (prev.form.value || matches!(prev.form.role, Role::Rule | Role::Unique))
        })
    {
        mutations.push(line.replace(TooFar, 0..0, &" ".repeat(unit)));
    }
    // Moving an opener alone may leave its children too far in instead.
    if line.indent > unit && !has_children {
        mutations.push(line.replace(TooLittle, 0..unit, ""));
    }
    mutations
}

pub fn signature_mutations(lines: &[&str], concept: &Concept, unit: usize) -> Vec<Mutation> {
    let line_at = |at: Position| {
        let index = at.line - 1;
        let raw = lines[index];
        let content = raw
            .split_once("--")
            .map_or(raw, |(code, _)| code)
            .trim_end();
        StateLine {
            index,
            owner: index,
            raw,
            content,
            indent: content.len() - content.trim_start().len(),
            form: Form::default(),
        }
    };
    let mut mutations = Vec::new();
    let signatures = concept
        .actions
        .iter()
        .map(|action| &action.name)
        .chain(concept.queries.iter().flatten().map(|query| &query.name));
    for name in signatures {
        let line = line_at(name.at);
        mutations.extend(indentation_mistakes(&line, None, &[], unit));
        mutations.push(line.append(Mistake::Junk, " !"));
        mutations.extend(
            line.change_case(Mistake::CapitalSignature, Some(name.at.column), |ch| {
                ch.to_uppercase().collect()
            }),
        );
    }
    for refusal in concept.actions.iter().flat_map(|action| &action.refusals) {
        let code = &refusal.code;
        let line = line_at(code.at);
        mutations.extend(indentation_mistakes(&line, None, &[], unit));
        mutations.extend(
            line.change_case(Mistake::LowercaseRefusal, Some(code.at.column), |ch| {
                ch.to_lowercase().collect()
            }),
        );
    }
    let prose = concept
        .actions
        .iter()
        .flat_map(|action| &action.prose)
        .chain(
            concept
                .queries
                .iter()
                .flatten()
                .flat_map(|query| &query.prose),
        );
    for prose in prose {
        let line = line_at(prose.at);
        mutations.push(line.replace(Mistake::TooFar, 0..0, " "));
        mutations.push(line.replace(Mistake::Tab, 0..unit, "\t"));
    }
    mutations
}

pub fn four_spaces(source: &str) -> String {
    source
        .lines()
        .map(|line| reindent(line, 4))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn whole_file_width(lines: &[&str], first_state: usize) -> Mutation {
    Mutation {
        kind: Mistake::WholeFileWidth,
        edits: lines
            .iter()
            .enumerate()
            .filter_map(|(index, &line)| {
                let changed = reindent(line, 3);
                (changed != line).then_some((index, changed))
            })
            .collect(),
        expectation: Expectation::OneIndentationUnit,
        error_line: first_state + 1,
    }
}

fn reindent(line: &str, width: usize) -> String {
    let content = line.trim_start_matches(' ');
    let indent = (line.len() - content.len()) * width / 2;
    format!("{}{content}", " ".repeat(indent))
}
