//! Resolves instances and parameter bindings.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use concept::schema::{Owner, Schema};

use crate::Diagnostic;
use crate::messages::Problem::*;
use crate::schema::{App, Binding, Instance, OwnedType};
use crate::written;

pub(crate) fn check(
    app: written::App,
    concepts: &HashMap<String, Schema>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<App> {
    // An unresolved name still prevents follow-on errors in bindings.
    let mut names = HashMap::new();
    let instances: Vec<_> = app
        .instances
        .iter()
        .filter_map(|instance| {
            let bindings = instance.bindings.as_deref()?;
            let name = instance.name();
            let concept = &instance.concept;
            let schema = concepts.get(&concept.text);
            if schema.is_none() {
                diagnostics.push(UnknownConcept(&concept.text).at(concept.at));
            }
            match names.entry(name.text.as_str()) {
                Entry::Vacant(entry) => {
                    entry.insert(schema);
                }
                Entry::Occupied(mut entry) => {
                    diagnostics.push(DuplicateInstance(&name.text).at(name.at));
                    entry.insert(None);
                }
            }
            schema.map(|schema| (instance, bindings, schema))
        })
        .collect();
    for instance in &app.instances {
        names.entry(instance.name().text.as_str()).or_insert(None);
    }

    let instances = instances
        .into_iter()
        .map(|(instance, bindings, schema)| Instance {
            name: instance.name().clone(),
            concept: instance.concept.clone(),
            bindings: check_bindings(instance, bindings, schema, &names, diagnostics),
        })
        .collect();
    if !diagnostics.is_empty() {
        return None;
    }
    Some(App {
        name: app.name?,
        instances,
    })
}

fn check_bindings(
    instance: &written::Instance,
    bindings: &[written::Binding],
    schema: &Schema,
    names: &HashMap<&str, Option<&Schema>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Binding> {
    let mut bound = HashSet::new();
    let bindings = bindings
        .iter()
        .filter_map(|binding| {
            let parameter = &binding.parameter;
            if !schema.parameters.contains(&parameter.text) {
                diagnostics
                    .push(UnknownParameter(&schema.concept, &parameter.text).at(parameter.at));
                return None;
            }
            if !bound.insert(parameter.text.as_str()) {
                diagnostics.push(DuplicateParameter(&parameter.text).at(parameter.at));
                return None;
            }
            Some(Binding {
                parameter: parameter.clone(),
                types: check_types(&binding.types, names, diagnostics),
            })
        })
        .collect();

    for parameter in &schema.parameters {
        if !bound.contains(parameter.as_str()) {
            let name = instance.name();
            diagnostics.push(MissingParameter(&name.text, parameter).at(name.at));
        }
    }
    bindings
}

fn check_types(
    types: &[written::QualifiedType],
    names: &HashMap<&str, Option<&Schema>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<OwnedType> {
    let mut seen = HashSet::new();
    types
        .iter()
        .filter_map(|ty| {
            let instance = ty.instance.text.as_str();
            let member = ty.member.text.as_str();
            let schema = match names.get(instance) {
                Some(schema) => (*schema)?,
                None => {
                    diagnostics.push(UnknownInstance(instance).at(ty.instance.at));
                    return None;
                }
            };
            let set = schema
                .sets
                .iter()
                .find(|set| set.owner == Owner::Concept && set.member.as_deref() == Some(member));
            let Some(set) = set else {
                diagnostics.push(NotOwnedType(instance, member).at(ty.member.at));
                return None;
            };
            if !seen.insert((instance, member)) {
                diagnostics.push(DuplicateType(instance, member).at(ty.instance.at));
                return None;
            }
            Some(OwnedType {
                instance: ty.instance.clone(),
                member: ty.member.clone(),
                set: set.name.clone(),
            })
        })
        .collect()
}
