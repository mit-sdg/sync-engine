//! Resolves a written concept into a checked schema.

mod classifications;
mod containment;
mod fields;
mod names;
mod resolve;
mod signatures;
mod stages;
mod types;
mod warnings;

pub(super) use signatures::{check_refusals, reject_query_refusals};

use crate::problem::Problem;
use crate::schema::Schema;
use crate::written::{Concept, Member, TopLevel};

struct Check<'a> {
    schema: Schema,
    resolver: resolve::Resolver,
    problems: &'a mut Vec<Problem>,
}

pub fn check(concept: &Concept, problems: &mut Vec<Problem>) -> Schema {
    let mut check = Check {
        schema: Schema {
            concept: concept.name.text.clone(),
            ..Schema::default()
        },
        resolver: resolve::Resolver::default(),
        problems,
    };
    let blocks = check.bind_names(concept);
    check.bind_classifications(&blocks);
    check.check_fields(&blocks);
    check.check_containments(concept);
    for line in &concept.state {
        match line {
            TopLevel::Rule(rule) => check.schema.rules.push(rule.text.clone()),
            TopLevel::Declaration(declaration) => {
                collect_rules(&declaration.members, &mut check.schema.rules)
            }
            TopLevel::Unrecognized(line) => check.check_unread_block(&line.members),
            TopLevel::Containment(_) => {}
        }
    }
    check.check_signatures(concept);
    check.schema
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
