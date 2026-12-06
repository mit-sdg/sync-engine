//! Resolves value, member, subset member, and classification type names.

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Schema, Type};
use crate::written::{Field, Name};

use super::classifications::Classifications;
use super::names::Names;

pub(super) struct Types<'a, 'source> {
    pub schema: &'a Schema,
    pub names: &'a Names<'source>,
    pub classifications: &'a Classifications<'source>,
}

impl Types<'_, '_> {
    pub fn resolve<'a>(
        &self,
        words: impl IntoIterator<Item = &'a str>,
        at: Position,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Type> {
        let mut words = words.into_iter();
        match (words.next(), words.next(), words.next()) {
            (Some(name), None, None) => self.one_word(name, at, diagnostics),
            (Some(qualifier), Some(member), None) => {
                self.two_words(qualifier, member, at, diagnostics)
            }
            _ => {
                diagnostics.push(errors::field_type_word_count(at));
                None
            }
        }
    }

    fn one_word(
        &self,
        name: &str,
        at: Position,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Type> {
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
            diagnostics.push(errors::singleton_field_type(at, name));
            None
        } else if self.rejected_member(name) {
            None
        } else {
            Some(Type::Value(name.into()))
        }
    }

    fn two_words(
        &self,
        qualifier: &str,
        member: &str,
        at: Position,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Type> {
        if let Some(set) = self.schema.sets.iter().position(|set| set.member == member) {
            let set_name = &self.schema.sets[set].name;
            if self
                .schema
                .subsets
                .iter()
                .any(|subset| subset.set == *set_name && subset.qualifier == qualifier)
            {
                return Some(Type::SubsetMember {
                    set: set_name.clone(),
                    qualifier: qualifier.into(),
                });
            }
            if self
                .classifications
                .rejected_stages
                .contains(&(set, qualifier))
            {
                return None;
            }
        } else if self.rejected_member(member) {
            return None;
        }
        diagnostics.push(errors::unknown_subset_member(at, qualifier, member));
        None
    }

    fn rejected_member(&self, name: &str) -> bool {
        self.names
            .rejected_sets
            .iter()
            .any(|&(_, member)| member == Some(name))
    }
}

pub(super) fn element(
    field: &Field,
    words: &[Name],
    singular: Option<&Name>,
    types: &Types<'_, '_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Type> {
    let written = words.iter().map(|word| word.text.as_str());
    if field.name.is_some() {
        if let Some(singular) = singular {
            diagnostics.push(errors::named_collection_singular(singular.at));
        }
        types.resolve(written, field.at, diagnostics)
    } else if let Some(singular) = singular {
        types.resolve([singular.text.as_str()], field.at, diagnostics)
    } else {
        let (last, prefix) = words.split_last()?;
        let Some(singular) = last.text.strip_suffix('s') else {
            let plural = written.collect::<Vec<_>>().join(" ");
            diagnostics.push(errors::missing_collection_singular(field.at, &plural));
            return None;
        };
        let element = prefix
            .iter()
            .map(|word| word.text.as_str())
            .chain([singular]);
        types.resolve(element, field.at, diagnostics)
    }
}
