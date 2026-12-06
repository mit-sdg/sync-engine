//! Resolves field type words and collection elements.

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Schema, Type};
use crate::written::{Field, Name};

use super::resolve::{Lookup, Resolver};

pub(super) struct Types<'a> {
    pub resolver: &'a Resolver,
    pub schema: &'a Schema,
    pub diagnostics: &'a mut Vec<Diagnostic>,
}

impl Types<'_> {
    pub(super) fn resolve_type<'a>(
        &mut self,
        words: impl IntoIterator<Item = &'a str>,
        at: Position,
    ) -> Option<Type> {
        let mut words = words.into_iter();
        match (words.next(), words.next(), words.next()) {
            (Some(name), None, None) => {
                let binding = self
                    .resolver
                    .members
                    .get(name)
                    .map(|index| {
                        Some(Type::Member {
                            set: self.schema.sets[*index].name.clone(),
                        })
                    })
                    .or(|| {
                        self.resolver
                            .classifications
                            .get(name)
                            .map(|_| Some(Type::Classification(name.into())))
                    })
                    .or(|| self.resolver.singletons.get(name).map(|_| None));
                match binding {
                    Lookup::Found(Some(ty)) => Some(ty),
                    Lookup::Found(None) => {
                        self.diagnostics
                            .push(errors::singleton_field_type(at, name));
                        None
                    }
                    Lookup::Failed(_) => None,
                    Lookup::Missing => Some(Type::Value(name.into())),
                }
            }
            (Some(qualifier), Some(member), None) => {
                let index = self
                    .resolver
                    .subset_member(qualifier, member, self.schema)
                    .require(self.diagnostics, || {
                        errors::unknown_subset_member(at, qualifier, member)
                    })?;
                Some(Type::SubsetMember {
                    set: self.schema.subsets[index].set.clone(),
                    qualifier: qualifier.into(),
                })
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
            return self.resolve_type(written, field.at);
        }

        let (last, prefix) = words.split_last()?;
        let qualifier = match prefix {
            [qualifier] => Some(qualifier.text.as_str()),
            _ => None,
        };
        let member = match self.resolver.collection_set(&last.text, qualifier) {
            Lookup::Found(index) => {
                let set = &self.schema.sets[index];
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
            }
            Lookup::Failed(_) => return None,
            Lookup::Missing => {
                if let Some(member) = singular
                    .map(|name| name.text.as_str())
                    .or_else(|| last.text.strip_suffix('s'))
                {
                    member
                } else {
                    let plural = written.collect::<Vec<_>>().join(" ");
                    self.diagnostics
                        .push(errors::missing_collection_singular(field.at, &plural));
                    return None;
                }
            }
        };
        let element = prefix.iter().map(|word| word.text.as_str()).chain([member]);
        self.resolve_type(element, field.at)
    }
}
