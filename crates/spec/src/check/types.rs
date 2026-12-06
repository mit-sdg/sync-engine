//! Resolves field type words and collection elements.

use crate::errors::{self, Position};
use crate::schema::Type;
use crate::written::{Field, Name};

use super::fields::Checker;

impl Checker<'_> {
    pub(super) fn resolve<'a>(
        &mut self,
        words: impl IntoIterator<Item = &'a str>,
        at: Position,
    ) -> Option<Type> {
        let mut words = words.into_iter();
        match (words.next(), words.next(), words.next()) {
            (Some(name), None, None) => {
                if let Some(set) = self.schema.sets.iter().find(|set| set.member == name) {
                    Some(Type::Member {
                        set: set.name.clone(),
                    })
                } else if self.schema.classifications.iter().any(|ty| ty.name == name) {
                    Some(Type::Classification(name.into()))
                } else if self
                    .schema
                    .singletons
                    .iter()
                    .any(|singleton| singleton.name == name)
                {
                    self.diagnostics
                        .push(errors::singleton_field_type(at, name));
                    None
                } else if self.rejected.iter().any(|word| word == name) {
                    None
                } else {
                    Some(Type::Value(name.into()))
                }
            }
            (Some(qualifier), Some(member), None) => {
                if let Some(set) = self.schema.sets.iter().find(|set| set.member == member)
                    && self
                        .schema
                        .subsets
                        .iter()
                        .any(|subset| subset.set == set.name && subset.qualifier == qualifier)
                {
                    return Some(Type::SubsetMember {
                        set: set.name.clone(),
                        qualifier: qualifier.into(),
                    });
                }
                if !self
                    .rejected
                    .iter()
                    .any(|word| word == qualifier || word == member)
                {
                    self.diagnostics
                        .push(errors::unknown_subset_member(at, qualifier, member));
                }
                None
            }
            _ => {
                self.diagnostics.push(errors::field_type_word_count(at));
                None
            }
        }
    }

    pub(super) fn element(
        &mut self,
        field: &Field,
        words: &[Name],
        singular: Option<&Name>,
    ) -> Option<Type> {
        let written = words.iter().map(|word| word.text.as_str());
        if field.name.is_some() {
            if let Some(singular) = singular {
                self.diagnostics
                    .push(errors::named_collection_singular(singular.at));
            }
            return self.resolve(written, field.at);
        }

        let (last, prefix) = words.split_last()?;
        let member = if let Some(set) = self.schema.sets.iter().find(|set| set.name == last.text) {
            if let Some(singular) = singular
                && singular.text != set.member
            {
                self.diagnostics.push(errors::collection_singular_mismatch(
                    singular.at,
                    &set.name,
                    &set.member,
                ));
                return None;
            }
            set.member.as_str()
        } else if self.rejected.contains(&last.text) {
            return None;
        } else if let Some(member) = singular
            .map(|name| name.text.as_str())
            .or_else(|| last.text.strip_suffix('s'))
        {
            member
        } else {
            let plural = written.collect::<Vec<_>>().join(" ");
            self.diagnostics
                .push(errors::missing_collection_singular(field.at, &plural));
            return None;
        };

        let element = prefix.iter().map(|word| word.text.as_str()).chain([member]);
        self.resolve(element, field.at)
    }
}
