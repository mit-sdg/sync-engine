//! Checks containment sentences in source order.

use crate::problem::{ContainmentSpelling, Key, ProblemKind::*, SetName};
use crate::schema::ContainmentRule;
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
                        Key::Member(name.clone()),
                        Key::Set(name.clone()),
                    ])),
            );
            return None;
        };
        let set = &self.schema.sets[index];
        let plural_subject = set.member != member.text;
        if plural_subject {
            self.problems.push(
                ContainmentSetName(Box::new(ContainmentSpelling {
                    set: set.name.clone(),
                    member: set.member.clone(),
                    qualifier: qualifier.map(|name| name.text.clone()),
                    target: sentence.target.text.clone(),
                }))
                .at(member.at),
            );
        }
        let domain = SetName::Written(set.name.clone());
        let has_subject = qualifier.is_none_or(|name| {
            if self.resolver.qualifier(&domain, &name.text).is_some() {
                return true;
            }
            self.problems.push(
                UnknownContainmentSubject(name.text.clone(), set.member.clone())
                    .at(name.at)
                    .needing(Key::Qualifier(domain.clone(), name.text.clone())),
            );
            false
        });
        let target = &sentence.target;
        if self.resolver.qualifier(&domain, &target.text).is_none() {
            self.problems.push(
                UnknownContainmentTarget(target.text.clone(), set.name.clone())
                    .at(target.at)
                    .needing(Key::Qualifier(domain, target.text.clone())),
            );
            return None;
        }
        if plural_subject || !has_subject {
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

        Some(ContainmentRule {
            set: set.name.clone(),
            subject: subject.map(str::to_owned),
            target: target.text.clone(),
        })
    }
}
