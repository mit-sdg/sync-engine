//! Resolves the state as written into a checked schema.

mod classifications;
mod containment;
mod fields;
mod names;
mod types;
mod warnings;

use crate::errors::Diagnostic;
use crate::schema::{Field, Schema, Type};
use crate::written::{Concept, Member, TopLevel};

pub fn check(concept: &Concept, diagnostics: &mut Vec<Diagnostic>) -> Schema {
    let mut schema = Schema {
        concept: concept.name.text.clone(),
        parameters: Vec::new(),
        sets: Vec::new(),
        singletons: Vec::new(),
        subsets: Vec::new(),
        classifications: Vec::new(),
        containments: Vec::new(),
        value_types: Vec::new(),
        rules: Vec::new(),
    };
    let names = names::collect(concept, &mut schema, diagnostics);
    classifications::collect(&names, &mut schema, diagnostics);
    fields::check(&names, &mut schema, diagnostics);
    containment::check(concept, &names.rejected, &mut schema, diagnostics);

    for line in &concept.state {
        match line {
            TopLevel::Rule(rule) => schema.rules.push(rule.text.clone()),
            TopLevel::Declaration(declaration) => {
                collect_rules(&declaration.members, &mut schema.rules)
            }
            TopLevel::Containment(_) => {}
        }
    }
    let blocks = schema
        .sets
        .iter()
        .map(|set| &set.fields)
        .chain(schema.singletons.iter().map(|singleton| &singleton.fields))
        .chain(schema.subsets.iter().map(|subset| &subset.fields));
    for fields in blocks {
        collect_field_values(fields, &mut schema.value_types);
    }
    schema
}

fn collect_rules(members: &[Member], rules: &mut Vec<String>) {
    for member in members {
        match member {
            Member::Rule(rule) => rules.push(rule.text.clone()),
            Member::Field(field) => collect_rules(&field.members, rules),
            Member::Unique(_) => {}
        }
    }
}

fn collect_field_values(fields: &[Field], values: &mut Vec<String>) {
    for field in fields {
        collect_value(&field.ty, values);
    }
}

fn collect_value(ty: &Type, values: &mut Vec<String>) {
    match ty {
        Type::Value(name) if !values.contains(name) => values.push(name.clone()),
        Type::Collection {
            element, fields, ..
        } => {
            collect_value(element, values);
            collect_field_values(fields, values);
        }
        _ => {}
    }
}
