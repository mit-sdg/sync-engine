//! Resolves the state as written into a checked schema.

mod classifications;
mod fields;
mod names;
mod rules;
mod subsets;
mod types;
mod warnings;

use crate::errors::Diagnostic;
use crate::schema::{Schema, SingletonCount};
use crate::written::{Collection, Concept, Count, Declaration, Member, TopLevel};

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
    let classifications = classifications::collect(&names, &mut schema, diagnostics);
    let subsets = subsets::check(&names, &classifications, &mut schema, diagnostics);
    fields::check(&names, &classifications, &subsets, &mut schema, diagnostics);
    rules::check(concept, &names, &classifications, &mut schema, diagnostics);

    for line in &concept.state {
        match line {
            TopLevel::Rule(rule) => schema.rules.push(rule.text.clone()),
            TopLevel::Declaration(declaration) => {
                collect_rules(&declaration.members, &mut schema.rules)
            }
            TopLevel::Containment(_) => {}
        }
    }
    warnings::check(&names, &subsets, &schema, diagnostics);
    schema
}

fn collect_rules(members: &[Member], rules: &mut Vec<String>) {
    for member in members {
        match member {
            Member::Rule(rule) => rules.push(rule.text.clone()),
            Member::Field(field) => collect_rules(&field.members, rules),
            Member::Classification(_) | Member::Unique(_) => {}
        }
    }
}

enum Form {
    Collection(Collection),
    Singleton(SingletonCount),
}

fn form(declaration: &Declaration) -> Form {
    match declaration.count {
        Count::Set => Form::Collection(Collection::Set),
        Count::Seq => Form::Collection(Collection::Seq),
        Count::One => Form::Singleton(SingletonCount::Exactly),
        Count::Optional => Form::Singleton(SingletonCount::AtMost),
    }
}
