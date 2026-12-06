//! Resolves field type words and collection elements.

use crate::{
    Position,
    problem::{Key, MemberSpelling, Problem, ProblemKind::*, SetName},
    recover,
    schema::Type,
    written::{Field, Name},
};

use super::Check;

impl Check<'_> {
    fn resolve<'a>(
        &self,
        words: impl IntoIterator<Item = &'a str>,
        at: Position,
        member_spelling: MemberSpelling,
    ) -> Result<Type, Problem> {
        let mut words = words.into_iter();
        match (words.next(), words.next(), words.next()) {
            (Some(name), None, None) => {
                if let Some(&index) = self.resolver.members.get(name) {
                    Ok(Type::Member {
                        set: self.schema.sets[index].name.clone(),
                    })
                } else if self.resolver.classifications.contains(name) {
                    Ok(Type::Classification(name.into()))
                } else if self.resolver.singletons.contains_key(name) {
                    Err(SingletonFieldType(name.into()).at(at))
                } else {
                    self.new_value(
                        name,
                        Key::Any(vec![
                            Key::Member(name.into()),
                            Key::Classification(name.into()),
                            Key::Singleton(name.into()),
                        ]),
                        at,
                    )?;
                    Ok(Type::Value(name.into()))
                }
            }
            (Some(qualifier), Some(member), None) => {
                let (binding, set) = self.resolver.member_set(member, &self.schema);
                if let Some(index) = self.resolver.qualifier(&set, qualifier) {
                    return Ok(Type::SubsetMember {
                        set: self.schema.subsets[index].set.clone(),
                        qualifier: qualifier.into(),
                    });
                }
                let qualifier_key = Key::Qualifier(set, qualifier.into());
                let need = if binding.is_some() {
                    qualifier_key
                } else {
                    Key::Any(vec![
                        qualifier_key,
                        Key::RequiredMember(member.into(), member_spelling),
                    ])
                };
                Err(UnknownSubsetMember(qualifier.into(), member.into())
                    .at(at)
                    .needing(need))
            }
            _ => Err(FieldTypeWordCount.at(at)),
        }
    }

    // A written declaration reserves its name even when it could not be bound.
    // Only a genuinely new name can introduce a value type by use.
    fn new_value(&self, name: &str, key: Key, at: Position) -> Result<(), Problem> {
        if recover::names::reserves(self.problems, &key) {
            return Err(UnavailableType(name.into()).at(at).needing(key));
        }
        Ok(())
    }

    pub fn value(&self, field: &Field, words: &[Name]) -> Result<Type, Problem> {
        self.resolve(
            words.iter().map(|name| name.text.as_str()),
            field.at,
            MemberSpelling::Written,
        )
    }

    pub fn element(
        &self,
        field: &Field,
        words: &[Name],
        singular: Option<&Name>,
    ) -> Result<Type, Problem> {
        if field.name.is_some() {
            return self.value(field, words);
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
            let member = set.member.as_deref().ok_or_else(|| {
                UnavailableType(set.name.clone())
                    .at(field.at)
                    .needing(Key::MemberOfSet(set.name.clone()))
            })?;
            if let Some(singular) = singular
                && singular.text != member
            {
                return Err(
                    CollectionSingularMismatch(set.name.clone(), member.into()).at(singular.at)
                );
            }
            member
        } else {
            let set = Key::Set(last.text.clone());
            self.new_value(
                &last.text,
                match prefix {
                    [qualifier] => Key::Any(vec![
                        set,
                        Key::Qualifier(SetName::Written(last.text.clone()), qualifier.text.clone()),
                    ]),
                    _ => set,
                },
                field.at,
            )?;
            singular
                .map(|name| name.text.as_str())
                .or_else(|| last.text.strip_suffix('s'))
                .ok_or_else(missing_singular)?
        };
        self.resolve(
            prefix.iter().map(|word| word.text.as_str()).chain([member]),
            field.at,
            if singular.is_some() {
                MemberSpelling::Written
            } else {
                MemberSpelling::Inferred
            },
        )
    }
}
