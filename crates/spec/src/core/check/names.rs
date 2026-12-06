//! Binds parameters, sets, singletons, and declared subsets.

use crate::problem::{Problem, ProblemKind::*};
use crate::schema::{Declared, Owner, Set, Singleton, SingletonCount, Subset, SubsetKind};
use crate::written::{Collection, Concept, Count, Declaration, Field, Member, Name, TopLevel};

use super::Check;
use super::resolve::BlockId;

pub(super) struct Block<'a> {
    pub declaration: Option<&'a Declaration>,
    pub members: &'a [Member],
    pub id: BlockId,
}

impl Check<'_> {
    pub(super) fn bind_names<'a>(&mut self, concept: &'a Concept) -> Vec<Block<'a>> {
        for parameter in &concept.parameters {
            if self.resolver.parameters.insert(parameter.text.clone()) {
                self.schema.parameters.push(parameter.text.clone());
            } else {
                self.problems
                    .push(DuplicateParameter(parameter.text.clone()).at(parameter.at));
            }
        }
        let mut blocks = Vec::new();
        let mut singletons = Vec::new();
        let mut subsets = Vec::new();
        for line in &concept.state {
            let TopLevel::Declaration(declaration) = line else {
                continue;
            };
            match (declaration.words.as_slice(), collection(declaration.count)) {
                ([name], Some(collection)) => {
                    let id = self.bind_set(declaration, name, collection);
                    blocks.push(self.block(declaration, id));
                }
                ([name], None) => singletons.push((declaration, name)),
                _ => subsets.push(declaration),
            }
        }
        self.implicit_sets();
        for (declaration, name) in singletons {
            let id = self.bind_singleton(declaration, name);
            blocks.push(self.block(declaration, id));
        }
        // Subsets can reference sets anywhere in the concept.
        for declaration in subsets {
            let id = self.bind_subset(declaration);
            blocks.push(self.block(declaration, id));
        }
        for line in &concept.state {
            if let TopLevel::Unrecognized(line) = line {
                blocks.push(Block {
                    declaration: None,
                    members: &line.members,
                    id: BlockId::Local(line.text.at.line),
                });
            }
        }
        blocks
    }

    fn block<'a>(
        &mut self,
        declaration: &'a Declaration,
        id: Result<BlockId, Problem>,
    ) -> Block<'a> {
        let id = id.unwrap_or_else(|problem| {
            self.problems.push(problem);
            BlockId::Local(declaration.at.line)
        });
        Block {
            declaration: Some(declaration),
            members: &declaration.members,
            id,
        }
    }

    fn bind_set(
        &mut self,
        declaration: &Declaration,
        name: &Name,
        collection: Collection,
    ) -> Result<BlockId, Problem> {
        let member = declaration
            .singular
            .as_ref()
            .map(|name| name.text.as_str())
            .or_else(|| name.text.strip_suffix('s'));
        if self.resolver.sets.contains_key(&name.text) {
            return Err(DuplicateDeclaration(name.text.clone()).at(name.at));
        }
        let is_parameter = |word: &str| self.resolver.parameters.contains(word);
        let mut owner = Owner::Concept;
        if let Some(member) = member {
            if let Some(singular) = name.text.strip_suffix('s')
                && singular != member
                && is_parameter(singular)
            {
                return Err(ParameterSetName(name.text.clone()).at(name.at));
            }
            if self.resolver.members.contains_key(member) {
                return Err(DuplicateMemberType(member.into()).at(name.at));
            }
            if is_parameter(member) {
                owner = Owner::Parameter;
            } else if declaration.singular.is_none() {
                self.warn_parameter_plural(name.at, &name.text);
            }
            if declaration.singular.is_none() && name.text.ends_with("ss") {
                self.problems.push(
                    SingularLookingSetName(name.text.clone(), member.into(), collection)
                        .at(name.at),
                );
            }
        } else {
            self.problems
                .push(MissingSetSingular(name.text.clone(), collection).at(name.at));
        }
        Ok(BlockId::Set(self.add_set(
            &name.text,
            member,
            collection,
            owner,
            Declared::Written,
        )))
    }

    fn implicit_sets(&mut self) {
        // An explicitly named set of the member type supplies that parameter's set.
        for parameter in self.schema.parameters.clone() {
            if !self.resolver.members.contains_key(&parameter) {
                self.add_set(
                    &format!("{parameter}s"),
                    Some(&parameter),
                    Collection::Set,
                    Owner::Parameter,
                    Declared::Implicit,
                );
            }
        }
    }

    fn add_set(
        &mut self,
        name: &str,
        member: Option<&str>,
        collection: Collection,
        owner: Owner,
        declared: Declared,
    ) -> usize {
        let index = self.schema.sets.len();
        self.resolver.sets.insert(name.into(), index);
        if let Some(member) = member {
            self.resolver.members.insert(member.into(), index);
        }
        self.schema.sets.push(Set {
            name: name.into(),
            member: member.map(str::to_owned),
            collection,
            owner,
            declared,
            fields: Vec::new(),
            uniques: Vec::new(),
        });
        index
    }

    fn bind_singleton(
        &mut self,
        declaration: &Declaration,
        name: &Name,
    ) -> Result<BlockId, Problem> {
        if let Some(singular) = &declaration.singular {
            self.problems
                .push(SingletonSingular(name.text.clone()).at(singular.at));
        }
        if self.resolver.singletons.contains_key(&name.text) {
            return Err(DuplicateDeclaration(name.text.clone()).at(name.at));
        }
        if self.resolver.sets.contains_key(&name.text)
            || self.resolver.members.contains_key(&name.text)
        {
            return Err(SingletonNameCollision(name.text.clone()).at(name.at));
        }
        let index = self.schema.singletons.len();
        self.resolver.singletons.insert(name.text.clone(), index);
        self.schema.singletons.push(Singleton {
            name: name.text.clone(),
            count: singleton_count(declaration.count),
            fields: Vec::new(),
        });
        Ok(BlockId::Singleton(index))
    }

    fn bind_subset(&mut self, declaration: &Declaration) -> Result<BlockId, Problem> {
        let [qualifier, base] = declaration.words.as_slice() else {
            return Err(SubsetWordCount.at(declaration.at));
        };
        if let Some(singular) = &declaration.singular {
            self.problems.push(SubsetSingular.at(singular.at));
        }
        let (parent, kind) = if let Some(collection) = collection(declaration.count) {
            (&self.resolver.sets, SubsetKind::Plain { collection })
        } else {
            (
                &self.resolver.members,
                SubsetKind::Singleton {
                    count: singleton_count(declaration.count),
                },
            )
        };
        let set = parent.get(&base.text).copied().ok_or_else(|| {
            UnknownSubsetSet(base.text.clone(), matches!(kind, SubsetKind::Plain { .. }))
                .at(base.at)
        })?;
        let set_name = self.schema.sets[set].name.clone();
        if self.resolver.qualifier(set, &qualifier.text).is_some() {
            return Err(DuplicateSubset(qualifier.text.clone(), set_name).at(qualifier.at));
        }
        self.warn_subset(qualifier, base, set);
        let index = self.schema.subsets.len();
        self.resolver
            .bind_qualifier(set, qualifier.text.clone(), index);
        self.schema.subsets.push(Subset {
            qualifier: qualifier.text.clone(),
            set: set_name,
            kind,
            fields: Vec::new(),
            uniques: Vec::new(),
        });
        Ok(BlockId::Subset(set, index))
    }
}

fn collection(count: Count) -> Option<Collection> {
    match count {
        Count::Set => Some(Collection::Set),
        Count::Seq => Some(Collection::Seq),
        Count::One | Count::Optional => None,
    }
}

fn singleton_count(count: Count) -> SingletonCount {
    if count == Count::Optional {
        SingletonCount::AtMost
    } else {
        SingletonCount::Exactly
    }
}

pub(super) fn written_fields(members: &[Member]) -> impl Iterator<Item = &Field> {
    members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(field),
        _ => None,
    })
}
