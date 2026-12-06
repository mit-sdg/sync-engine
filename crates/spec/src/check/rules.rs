//! Checks uniqueness lines and containment sentences.

use std::collections::HashSet;

use crate::errors::{self, Diagnostic};
use crate::schema::{ContainmentRule, Field, Schema, Type, Unique};
use crate::written::{Collection, Concept, Containment, Member, TopLevel, UniqueLine};

use super::classifications::Classifications;
use super::fields;
use super::names::{Names, Scope};

pub(super) fn check(
    concept: &Concept,
    names: &Names<'_>,
    classifications: &Classifications<'_>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for block in &names.blocks {
        let members = &block.declaration.members;
        match block.scope {
            Scope::Set(set) => {
                let set = &mut schema.sets[set];
                check_block(
                    members,
                    &[],
                    &[],
                    &mut set.fields,
                    Some(&mut set.uniques),
                    diagnostics,
                );
            }
            Scope::Singleton(singleton) => {
                let singleton = &mut schema.singletons[singleton];
                check_block(members, &[], &[], &mut singleton.fields, None, diagnostics);
            }
            Scope::Subset { set, qualifier } => {
                let parent = &schema.sets[set];
                if let Some(subset) = schema
                    .subsets
                    .iter_mut()
                    .find(|subset| subset.set == parent.name && subset.qualifier == qualifier.text)
                {
                    check_block(
                        members,
                        fields::set_members(names, set),
                        &parent.fields,
                        &mut subset.fields,
                        Some(&mut subset.uniques),
                        diagnostics,
                    );
                }
            }
            Scope::DuplicateSubset(_) => {}
        }
    }

    for line in &concept.state {
        if let TopLevel::Containment(sentence) = line
            && let Some(rule) = containment(sentence, names, classifications, schema, diagnostics)
        {
            schema.containments.push(rule);
        }
    }
}

fn check_block(
    members: &[Member],
    inherited: &[Member],
    inherited_fields: &[Field],
    fields: &mut [Field],
    uniques: Option<&mut Vec<Unique>>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(uniques) = uniques {
        let written: HashSet<_> = members
            .iter()
            .chain(inherited)
            .filter_map(fields::name)
            .collect();
        let mut next = 0;
        for member in members {
            if let Member::Unique(line) = member {
                if let Some(unique) =
                    unique_line(line, &written, fields, inherited_fields, diagnostics)
                {
                    uniques.insert(next, unique);
                    next += 1;
                }
            } else if let Some(name) = fields::name(member)
                && uniques
                    .get(next)
                    .is_some_and(|unique| unique.fields == [name])
            {
                // Keep each line in source order with the modifiers already checked.
                next += 1;
            }
        }
    } else {
        for member in members {
            if let Member::Unique(line) = member {
                diagnostics.push(errors::unique_singleton_line(line.at));
            }
        }
    }

    for field in fields {
        if let Type::Collection {
            collection: Collection::Set,
            fields,
            uniques,
            ..
        } = &mut field.ty
            && let Some(Member::Field(line)) = members
                .iter()
                .find(|member| fields::name(member).as_ref() == Some(&field.name))
            && !line.members.is_empty()
        {
            check_block(&line.members, &[], &[], fields, Some(uniques), diagnostics);
        }
    }
}

fn unique_line(
    line: &UniqueLine,
    written: &HashSet<String>,
    fields: &[Field],
    inherited_fields: &[Field],
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Unique> {
    let mut resolved = Vec::new();
    for name in &line.fields {
        if let Some(field) = fields
            .iter()
            .chain(inherited_fields)
            .find(|field| field.name == name.text)
        {
            if matches!(field.ty, Type::Collection { .. }) {
                diagnostics.push(errors::unique_collection(name.at));
            } else {
                resolved.push((name, field));
            }
        } else if !written.contains(&name.text) {
            diagnostics.push(errors::unknown_unique_field(name.at, &name.text));
        }
    }
    // A rejected field invalidates the line even if its declaration already drew an error.
    if resolved.len() != line.fields.len() {
        return None;
    }
    for (name, field) in &resolved {
        if field.optional {
            diagnostics.push(errors::optional_unique_field(name.at, &name.text));
        }
    }
    Some(Unique {
        fields: resolved
            .into_iter()
            .map(|(name, _)| name.text.clone())
            .collect(),
    })
}

fn containment(
    sentence: &Containment,
    names: &Names<'_>,
    classifications: &Classifications<'_>,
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
    let Some(set_index) = schema.sets.iter().position(|set| set.member == member.text) else {
        if !names
            .rejected_sets
            .iter()
            .any(|&(_, rejected)| rejected == Some(member.text.as_str()))
        {
            let diagnostic = match schema.sets.iter().find(|set| set.name == member.text) {
                Some(set) => errors::containment_set_name(
                    member.at,
                    &set.name,
                    &set.member,
                    qualifier.map(|name| name.text.as_str()),
                    &sentence.target.text,
                ),
                None => errors::unknown_containment_member(member.at, &member.text),
            };
            diagnostics.push(diagnostic);
        }
        return None;
    };
    let set = &schema.sets[set_index];
    let has_subset = |qualifier: &str| {
        schema
            .subsets
            .iter()
            .any(|subset| subset.set == set.name && subset.qualifier == qualifier)
    };
    let rejected_stage = |qualifier: &str| {
        classifications
            .rejected_stages
            .contains(&(set_index, qualifier))
    };

    if let Some(qualifier) = qualifier
        && !has_subset(&qualifier.text)
    {
        if !rejected_stage(&qualifier.text) {
            diagnostics.push(errors::unknown_containment_subject(
                qualifier.at,
                &qualifier.text,
                &member.text,
            ));
        }
        return None;
    }

    let target = &sentence.target;
    if !has_subset(&target.text) {
        if !rejected_stage(&target.text) {
            diagnostics.push(errors::unknown_containment_target(
                target.at,
                &target.text,
                &set.name,
            ));
        }
        return None;
    }

    let subject = qualifier.map(|name| name.text.as_str());
    match subject {
        None => diagnostics.push(errors::whole_set_containment(
            member.at,
            &set.name,
            &target.text,
        )),
        Some(subject) if subject != target.text => {
            let has_rule = |subject: &str, target: &str| {
                schema.containments.iter().any(|rule| {
                    rule.set == set.name
                        && rule.subject.as_deref() == Some(subject)
                        && rule.target == target
                })
            };
            if has_rule(&target.text, subject) && !has_rule(subject, &target.text) {
                diagnostics.push(errors::equal_containment_subsets(
                    sentence.at,
                    subject,
                    &target.text,
                    &set.name,
                ));
            }
        }
        Some(_) => {}
    }

    Some(ContainmentRule {
        set: set.name.clone(),
        subject: subject.map(str::to_owned),
        target: target.text.clone(),
    })
}
