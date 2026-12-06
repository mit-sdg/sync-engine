//! Binds parameters, sets, singletons, and declared subsets.

use crate::errors::{self, Diagnostic};
use crate::schema::{Declared, Owner, Schema, Set, Singleton, SingletonCount, Subset, SubsetKind};
use crate::written::{Collection, Concept, Count, Declaration, Name, TopLevel};

use super::warnings;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Scope {
    Set(usize),
    Singleton(usize),
    Subset { set: usize, subset: usize },
}

pub(super) struct Block<'a> {
    pub declaration: &'a Declaration,
    pub scope: Scope,
}

pub(super) struct Names<'a> {
    pub blocks: Vec<Block<'a>>,
    // A failed lookup of a rejected name should not produce a second error.
    pub rejected: Vec<String>,
}

pub(super) fn collect<'a>(
    concept: &'a Concept,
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

    let mut rejected = Vec::new();
    let declarations: Vec<_> = concept
        .state
        .iter()
        .filter_map(|line| {
            let TopLevel::Declaration(declaration) = line else {
                return None;
            };
            let scope = match declaration.words.as_slice() {
                [name] => collection(declaration.count).and_then(|collection| {
                    bind_set(
                        name,
                        declaration.singular.as_ref(),
                        collection,
                        schema,
                        &mut rejected,
                        diagnostics,
                    )
                }),
                _ => None,
            };
            Some((declaration, scope))
        })
        .collect();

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

    let blocks = declarations
        .into_iter()
        .filter_map(|(declaration, scope)| {
            let scope = match declaration.words.as_slice() {
                [name] => match singleton(declaration.count) {
                    Some(count) => bind_singleton(declaration, name, count, schema, diagnostics),
                    None => scope,
                },
                _ => bind_subset(declaration, &rejected, schema, diagnostics),
            }?;
            Some(Block { declaration, scope })
        })
        .collect();
    Names { blocks, rejected }
}

fn bind_set(
    name: &Name,
    singular: Option<&Name>,
    collection: Collection,
    schema: &mut Schema,
    rejected: &mut Vec<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Scope> {
    if let Some(index) = schema.sets.iter().position(|set| set.name == name.text) {
        diagnostics.push(errors::duplicate_declaration(name.at, &name.text));
        return Some(Scope::Set(index));
    }
    let stem = name.text.strip_suffix('s');
    let member = singular.map(|name| name.text.as_str()).or(stem);
    let is_parameter = |word| schema.parameters.iter().any(|parameter| parameter == word);
    let error = match member {
        Some(member) if stem.is_some_and(is_parameter) && stem != Some(member) => {
            errors::parameter_set_name(name.at, &name.text)
        }
        Some(member) if schema.sets.iter().any(|set| set.member == member) => {
            errors::duplicate_member_type(name.at, member)
        }
        Some(member) => {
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
            return Some(scope);
        }
        None => errors::missing_set_singular(name.at, &name.text, collection),
    };
    diagnostics.push(error);
    rejected.push(name.text.clone());
    rejected.extend(member.map(str::to_owned));
    None
}

fn bind_singleton(
    declaration: &Declaration,
    name: &Name,
    count: SingletonCount,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Scope> {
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
    if let Some(singular) = &declaration.singular {
        diagnostics.push(errors::singleton_singular(singular.at, &name.text));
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
    let set = schema.sets.iter().position(|set| {
        if is_collection {
            set.name == base.text
        } else {
            set.member == base.text
        }
    });
    if let Some(set) = set
        && let Some(subset) = schema.subsets.iter().position(|subset| {
            subset.set == schema.sets[set].name && subset.qualifier == qualifier.text
        })
    {
        diagnostics.push(errors::duplicate_subset(
            qualifier.at,
            &qualifier.text,
            &schema.sets[set].name,
        ));
        return Some(Scope::Subset { set, subset });
    }
    if let Some(singular) = &declaration.singular {
        diagnostics.push(errors::subset_singular(singular.at));
    }
    let Some(set) = set else {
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
