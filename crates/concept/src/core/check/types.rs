//! Resolves type words and collection elements.

use crate::{
    Position,
    problem::{MissingSubset, Problem, ProblemKind::*, ValueTypeNameUse, ValueTypeSite},
    schema::{SubsetKind, Type},
    written::{Field, Name},
};

use super::Check;

impl Check<'_> {
    pub(super) fn resolve_type_name(&self, name: &str) -> Option<Type> {
        if let Some(&index) = self.resolver.members.get(name) {
            Some(Type::Member {
                set: self.schema.sets[index].name.clone(),
            })
        } else if self.resolver.singletons.contains_key(name) {
            None
        } else if self.resolver.classifications.contains_key(name) {
            Some(Type::Classification(name.into()))
        } else {
            Some(Type::Value(name.into()))
        }
    }

    pub(super) fn check_value_type(
        &mut self,
        ty: Type,
        at: Position,
        site: ValueTypeSite,
    ) -> Option<Type> {
        let Type::Value(name) = &ty else {
            return Some(ty);
        };
        let mut owners = self
            .schema
            .sets
            .iter()
            .enumerate()
            .filter_map(|(index, set)| {
                let usage = if set.name == *name {
                    ValueTypeNameUse::Set
                } else {
                    let subset = self.resolver.qualifier(index, name)?;
                    match self.schema.subsets[subset].kind {
                        SubsetKind::Stage { .. } => ValueTypeNameUse::ClassificationValue,
                        _ => ValueTypeNameUse::SubsetQualifier,
                    }
                };
                Some((set, usage))
            });
        let (usage, replacement) = match owners.next() {
            Some((set, usage)) => (
                usage,
                set.member
                    .as_ref()
                    .filter(|_| owners.next().is_none())
                    .map(|member| Box::new((set.name.clone(), member.clone()))),
            ),
            None if self.resolver.classification_values.contains(name) => {
                (ValueTypeNameUse::ClassificationValue, None)
            }
            None => return Some(ty),
        };
        let repaired = replacement
            .as_deref()
            .map(|(set, _)| Type::Member { set: set.clone() });
        self.problems
            .push(ValueTypeNameInUse(name.clone(), usage, replacement, site).at(at));
        repaired
    }

    pub(super) fn register_value_type(&mut self, name: &str, at: Position, warned: bool) {
        if !self
            .schema
            .value_types
            .iter()
            .any(|existing| existing == name)
        {
            if !warned {
                self.warn_value_type(at, name);
            }
            self.schema.value_types.push(name.into());
        }
    }

    fn resolve<'a>(
        &self,
        words: impl IntoIterator<Item = &'a str>,
        at: Position,
    ) -> Result<Type, Problem> {
        let mut words = words.into_iter();
        match (words.next(), words.next(), words.next()) {
            (Some(name), None, None) => self
                .resolve_type_name(name)
                .ok_or_else(|| SingletonFieldType(name.into()).at(at)),
            (Some(qualifier), Some(member), None) => {
                let unknown =
                    |missing| UnknownSubsetMember(qualifier.into(), member.into(), missing).at(at);
                let &set = self
                    .resolver
                    .members
                    .get(member)
                    .ok_or_else(|| unknown(MissingSubset::Member))?;
                let index = self
                    .resolver
                    .qualifier(set, qualifier)
                    .ok_or_else(|| unknown(MissingSubset::Qualifier))?;
                Ok(Type::SubsetMember {
                    set: self.schema.subsets[index].set.clone(),
                    qualifier: qualifier.into(),
                })
            }
            _ => Err(FieldTypeWordCount.at(at)),
        }
    }

    pub fn value(&self, field: &Field, words: &[Name]) -> Result<Type, Problem> {
        self.resolve(words.iter().map(|name| name.text.as_str()), field.at)
    }

    pub fn element(
        &self,
        field: &Field,
        words: &[Name],
        singular: Option<&Name>,
    ) -> Result<Option<Type>, Problem> {
        if field.name.is_some() {
            return self.value(field, words).map(Some);
        }
        let missing_singular = || {
            MissingCollectionSingular(
                words
                    .iter()
                    .map(|name| name.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            )
            .at(field.at)
        };
        let (last, prefix) = words.split_last().ok_or_else(missing_singular)?;
        let member = if let Some(&index) = self.resolver.sets.get(&last.text) {
            let set = &self.schema.sets[index];
            let Some(member) = set.member.as_deref() else {
                // The set declaration already reports the missing singular.
                return Ok(None);
            };
            if let Some(singular) = singular
                && singular.text != member
            {
                return Err(
                    CollectionSingularMismatch(set.name.clone(), member.into()).at(singular.at)
                );
            }
            member
        } else {
            singular
                .map(|name| name.text.as_str())
                .or_else(|| last.text.strip_suffix('s'))
                .ok_or_else(missing_singular)?
        };
        self.resolve(
            prefix.iter().map(|word| word.text.as_str()).chain([member]),
            field.at,
        )
        .map(Some)
    }
}
