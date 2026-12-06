//! Checks containment sentences in source order.

use crate::problem::{ContainmentSpelling, Key, MemberSpelling, ProblemKind::*, SetName};
use crate::schema::{ContainmentRule, SubsetKind};
use crate::written::{Concept, Containment, TopLevel};

use super::Check;

impl Check<'_> {
    pub(super) fn check_containments(&mut self, concept: &Concept) {
        for line in &concept.state {
            if let TopLevel::Containment(sentence) = line
                && let Some(rule) = self.containment(sentence)
            {
                self.schema.containments.push(rule);
            }
        }
    }

    fn containment(&mut self, sentence: &Containment) -> Option<ContainmentRule> {
        let (qualifier, member) = match sentence.subject.as_slice() {
            [member] => (None, member),
            [qualifier, member] => (Some(qualifier), member),
            _ => {
                self.problems
                    .push(ContainmentSubjectWordCount.at(sentence.at));
                return None;
            }
        };
        let Some(&index) = self
            .resolver
            .members
            .get(&member.text)
            .or_else(|| self.resolver.sets.get(&member.text))
        else {
            let name = &member.text;
            self.problems.push(
                UnknownContainmentMember(name.clone())
                    .at(member.at)
                    .needing(Key::Any(vec![
                        Key::RequiredMember(name.clone(), MemberSpelling::Written),
                        Key::Set(name.clone()),
                    ])),
            );
            return None;
        };
        let set = &self.schema.sets[index];
        let plural_subject = set.member.as_deref() != Some(&member.text);
        if plural_subject {
            let problem = if let Some(singular) = &set.member {
                ContainmentSetName(Box::new(ContainmentSpelling {
                    set: set.name.clone(),
                    member: singular.clone(),
                    qualifier: qualifier.map(|name| name.text.clone()),
                    target: sentence.target.text.clone(),
                }))
                .at(member.at)
            } else {
                UnavailableType(set.name.clone())
                    .at(member.at)
                    .needing(Key::MemberOfSet(set.name.clone()))
            };
            self.problems.push(problem);
        }
        let domain = SetName::Written(set.name.clone());
        let subject_index = qualifier.and_then(|name| {
            let index = self.resolver.qualifier(&domain, &name.text);
            if index.is_none() {
                self.problems.push(
                    UnknownContainmentSubject(
                        name.text.clone(),
                        set.member.as_ref().unwrap_or(&member.text).clone(),
                    )
                    .at(name.at)
                    .needing(Key::Qualifier(domain.clone(), name.text.clone())),
                );
            }
            index
        });
        let target = &sentence.target;
        let Some(target_index) = self.resolver.qualifier(&domain, &target.text) else {
            self.problems.push(
                UnknownContainmentTarget(target.text.clone(), set.name.clone())
                    .at(target.at)
                    .needing(Key::Qualifier(domain, target.text.clone())),
            );
            return None;
        };
        if plural_subject || (qualifier.is_some() && subject_index.is_none()) {
            return None;
        }

        let subject = qualifier.map(|name| name.text.as_str());
        if subject == Some(target.text.as_str()) {
            self.problems
                .push(SelfContainment((target.text).to_owned()).at(target.at));
            return None;
        }
        let has_rule = |subject: Option<&str>, target: &str| {
            self.schema.containments.iter().any(|rule| {
                rule.set == set.name && rule.subject.as_deref() == subject && rule.target == target
            })
        };
        if has_rule(subject, &target.text) {
            self.problems.push(RepeatedContainment.at(sentence.at));
            return None;
        }
        match subject {
            None => self.problems.push(
                WholeSetContainment((set.name).to_owned(), (target.text).to_owned()).at(member.at),
            ),
            Some(subject) if has_rule(Some(&target.text), subject) => {
                self.problems.push(
                    EqualContainmentSubsets(Box::new((
                        subject.into(),
                        target.text.clone(),
                        set.name.clone(),
                    )))
                    .at(sentence.at),
                );
            }
            Some(_) => {}
        }

        if let (Some(subject), Some(index)) = (subject, subject_index) {
            let kind = &self.schema.subsets[index].kind;
            if matches!(kind, SubsetKind::Stage { .. })
                && *kind == self.schema.subsets[target_index].kind
            {
                self.problems.push(
                    DisjointStageContainment(subject.into(), target.text.clone()).at(sentence.at),
                );
            }
        }

        Some(ContainmentRule {
            set: set.name.clone(),
            subject: subject.map(str::to_owned),
            target: target.text.clone(),
        })
    }
}
