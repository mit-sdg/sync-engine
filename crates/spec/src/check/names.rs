//! Establishes the top-level sets, singletons, and member names.

use crate::errors::{self, Diagnostic};
use crate::schema::{Declared, Owner, Schema, Set, Singleton};
use crate::written::{Collection, Concept, Declaration, Name, TopLevel};

use super::subsets::Parents;
use super::{Form, form};

#[derive(Clone, Copy)]
pub(super) enum Scope<'a> {
    Set(usize),
    Singleton(usize),
    Subset { set: usize, qualifier: &'a Name },
    DuplicateSubset(usize),
}

pub(super) struct Block<'a> {
    pub declaration: &'a Declaration,
    pub scope: Scope<'a>,
}

pub(super) struct Names<'a> {
    pub blocks: Vec<Block<'a>>,
    // A reference to a rejected declaration should not produce another error.
    pub rejected_sets: Vec<(&'a str, Option<&'a str>)>,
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
    let declarations: Vec<_> = concept
        .state
        .iter()
        .filter_map(|line| match line {
            TopLevel::Declaration(declaration) => Some(declaration),
            _ => None,
        })
        .collect();
    let mut scopes = vec![None; declarations.len()];
    let mut rejected_sets = Vec::new();

    for (declaration, scope) in declarations.iter().zip(&mut scopes) {
        if let [name] = declaration.words.as_slice()
            && let Form::Collection(collection) = form(declaration)
        {
            let singular = declaration.singular.as_ref().map(|name| name.text.as_str());
            let member = singular.or_else(|| name.text.strip_suffix('s'));
            let at = name.at;
            let index = schema.sets.len();
            let reserved = schema.parameters.iter().any(|parameter| {
                name.text.strip_suffix('s') == Some(parameter) && member != Some(parameter)
            });
            let error = if reserved {
                Some(errors::parameter_set_name(at, &name.text))
            } else if schema.sets.iter().any(|set| set.name == name.text) {
                Some(errors::duplicate_declaration(at, &name.text))
            } else if let Some(member) = member {
                if schema.sets.iter().any(|set| set.member == member) {
                    Some(errors::duplicate_member_type(at, member))
                } else {
                    let owner = if schema.parameters.iter().any(|p| p == member) {
                        Owner::Parameter
                    } else {
                        Owner::Concept
                    };
                    schema.sets.push(Set {
                        name: name.text.clone(),
                        member: member.into(),
                        collection,
                        owner,
                        declared: Declared::Written,
                        fields: Vec::new(),
                        uniques: Vec::new(),
                    });
                    *scope = Some(Scope::Set(index));
                    None
                }
            } else {
                Some(errors::missing_set_singular(at, &name.text, collection))
            };

            if let Some(error) = error {
                diagnostics.push(error);
                rejected_sets.push((name.text.as_str(), member));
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

    let mut parents = Parents::default();
    for (declaration, scope) in declarations.iter().zip(&mut scopes) {
        match declaration.words.as_slice() {
            [name] => {
                let Form::Singleton(count) = form(declaration) else {
                    continue;
                };
                if schema.singletons.iter().any(|item| item.name == name.text) {
                    diagnostics.push(errors::duplicate_declaration(name.at, &name.text));
                } else if schema
                    .sets
                    .iter()
                    .any(|set| set.name == name.text || set.member == name.text)
                {
                    diagnostics.push(errors::singleton_name_collision(name.at, &name.text));
                } else {
                    if let Some(singular) = &declaration.singular {
                        diagnostics.push(errors::singleton_singular(singular.at, &name.text));
                    }
                    *scope = Some(Scope::Singleton(schema.singletons.len()));
                    schema.singletons.push(Singleton {
                        name: name.text.clone(),
                        count,
                        fields: Vec::new(),
                    });
                }
            }
            _ => *scope = parents.bind(declaration, &rejected_sets, schema, diagnostics),
        }
    }

    let blocks = declarations
        .into_iter()
        .zip(scopes)
        .filter_map(|(declaration, scope)| {
            Some(Block {
                declaration,
                scope: scope?,
            })
        })
        .collect();
    Names {
        blocks,
        rejected_sets,
    }
}
