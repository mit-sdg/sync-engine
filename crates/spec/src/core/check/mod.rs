//! Resolves the state as written into a checked schema.

mod classifications;
mod containment;
pub(crate) mod fields;
pub(crate) mod names;
pub(crate) mod resolve;
mod stages;
mod types;
mod warnings;

use std::collections::HashMap;

use crate::Position;
use crate::problem::Problem;
use crate::schema::Schema;
use crate::written::{Concept, Member, TopLevel};

struct Check<'a> {
    schema: Schema,
    resolver: resolve::Resolver,
    problems: &'a mut Vec<Problem>,
    rejected: HashMap<Position, usize>,
}

pub fn check(concept: &Concept, problems: &mut Vec<Problem>) -> Schema {
    let mut check = Check {
        schema: Schema {
            concept: concept.name.text.clone(),
            ..Schema::default()
        },
        resolver: resolve::Resolver::default(),
        problems,
        rejected: HashMap::new(),
    };
    let mut blocks = check.bind_names(concept);
    check.bind_classifications(concept, &mut blocks);
    check.check_fields(&blocks);
    check.check_containments(concept);
    let mut schema = check.schema;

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
