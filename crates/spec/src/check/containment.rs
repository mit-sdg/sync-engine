//! Checks containment sentences in source order.

use crate::errors::{self, Diagnostic};
use crate::schema::{ContainmentRule, Schema};
use crate::written::{Concept, Containment, TopLevel};

pub(super) fn check(
    concept: &Concept,
    rejected: &[String],
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for line in &concept.state {
        if let TopLevel::Containment(sentence) = line
            && let Some(rule) = containment(sentence, rejected, schema, diagnostics)
        {
            schema.containments.push(rule);
        }
    }
}

fn containment(
    sentence: &Containment,
    rejected: &[String],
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
    let Some(set) = schema
        .sets
        .iter()
        .find(|set| set.member == member.text)
        .or_else(|| schema.sets.iter().find(|set| set.name == member.text))
    else {
        if !rejected.contains(&member.text) {
            diagnostics.push(errors::unknown_containment_member(member.at, &member.text));
        }
        return None;
    };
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
    let has_subset = |qualifier: &str| {
        schema
            .subsets
            .iter()
            .any(|subset| subset.set == set.name && subset.qualifier == qualifier)
    };

    let unknown_subject = qualifier.filter(|qualifier| !has_subset(&qualifier.text));
    if let Some(qualifier) = unknown_subject
        && !rejected.contains(&qualifier.text)
    {
        diagnostics.push(errors::unknown_containment_subject(
            qualifier.at,
            &qualifier.text,
            &set.member,
        ));
    }

    let target = &sentence.target;
    if !has_subset(&target.text) {
        if !rejected.contains(&target.text) {
            diagnostics.push(errors::unknown_containment_target(
                target.at,
                &target.text,
                &set.name,
            ));
        }
        return None;
    }
    if plural_subject || unknown_subject.is_some() {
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
