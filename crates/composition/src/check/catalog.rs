use std::collections::HashMap;

use concept::schema::{self, Schema};
use concept::written::{Count, QueryShape};

use super::types::Types;
use crate::{checked as c, written as w};

pub(super) struct Catalog<'a> {
    app: &'a app::App,
    concepts: &'a HashMap<String, Schema>,
}

pub(super) struct Callable {
    pub target: c::Target,
    pub signature: c::Signature,
    pub checks: Vec<c::MemberCheck>,
    pub refusals: Vec<String>,
}

impl<'a> Catalog<'a> {
    pub fn new(app: &'a app::App, concepts: &'a HashMap<String, Schema>) -> Self {
        Self { app, concepts }
    }

    fn instance(&self, name: &str) -> Option<(&'a app::Instance, &'a Schema)> {
        let instance = self.app.instances.iter().find(|i| i.name.text == name)?;
        Some((instance, self.concepts.get(&instance.concept.text)?))
    }

    pub fn has_instance(&self, name: &str) -> bool {
        self.instance(name).is_some()
    }

    pub fn owned_set(&self, instance: &str, name: &str) -> Option<c::Identity> {
        let (instance, schema) = self.instance(instance)?;
        let set = schema
            .sets
            .iter()
            .find(|set| set.name == name && set.owner == schema::Owner::Concept)?;
        owned(instance, set)
    }

    pub fn call(&self, instance: &str, name: &str, types: &mut Types) -> Option<Callable> {
        let (instance, schema) = self.instance(instance)?;
        let call = c::ConceptCall {
            instance: instance.name.text.clone(),
            name: name.to_owned(),
        };
        if let Some(action) = schema.actions.iter().find(|a| a.name == name) {
            Some(Callable {
                target: c::Target::Action(call),
                signature: c::Signature {
                    inputs: parts(&action.inputs, instance, schema, types),
                    result: c::ResultShape::Row {
                        count: c::RowCount::One,
                        fields: parts(&action.outputs, instance, schema, types),
                    },
                },
                checks: checks(&action.inputs, instance, schema),
                refusals: action.refusals.iter().map(|r| r.code.clone()).collect(),
            })
        } else {
            let query = schema.queries.iter().find(|q| q.name == name)?;
            Some(Callable {
                target: c::Target::Query(call),
                signature: c::Signature {
                    inputs: parts(&query.inputs, instance, schema, types),
                    result: c::ResultShape::Row {
                        count: match query.shape {
                            QueryShape::One => c::RowCount::One,
                            QueryShape::Optional => c::RowCount::Optional,
                            QueryShape::Many => c::RowCount::Many,
                        },
                        fields: parts(&query.outputs, instance, schema, types),
                    },
                },
                checks: checks(&query.inputs, instance, schema),
                refusals: Vec::new(),
            })
        }
    }

    pub fn reads_errors(
        &self,
        instance: &str,
        types: &mut Types,
        site: c::Site,
    ) -> Vec<c::ErrorSource> {
        let Some((_, schema)) = self.instance(instance) else {
            return Vec::new();
        };
        schema
            .queries
            .iter()
            .filter(|q| q.shape == QueryShape::One)
            .filter_map(|q| self.call(instance, &q.name, types))
            .flat_map(|call| member_errors(&call, site, &call.checks))
            .collect()
    }

    pub fn type_name(&self, name: &w::TypeName) -> Option<c::Type> {
        match name {
            w::TypeName::Qualified(name) => {
                let (instance, schema) = self.instance(&name.concept.value)?;
                named_type(instance, schema, &name.item.value)
            }
            w::TypeName::Local(words) => {
                let name = words
                    .iter()
                    .map(|word| word.value.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                if matches!(name.as_str(), "Boolean" | "Count" | "Text" | "Time") {
                    return Some(c::Type::Value(name));
                }
                let mut found = None;
                for instance in &self.app.instances {
                    if let Some(ty) = self
                        .concepts
                        .get(&instance.concept.text)
                        .and_then(|schema| named_type(instance, schema, &name))
                    {
                        if found.as_ref().is_some_and(|previous| previous != &ty) {
                            return None;
                        }
                        found = Some(ty);
                    }
                }
                found
            }
        }
    }

    pub fn classifications(&self, value: &str) -> Vec<(String, String)> {
        let mut choices = Vec::new();
        for instance in &self.app.instances {
            if let Some(schema) = self.concepts.get(&instance.concept.text) {
                for classification in &schema.classifications {
                    if classification.values.iter().any(|v| v == value) {
                        let choice = (schema.concept.clone(), classification.name.clone());
                        if !choices.contains(&choice) {
                            choices.push(choice);
                        }
                    }
                }
            }
        }
        choices
    }
}

fn named_type(instance: &app::Instance, schema: &Schema, name: &str) -> Option<c::Type> {
    if let Some(binding) = instance.bindings.iter().find(|b| b.parameter.text == name) {
        return Some(c::Type::Identity(bound(binding)));
    }
    if let Some(identity) = schema
        .sets
        .iter()
        .find(|set| set.member.as_deref() == Some(name) && set.owner == schema::Owner::Concept)
        .and_then(|set| owned(instance, set))
    {
        return Some(c::Type::Identity(vec![identity]));
    }
    if schema
        .classifications
        .iter()
        .any(|classification| classification.name == name)
    {
        return Some(c::Type::Classification {
            concept: schema.concept.clone(),
            name: name.to_owned(),
        });
    }
    schema
        .value_types
        .iter()
        .any(|value| value == name)
        .then(|| c::Type::Value(name.to_owned()))
}

fn bound(binding: &app::Binding) -> Vec<c::Identity> {
    binding
        .types
        .iter()
        .map(|ty| c::Identity {
            instance: ty.instance.text.clone(),
            member: ty.member.text.clone(),
            set: ty.set.clone(),
        })
        .collect()
}

fn owned(instance: &app::Instance, set: &schema::Set) -> Option<c::Identity> {
    Some(c::Identity {
        instance: instance.name.text.clone(),
        set: set.name.clone(),
        member: set.member.clone()?,
    })
}

fn parts(
    parts: &[schema::Part],
    instance: &app::Instance,
    schema: &Schema,
    types: &mut Types,
) -> Vec<c::Field> {
    parts
        .iter()
        .map(|part| {
            let ty = schema_type(&part.ty, instance, schema, types);
            let ty = match part.count {
                Count::Set => list(types, ty, c::ListOrder::Set),
                Count::Seq => list(types, ty, c::ListOrder::Sequence),
                _ => ty,
            };
            c::Field {
                name: part.name.clone(),
                value: c::Value::present(ty).maybe(part.count == Count::Optional),
            }
        })
        .collect()
}

fn schema_type(
    ty: &schema::Type,
    instance: &app::Instance,
    schema: &Schema,
    types: &mut Types,
) -> c::TypeId {
    match ty {
        schema::Type::Value(name) => types.builtin(name),
        schema::Type::Classification(name) => types.known(c::Type::Classification {
            concept: schema.concept.clone(),
            name: name.clone(),
        }),
        schema::Type::Member { set } | schema::Type::SubsetMember { set, .. } => {
            let kinds = schema.sets.iter().find(|s| s.name == *set).and_then(|s| {
                if s.owner == schema::Owner::Concept {
                    owned(instance, s).map(|kind| vec![kind])
                } else {
                    instance
                        .bindings
                        .iter()
                        .find(|b| Some(&b.parameter.text) == s.member.as_ref())
                        .map(bound)
                }
            });
            kinds.map_or(Types::INVALID, |kinds| {
                types.known(c::Type::Identity(kinds))
            })
        }
        schema::Type::Collection {
            collection,
            element,
            ..
        } => {
            let element = schema_type(element, instance, schema, types);
            list(
                types,
                element,
                match collection {
                    concept::written::Collection::Set => c::ListOrder::Set,
                    concept::written::Collection::Seq => c::ListOrder::Sequence,
                },
            )
        }
    }
}

fn list(types: &mut Types, ty: c::TypeId, order: c::ListOrder) -> c::TypeId {
    types.known(c::Type::List {
        element: c::Value::present(ty),
        order,
    })
}

fn checks(
    inputs: &[schema::Part],
    instance: &app::Instance,
    schema: &Schema,
) -> Vec<c::MemberCheck> {
    inputs
        .iter()
        .filter_map(|part| {
            let (schema::Type::Member { set } | schema::Type::SubsetMember { set, .. }) = &part.ty
            else {
                return None;
            };
            let set = schema
                .sets
                .iter()
                .find(|s| s.name == *set && s.owner == schema::Owner::Concept)?;
            let mut letters = part.name.chars();
            let code = format!(
                "{}{}NotFound",
                letters.next()?.to_uppercase(),
                letters.as_str()
            );
            Some(c::MemberCheck {
                part: part.name.clone(),
                identity: owned(instance, set)?,
                code,
            })
        })
        .collect()
}

pub(super) fn member_errors(
    call: &Callable,
    site: c::Site,
    checks: &[c::MemberCheck],
) -> Vec<c::ErrorSource> {
    let action = match &call.target {
        c::Target::Action(action) => action,
        c::Target::Query(query)
            if matches!(
                call.signature.result,
                c::ResultShape::Row {
                    count: c::RowCount::One,
                    ..
                }
            ) =>
        {
            query
        }
        _ => return Vec::new(),
    };
    checks
        .iter()
        .map(|check| c::ErrorSource {
            code: check.code.clone(),
            site,
            origin: c::ErrorOrigin::NotFound(
                action.clone(),
                check.part.clone(),
                check.identity.clone(),
            ),
        })
        .collect()
}
