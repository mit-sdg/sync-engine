//! Warnings for potentially misread names.

use crate::Position;
use crate::core::one_edit_apart;
use crate::problem::{ProblemKind::*, SubsetSpelling};
use crate::schema::{Declared, Owner};
use crate::written::Name;

use super::{Check, resolve::BlockId};

impl Check<'_> {
    pub(super) fn warn_subset(&mut self, qualifier: &Name, base: &Name, parent: usize) {
        let parent = &self.schema.sets[parent];
        if let Some(index) = self.resolver.members.get(&qualifier.text)
            && let owner = &self.schema.sets[*index]
            && (owner.name != parent.name || owner.owner == Owner::Parameter)
        {
            self.problems.push(
                AccidentalSubset(Box::new(SubsetSpelling {
                    qualifier: qualifier.text.clone(),
                    base: base.text.clone(),
                    parent: parent.name.clone(),
                    owner_set: owner.name.clone(),
                    owner: owner.owner.clone(),
                    collection: owner.collection,
                }))
                .at(qualifier.at),
            );
        }
    }

    pub(super) fn warn_field(&mut self, at: Position, name: &str) {
        if let Some(keyword) = ["optional", "unique"]
            .into_iter()
            .find(|keyword| one_edit_apart(name, keyword))
        {
            self.problems
                .push(KeywordLikeField(name.to_owned(), keyword.to_owned()).at(at));
        }
    }

    pub(super) fn warn_value_type(&mut self, at: Position, name: &str) {
        if let Some(&index) = self.resolver.sets.get(name)
            && let Some(member) = &self.schema.sets[index].member
        {
            self.problems
                .push(ValueTypeIsSetName(name.into(), member.clone()).at(at));
            return;
        }
        if let Some((set, member)) = self.schema.sets.iter().find_map(|set| {
            let member = set.member.as_deref()?;
            (set.declared == Declared::Written
                && set.name.strip_suffix('s') == Some(member)
                && irregular_plural(&set.name, name))
            .then_some((set, member))
        }) {
            self.problems.push(
                ImplicitSetSingular(
                    name.into(),
                    Box::new((set.name.clone(), member.into(), set.collection)),
                )
                .at(at),
            );
            return;
        }
        // Short names are too easily mistaken for typos.
        if name.chars().count() < 5 {
            return;
        }
        // Set member types already include parameters.
        let mut known = self
            .schema
            .sets
            .iter()
            .filter_map(|set| set.member.as_deref())
            .chain(
                self.schema
                    .classifications
                    .iter()
                    .map(|ty| ty.name.as_str()),
            );
        if let Some(known) =
            known.find(|known| known.chars().count() >= 5 && one_edit_apart(name, known))
        {
            self.problems
                .push(NearValueType(name.to_owned(), known.to_owned()).at(at));
        }
    }

    pub(super) fn warn_parameter_plural(&mut self, at: Position, plural: &str) -> bool {
        let Some(parameter) = self
            .schema
            .parameters
            .iter()
            .find(|member| irregular_plural(plural, member))
        else {
            return false;
        };
        self.problems
            .push(ImplicitParameterSingular(plural.to_owned(), parameter.to_owned()).at(at));
        true
    }

    pub(super) fn warn_pair_fields(&mut self, fields: Vec<PairField>) {
        for field in fields {
            let Some((owner, _)) = self.resolver.field(&field.element, &field.name) else {
                continue;
            };
            let (set, qualifier) = match owner {
                BlockId::Set(set) => (set, None),
                BlockId::Subset(set, index) => {
                    (set, Some(self.schema.subsets[index].qualifier.clone()))
                }
                _ => continue,
            };
            self.problems.push(
                PairFieldShadowsElementField(
                    field.name,
                    Box::new((self.schema.sets[set].name.clone(), qualifier)),
                )
                .at(field.at),
            );
        }
    }
}

fn irregular_plural(plural: &str, member: &str) -> bool {
    plural.strip_suffix("es") == Some(member)
        || member
            .strip_suffix('y')
            .is_some_and(|stem| plural.strip_suffix("ies") == Some(stem))
}

pub(super) struct PairField {
    pub element: BlockId,
    pub name: String,
    pub at: Position,
}
