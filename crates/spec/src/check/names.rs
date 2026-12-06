//! Binds parameters, sets, singletons, and declared subsets.

use crate::errors::{self, Diagnostic};
use crate::schema::{
    Declared, Owner, Schema, Set, Singleton, SingletonCount, Subset, SubsetKind, Type,
};
use crate::written::{Collection, Concept, Count, Declaration, Field, Member, Name, TopLevel};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::warnings;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Set(usize),
    Singleton(usize),
    Subset { set: usize, subset: usize },
}

impl Scope {
    pub(super) fn for_member(element: &Type, schema: &Schema) -> Option<Self> {
        let (name, qualifier) = match element {
            Type::Member { set } => (set, None),
            Type::SubsetMember { set, qualifier } => (set, Some(qualifier)),
            _ => return None,
        };
        let set = schema.sets.iter().position(|set| set.name == *name)?;
        match qualifier {
            Some(qualifier) => schema
                .subsets
                .iter()
                .position(|subset| subset.set == *name && subset.qualifier == *qualifier)
                .map(|subset| Self::Subset { set, subset }),
            None => Some(Self::Set(set)),
        }
    }

    pub(super) fn ancestors(self, schema: &Schema) -> impl Iterator<Item = Self> + '_ {
        std::iter::successors(self.parent(schema), |scope| scope.parent(schema))
    }

    fn parent(self, schema: &Schema) -> Option<Self> {
        let Self::Subset { set, subset } = self else {
            return None;
        };
        let current = &schema.subsets[subset];
        if let SubsetKind::Stage {
            within: Some(within),
            ..
        } = &current.kind
            && let Some(subset) = schema.subsets.iter().position(|candidate| {
                candidate.set == current.set && candidate.qualifier == *within
            })
        {
            return Some(Self::Subset { set, subset });
        }
        Some(Self::Set(set))
    }

    pub(super) fn order(self) -> u8 {
        match self {
            Self::Set(_) => 0,
            Self::Singleton(_) => 1,
            Self::Subset { .. } => 2,
        }
    }
}

pub(super) struct Block<'a> {
    pub declarations: Vec<&'a Declaration>,
    pub scope: Scope,
}

pub(super) struct Names<'a> {
    pub blocks: Vec<Block<'a>>,
    // A failed lookup of a rejected name should not produce a second error.
    pub rejected: Vec<String>,
}

pub(super) fn collect<'a>(
    concept: &'a Concept,
    unrecognized: &[String],
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Names<'a> {
    for parameter in &concept.parameters {
        if schema.parameters.contains(&parameter.text) {
            diagnostics.push(errors::duplicate_parameter(parameter.at, &parameter.text));
        } else {
            schema.parameters.push(parameter.text.clone());
        }
    }

    let mut rejected: Vec<_> = unrecognized
        .iter()
        .flat_map(|text| rejected_words(text))
        .collect();
    let mut blocks = Vec::new();
    for line in &concept.state {
        if let TopLevel::Declaration(declaration) = line
            && let [name] = declaration.words.as_slice()
            && let Some(collection) = collection(declaration.count)
        {
            let singular = declaration.singular.as_ref();
            if let Some(scope) = bind_set(name, singular, collection, schema, diagnostics) {
                add_block(&mut blocks, declaration, scope);
            } else {
                rejected.push(name.text.clone());
                rejected.extend(singular.map(|name| name.text.clone()));
            }
        }
    }

    // An explicitly named set of the member type supplies that parameter's set.
    for parameter in &schema.parameters {
        if !schema.sets.iter().any(|set| set.member == *parameter) {
            schema.sets.push(Set {
                name: format!("{parameter}s"),
                member: parameter.clone(),
                collection: Collection::Set,
                owner: Owner::Parameter,
                declared: Declared::Implicit,
                fields: Vec::new(),
                uniques: Vec::new(),
            });
        }
    }
    rejected.retain(|name| {
        !schema
            .sets
            .iter()
            .any(|set| set.member == *name || set.name == *name)
    });

    for line in &concept.state {
        let TopLevel::Declaration(declaration) = line else {
            continue;
        };
        let scope = match declaration.words.as_slice() {
            [name] => singleton(declaration.count)
                .and_then(|count| bind_singleton(declaration, name, count, schema, diagnostics)),
            _ => bind_subset(declaration, &rejected, schema, diagnostics),
        };
        if let Some(scope) = scope {
            add_block(&mut blocks, declaration, scope);
        }
    }
    Names { blocks, rejected }
}

fn add_block<'a>(blocks: &mut Vec<Block<'a>>, declaration: &'a Declaration, scope: Scope) {
    if let Some(block) = blocks.iter_mut().find(|block| block.scope == scope) {
        block.declarations.push(declaration);
    } else {
        blocks.push(Block {
            declarations: vec![declaration],
            scope,
        });
    }
}

pub(super) fn written_fields(members: &[Member]) -> impl Iterator<Item = &Field> {
    members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(field),
        _ => None,
    })
}

fn rejected_words(text: &str) -> impl Iterator<Item = String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || is_combining_mark(c)))
        .flat_map(|word| [Some(word), word.strip_suffix('s')].into_iter().flatten())
        .filter(|word| !word.is_empty())
        .map(|word| word.nfc().collect())
}

fn bind_set(
    name: &Name,
    singular: Option<&Name>,
    collection: Collection,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Scope> {
    if let Some(index) = schema.sets.iter().position(|set| set.name == name.text) {
        diagnostics.push(errors::duplicate_declaration(name.at, &name.text));
        return Some(Scope::Set(index));
    }
    let stem = name.text.strip_suffix('s');
    let Some(member) = singular.map(|name| name.text.as_str()).or(stem) else {
        diagnostics.push(errors::missing_set_singular(
            name.at, &name.text, collection,
        ));
        return None;
    };
    let is_parameter = |word| schema.parameters.iter().any(|parameter| parameter == word);
    if stem.is_some_and(is_parameter) && stem != Some(member) {
        diagnostics.push(errors::parameter_set_name(name.at, &name.text));
        return None;
    }
    if schema.sets.iter().any(|set| set.member == member) {
        diagnostics.push(errors::duplicate_member_type(name.at, member));
        return None;
    }
    if singular.is_none() && !is_parameter(member) {
        warnings::parameter_plural(name.at, &name.text, schema, diagnostics);
    }
    let scope = Scope::Set(schema.sets.len());
    schema.sets.push(Set {
        name: name.text.clone(),
        member: member.into(),
        collection,
        owner: if is_parameter(member) {
            Owner::Parameter
        } else {
            Owner::Concept
        },
        declared: Declared::Written,
        fields: Vec::new(),
        uniques: Vec::new(),
    });
    Some(scope)
}

fn bind_singleton(
    declaration: &Declaration,
    name: &Name,
    count: SingletonCount,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Scope> {
    if let Some(singular) = &declaration.singular {
        diagnostics.push(errors::singleton_singular(singular.at, &name.text));
    }
    if let Some(index) = schema
        .singletons
        .iter()
        .position(|item| item.name == name.text)
    {
        diagnostics.push(errors::duplicate_declaration(name.at, &name.text));
        return Some(Scope::Singleton(index));
    }
    if schema
        .sets
        .iter()
        .any(|set| set.name == name.text || set.member == name.text)
    {
        diagnostics.push(errors::singleton_name_collision(name.at, &name.text));
        return None;
    }
    let scope = Scope::Singleton(schema.singletons.len());
    schema.singletons.push(Singleton {
        name: name.text.clone(),
        count,
        fields: Vec::new(),
    });
    Some(scope)
}

fn bind_subset(
    declaration: &Declaration,
    rejected: &[String],
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Scope> {
    let [qualifier, base] = declaration.words.as_slice() else {
        diagnostics.push(errors::subset_word_count(declaration.at));
        return None;
    };
    let kind = match collection(declaration.count) {
        Some(collection) => SubsetKind::Plain { collection },
        None => SubsetKind::Singleton {
            count: singleton(declaration.count)?,
        },
    };
    let is_collection = matches!(kind, SubsetKind::Plain { .. });
    if let Some(singular) = &declaration.singular {
        diagnostics.push(errors::subset_singular(singular.at));
    }
    let Some(set) = schema.sets.iter().position(|set| {
        if is_collection {
            set.name == base.text
        } else {
            set.member == base.text
        }
    }) else {
        if !rejected.contains(&base.text) {
            diagnostics.push(errors::unknown_subset_set(
                base.at,
                &base.text,
                is_collection,
            ));
        }
        return None;
    };
    let parent = &schema.sets[set];
    if let Some(subset) = schema
        .subsets
        .iter()
        .position(|subset| subset.set == parent.name && subset.qualifier == qualifier.text)
    {
        diagnostics.push(errors::duplicate_subset(
            qualifier.at,
            &qualifier.text,
            &parent.name,
        ));
        return Some(Scope::Subset { set, subset });
    }
    warnings::subset(qualifier, base, parent, &schema.sets, diagnostics);
    let subset = schema.subsets.len();
    schema.subsets.push(Subset {
        qualifier: qualifier.text.clone(),
        set: parent.name.clone(),
        kind,
        fields: Vec::new(),
        uniques: Vec::new(),
    });
    Some(Scope::Subset { set, subset })
}

fn collection(count: Count) -> Option<Collection> {
    match count {
        Count::Set => Some(Collection::Set),
        Count::Seq => Some(Collection::Seq),
        Count::One | Count::Optional => None,
    }
}

fn singleton(count: Count) -> Option<SingletonCount> {
    match count {
        Count::One => Some(SingletonCount::Exactly),
        Count::Optional => Some(SingletonCount::AtMost),
        Count::Set | Count::Seq => None,
    }
}
