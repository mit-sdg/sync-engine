//! Checks containment sentences in source order.

use crate::errors::{self, Diagnostic};
use crate::schema::{ContainmentRule, Schema};
use crate::written::{Concept, Containment, TopLevel};

use super::resolve::{Resolver, SetName};

pub(super) fn check(
    concept: &Concept,
    resolver: &Resolver,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for line in &concept.state {
        if let TopLevel::Containment(sentence) = line
            && let Some(rule) = containment(sentence, resolver, schema, diagnostics)
        {
            schema.containments.push(rule);
        }
    }
}

fn containment(
    sentence: &Containment,
    resolver: &Resolver,
    schema: &Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ContainmentRule> {
    let (qualifier, member) = match sentence.subject.as_slice() {
        [member] => (None, member),
        [qualifier, member] => (Some(qualifier), member),
        _ => {
            diagnostics.push(errors::containment_subject_word_count(sentence.at));
            return None;
        }
    };
    let index = resolver
        .members
        .get(&member.text)
        .or(|| resolver.sets.get(&member.text))
        .copied()
        .require(diagnostics, || {
            errors::unknown_containment_member(member.at, &member.text)
        })?;
    let set = &schema.sets[index];
    let plural_subject = set.member != member.text;
    if plural_subject {
        diagnostics.push(errors::containment_set_name(
            member.at,
            &set.name,
            &set.member,
            qualifier.map(|name| name.text.as_str()),
            &sentence.target.text,
        ));
    }
    let domain = SetName::Written(set.name.clone());
    let has_subject = qualifier.is_none_or(|name| {
        resolver
            .qualifier(&domain, &name.text)
            .require(diagnostics, || {
                errors::unknown_containment_subject(name.at, &name.text, &set.member)
            })
            .is_some()
    });
    let target = &sentence.target;
    resolver
        .qualifier(&domain, &target.text)
        .require(diagnostics, || {
            errors::unknown_containment_target(target.at, &target.text, &set.name)
        })?;
    if plural_subject || !has_subject {
        return None;
    }

    let subject = qualifier.map(|name| name.text.as_str());
    if subject == Some(target.text.as_str()) {
        diagnostics.push(errors::self_containment(target.at, &target.text));
        return None;
    }
    let has_rule = |subject: Option<&str>, target: &str| {
        schema.containments.iter().any(|rule| {
            rule.set == set.name && rule.subject.as_deref() == subject && rule.target == target
        })
    };
    if has_rule(subject, &target.text) {
        diagnostics.push(errors::repeated_containment(sentence.at));
        return None;
    }
    match subject {
        None => diagnostics.push(errors::whole_set_containment(
            member.at,
            &set.name,
            &target.text,
        )),
        Some(subject) if has_rule(Some(&target.text), subject) => {
            diagnostics.push(errors::equal_containment_subsets(
                sentence.at,
                subject,
                &target.text,
                &set.name,
            ));
        }
        Some(_) => {}
    }

    Some(ContainmentRule {
        set: set.name.clone(),
        subject: subject.map(str::to_owned),
        target: target.text.clone(),
    })
}
