//! Resolves the state as written into a checked schema.

mod classifications;
mod containment;
mod fields;
mod names;
mod resolve;
mod stages;
mod types;
mod warnings;

use crate::errors::Diagnostic;
use crate::schema::Schema;
use crate::written::{Concept, Member, TopLevel};

pub fn check(
    concept: &Concept,
    _unrecognized: &[String],
    diagnostics: &mut Vec<Diagnostic>,
) -> Schema {
    let mut schema = Schema {
        concept: concept.name.text.clone(),
        ..Schema::default()
    };
    let mut resolver = resolve::Resolver::default();
    let names = names::collect(concept, &mut resolver, &mut schema, diagnostics);
    classifications::collect(&names, &mut resolver, &mut schema, diagnostics);
    fields::check(&names, &mut resolver, &mut schema, diagnostics);
    containment::check(concept, &resolver, &mut schema, diagnostics);

    for line in &concept.state {
        match line {
            TopLevel::Rule(rule) => schema.rules.push(rule.text.clone()),
            TopLevel::Declaration(declaration) => {
                collect_rules(&declaration.members, &mut schema.rules)
            }
            TopLevel::Containment(_) | TopLevel::Unrecognized(_) => {}
        }
    }
    schema
}

fn collect_rules(members: &[Member], rules: &mut Vec<String>) {
    for member in members {
        match member {
            Member::Rule(rule) => rules.push(rule.text.clone()),
            Member::Field(field) => collect_rules(&field.members, rules),
            Member::Unique(_) | Member::Unrecognized(_) => {}
        }
    }
}
