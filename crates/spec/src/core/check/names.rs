//! Binds parameters, sets, singletons, and declared subsets.

use crate::problem::{Problem, ProblemKind::*};
use crate::schema::{Declared, Owner, Set, Singleton, SingletonCount, Subset, SubsetKind};
use crate::written::{Collection, Concept, Count, Declaration, Field, Member, Name, TopLevel};

use super::Check;
use super::resolve::{BlockId, Resolver};

#[derive(Clone, Copy)]
pub(super) enum Scope {
    Set(usize),
    Singleton(usize),
    Subset(usize),
}

pub(super) struct Block<'a> {
    pub declaration: Option<&'a Declaration>,
    pub members: &'a [Member],
    pub id: BlockId,
    pub scope: Option<Scope>,
}

enum Form<'a> {
    Set(&'a Name, Collection, Option<&'a str>),
    Singleton(&'a Name, SingletonCount),
    Subset(&'a Name, &'a Name, SubsetKind, Option<usize>),
    Invalid,
}

impl<'a> Form<'a> {
    fn of(declaration: &'a Declaration, resolver: &Resolver) -> Self {
        let collection = match declaration.count {
            Count::Set => Some(Collection::Set),
            Count::Seq => Some(Collection::Seq),
            _ => None,
        };
        let count = if declaration.count == Count::Optional {
            SingletonCount::AtMost
        } else {
            SingletonCount::Exactly
        };
        match declaration.words.as_slice() {
            [name] => match collection {
                Some(collection) => Self::Set(
                    name,
                    collection,
                    declaration
                        .singular
                        .as_ref()
                        .map(|name| name.text.as_str())
                        .or_else(|| name.text.strip_suffix('s')),
                ),
                None => Self::Singleton(name, count),
            },
            [qualifier, base] => {
                let (index, kind) = if let Some(collection) = collection {
                    (
                        resolver.sets.get(&base.text).copied(),
                        SubsetKind::Plain { collection },
                    )
                } else {
                    (
                        resolver.members.get(&base.text).copied(),
                        SubsetKind::Singleton { count },
                    )
                };
                Self::Subset(qualifier, base, kind, index)
            }
            _ => Self::Invalid,
        }
    }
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
        let declarations = concept.state.iter().filter_map(|line| match line {
            TopLevel::Declaration(declaration) => Some(declaration),
            _ => None,
        });
        for declaration in declarations.clone() {
            let form = Form::of(declaration, &self.resolver);
            if matches!(form, Form::Set(..)) {
                blocks.push(self.declaration(declaration, form));
            }
        }
        self.implicit_sets();
        // Subsets can reference sets anywhere in the concept. Keep blocks in
        // schema order without making checking order depend on that order.
        for singletons in [true, false] {
            for declaration in declarations.clone() {
                let form = Form::of(declaration, &self.resolver);
                if !matches!(form, Form::Set(..))
                    && singletons == matches!(form, Form::Singleton(..))
                {
                    blocks.push(self.declaration(declaration, form));
                }
            }
        }
        for line in &concept.state {
            if let TopLevel::Unrecognized(line) = line {
                blocks.push(Block {
                    declaration: None,
                    members: &line.members,
                    id: BlockId::Local(line.text.at.line),
                    scope: None,
                });
            }
        }
        blocks
    }

    fn declaration<'a>(&mut self, declaration: &'a Declaration, form: Form<'_>) -> Block<'a> {
        let (id, scope) = match self.bind(declaration, &form) {
            Ok(scope) => {
                let id = match scope {
                    Scope::Set(index) => BlockId::Set(self.schema.sets[index].name.clone()),
                    Scope::Singleton(index) => BlockId::Singleton(index),
                    Scope::Subset(index) => {
                        let subset = &self.schema.subsets[index];
                        BlockId::Subset(subset.set.clone(), subset.qualifier.clone())
                    }
                };
                (id, Some(scope))
            }
            Err(problem) => {
                self.problems.push(problem);
                (BlockId::Local(declaration.at.line), None)
            }
        };
        Block {
            declaration: Some(declaration),
            members: &declaration.members,
            id,
            scope,
        }
    }

    fn bind(&mut self, declaration: &Declaration, form: &Form<'_>) -> Result<Scope, Problem> {
        match form {
            Form::Set(name, collection, member) => {
                self.bind_set(declaration, name, *member, *collection)
            }
            Form::Singleton(name, count) => self.bind_singleton(declaration, name, count.clone()),
            Form::Subset(qualifier, base, kind, binding) => {
                if let Some(singular) = &declaration.singular {
                    self.problems.push(SubsetSingular.at(singular.at));
                }
                let index = binding.ok_or_else(|| {
                    UnknownSubsetSet(base.text.clone(), matches!(kind, SubsetKind::Plain { .. }))
                        .at(base.at)
                })?;
                self.bind_subset(qualifier, base, index, kind.clone())
            }
            Form::Invalid => Err(SubsetWordCount.at(declaration.at)),
        }
    }

    fn bind_set(
        &mut self,
        declaration: &Declaration,
        name: &Name,
        member: Option<&str>,
        collection: Collection,
    ) -> Result<Scope, Problem> {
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
        Ok(Scope::Set(self.add_set(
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
        count: SingletonCount,
    ) -> Result<Scope, Problem> {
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
            count,
            fields: Vec::new(),
        });
        Ok(Scope::Singleton(index))
    }

    fn bind_subset(
        &mut self,
        qualifier: &Name,
        base: &Name,
        set: usize,
        kind: SubsetKind,
    ) -> Result<Scope, Problem> {
        let set_name = self.schema.sets[set].name.clone();
        if self
            .resolver
            .qualifier(&set_name, &qualifier.text)
            .is_some()
        {
            return Err(DuplicateSubset(qualifier.text.clone(), set_name.clone()).at(qualifier.at));
        }
        self.warn_subset(qualifier, base, set);
        let index = self.schema.subsets.len();
        self.resolver
            .bind_qualifier(set_name.clone(), qualifier.text.clone(), index);
        self.schema.subsets.push(Subset {
            qualifier: qualifier.text.clone(),
            set: set_name,
            kind,
            fields: Vec::new(),
            uniques: Vec::new(),
        });
        Ok(Scope::Subset(index))
    }
}

pub(super) fn written_fields(members: &[Member]) -> impl Iterator<Item = &Field> {
    members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(field),
        _ => None,
    })
}
