use std::ops::Range;

use spec::Kind;
use spec::written::{FieldKind, Member, Name, TopLevel};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mistake {
    KeywordTypo,
    MissingWith,
    ExtraWith,
    MissingConjunction,
    Junk,
    LowercaseType,
    CapitalField,
    TooFar,
    TooLittle,
    Tab,
    BlockShift,
    ColumnOne,
    BrokenWrap,
    MissingKeyword,
    FourSpaces,
    SplitWrap,
}

#[derive(Clone, Copy)]
pub enum Expectation {
    Clean,
    ValidChange,
    Warning(Kind),
    Repair(Kind),
    Alternate(Kind),
    ExtraWith,
    Structure,
}

impl Expectation {
    pub fn same_schema(self) -> bool {
        matches!(self, Self::Clean | Self::Repair(_))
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
    Containment,
    Classification,
    Rule,
    WrappedContinuation,
    #[default]
    Other,
}

#[derive(Clone, Default)]
struct Form {
    role: Role,
    first_type: Option<usize>,
    field_name: Option<usize>,
    value: bool,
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
                    FieldKind::Value { words } | FieldKind::Collection { words, .. } => {
                        words.first()
                    }
                    FieldKind::Classification { type_name, values } => {
                        forms[index].role = Role::Classification;
                        if let Some(last) = values.last() {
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
                forms[index].value = matches!(field.kind, FieldKind::Value { .. });
                mark_fields(&field.members, forms);
            }
            Member::Rule(rule) => forms[rule.at.line - 1].role = Role::Rule,
            Member::Unique(_) => {}
            Member::Unrecognized(text) => panic!("unrecognized control line {text:?}"),
        }
    }
}

pub struct StateLine<'a> {
    pub index: usize,
    pub owner: usize,
    pub declaration: Option<usize>,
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
        let root = ancestors.first().map_or(index, |&(index, _)| index);
        let declaration = (forms[root].role == Role::Declaration).then_some(root);
        state_lines.push(StateLine {
            index,
            owner,
            declaration,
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
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.content
            .split(|ch: char| ch.is_whitespace() || ",()".contains(ch))
            .filter(|word| {
                self.form.role != Role::Rule
                    && !word.is_empty()
                    && !matches!(*word, "a" | "an")
                    && !KEYWORD_TYPOS.iter().any(|(keyword, _)| word == keyword)
            })
    }

    fn replace(&self, kind: Mistake, range: Range<usize>, replacement: &str) -> Mutation {
        use Expectation::{Repair, Structure, ValidChange};
        use Mistake::*;

        let expectation = match kind {
            Junk | ExtraWith if self.form.role == Role::Rule => ValidChange,
            ExtraWith => Expectation::ExtraWith,
            TooFar if replacement == " " => Repair(Kind::OddIndentation),
            TooFar | TooLittle | ColumnOne | BlockShift => Structure,
            MissingWith => Repair(Kind::MissingWith),
            Tab => Repair(Kind::TabInIndentation),
            _ => Repair(Kind::UnrecognizedLine),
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
                if self.form.role == Role::Containment && word == "is" {
                    // A containment with two subject words becomes a three-word declaration.
                    mutation.expectation = Expectation::Alternate(Kind::SubsetWordCount);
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
                mutation.expectation = Expectation::Warning(Kind::KeywordLikeField);
            }
            Some(mutation)
        })
    }
}

pub fn mutations(line: &StateLine, following: &[StateLine]) -> Vec<Mutation> {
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
        mutations.extend(line.remove_words(MissingKeyword, &["a", "an", "of", "is"]));
        mutations.extend(
            line.change_case(LowercaseType, line.form.first_type, |first| {
                first.to_lowercase().collect()
            }),
        );
        if let Some(mut mutation) = line.change_case(CapitalField, line.form.field_name, |first| {
            first.to_uppercase().collect()
        }) {
            if line.form.value {
                // Capitalizing the name of a value field can spell a two-word
                // subset-member reference instead of a field with a written name.
                mutation.expectation = Expectation::Alternate(Kind::UnknownSubsetMember);
            }
            mutations.push(mutation);
        }
    }

    mutations.extend([
        line.replace(TooFar, 0..0, " "),
        line.replace(TooFar, 0..0, "  "),
        line.replace(Tab, 0..2, "\t"),
        line.replace(ColumnOne, 0..line.indent, ""),
    ]);
    // For top-level lines, removing one level is already the column-one case.
    if line.indent > 2 {
        mutations.push(line.replace(TooLittle, 0..2, ""));
    }
    if line.form.role == Role::Declaration && has_children {
        mutations.push(Mutation {
            kind: BlockShift,
            edits: std::iter::once(line)
                .chain(children)
                .map(|line| (line.index, format!("  {}", line.raw)))
                .collect(),
            expectation: Expectation::Structure,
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

pub fn four_spaces(lines: &[&str]) -> Mutation {
    Mutation {
        kind: Mistake::FourSpaces,
        edits: lines
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                let indent = line.len() - line.trim_start_matches(' ').len();
                (indent > 0).then(|| (index, format!("{}{line}", " ".repeat(indent))))
            })
            .collect(),
        expectation: Expectation::Clean,
        error_line: 0,
    }
}
