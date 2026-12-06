//! Binds parameters, sets, singletons, and declared subsets.

use crate::problem::{BlockId, Key, MemberSpelling, Problem, ProblemKind::*, SetName};
use crate::schema::{Declared, Owner, Schema, Set, Singleton, SingletonCount, Subset, SubsetKind};
use crate::written::{Collection, Concept, Count, Declaration, Field, Member, Name, TopLevel};

use super::Check;
use super::resolve::Resolver;

#[derive(Clone, Copy)]
pub(super) enum Scope {
    Set(usize),
    Singleton(usize),
    Subset(usize),
}

pub(crate) struct Block<'a> {
    pub declaration: Option<&'a Declaration>,
    pub members: &'a [Member],
    pub id: BlockId,
    pub domain: Option<BlockId>,
    pub(super) scope: Option<Scope>,
    pub rejection: Option<usize>,
}

impl<'a> Block<'a> {
    pub fn local(id: BlockId, members: &'a [Member]) -> Self {
        Self {
            declaration: None,
            members,
            id,
            domain: None,
            scope: None,
            rejection: None,
        }
    }
}

pub(crate) enum Form<'a> {
    Set(&'a Name, Collection, Option<&'a str>),
    Singleton(&'a Name, SingletonCount),
    Subset(&'a Name, &'a Name, SubsetKind, SetName, Option<usize>),
    Invalid,
}

impl<'a> Form<'a> {
    pub fn of(declaration: &'a Declaration, resolver: &Resolver, schema: &Schema) -> Self {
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
                let (index, set, kind) = if let Some(collection) = collection {
                    (
                        resolver.sets.get(&base.text).copied(),
                        SetName::Written(base.text.clone()),
                        SubsetKind::Plain { collection },
                    )
                } else {
                    let (index, set) = resolver.member_set(&base.text, schema);
                    (index, set, SubsetKind::Singleton { count })
                };
                Self::Subset(qualifier, base, kind, set, index)
            }
            _ => Self::Invalid,
        }
    }

    pub fn domain(&self) -> Option<BlockId> {
        match self {
            Self::Set(name, ..) => Some(BlockId::Set(SetName::Written(name.text.clone()))),
            Self::Subset(qualifier, _, _, set, _) => {
                Some(BlockId::Subset(set.clone(), qualifier.text.clone()))
            }
            _ => None,
        }
    }

    pub fn declare(&self, problem: &mut Problem) {
        match self {
            Self::Set(name, _, member) => {
                problem.declares.push(Key::Set(name.text.clone()));
                problem
                    .declares
                    .extend(member.map(|member| Key::Member(member.into())));
            }
            Self::Singleton(name, _) => problem.declares.push(Key::Singleton(name.text.clone())),
            Self::Subset(qualifier, _, _, set, _) => problem
                .declares
                .push(Key::Qualifier(set.clone(), qualifier.text.clone())),
            Self::Invalid => {}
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
            let form = Form::of(declaration, &self.resolver, &self.schema);
            if matches!(form, Form::Set(..)) {
                blocks.push(self.declaration(declaration, form));
            }
        }
        self.implicit_sets();
        // Subsets can reference sets anywhere in the concept. Keep blocks in
        // schema order without making checking order depend on that order.
        for singletons in [true, false] {
            for declaration in declarations.clone() {
                let form = Form::of(declaration, &self.resolver, &self.schema);
                if !matches!(form, Form::Set(..))
                    && singletons == matches!(form, Form::Singleton(..))
                {
                    blocks.push(self.declaration(declaration, form));
                }
            }
        }
        blocks
    }
    fn declaration<'a>(&mut self, declaration: &'a Declaration, form: Form<'_>) -> Block<'a> {
        let local = BlockId::Local(declaration.at.line);
        let mut domain = form.domain();
        let (id, scope, rejection) = match self.bind(declaration, &form) {
            Ok(scope) => {
                if let Scope::Singleton(index) = scope {
                    domain = Some(BlockId::Singleton(index));
                }
                (domain.clone().unwrap_or(local), Some(scope), None)
            }
            Err(mut problem) => {
                form.declare(&mut problem);
                if let Some(domain) = &domain {
                    self.resolver.inherit_scope(local.clone(), domain.clone());
                }
                (local, None, Some(problem.emit(self.problems)))
            }
        };
        Block {
            declaration: Some(declaration),
            members: &declaration.members,
            id,
            domain,
            scope,
            rejection,
        }
    }

    fn bind(&mut self, declaration: &Declaration, form: &Form<'_>) -> Result<Scope, Problem> {
        match form {
            Form::Set(name, collection, member) => {
                self.bind_set(declaration, name, *member, *collection)
            }
            Form::Singleton(name, count) => self.bind_singleton(declaration, name, count.clone()),
            Form::Subset(qualifier, base, kind, set, binding) => {
                if let Some(singular) = &declaration.singular {
                    self.problems.push(SubsetSingular.at(singular.at));
                }
                let index = binding.ok_or_else(|| {
                    let collection = matches!(kind, SubsetKind::Plain { .. });
                    let key = if collection {
                        Key::Set(base.text.clone())
                    } else {
                        Key::RequiredMember(base.text.clone(), MemberSpelling::Written)
                    };
                    UnknownSubsetSet(base.text.clone(), collection)
                        .at(base.at)
                        .needing(key)
                })?;
                self.bind_subset(qualifier, base, index, set, kind.clone())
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
            let mut problem = MissingSetSingular(name.text.clone(), collection).at(name.at);
            problem.declares = vec![Key::AnyMember, Key::MemberOfSet(name.text.clone())];
            self.problems.push(problem);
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
        domain: &SetName,
        kind: SubsetKind,
    ) -> Result<Scope, Problem> {
        let set_name = self.schema.sets[set].name.clone();
        if self.resolver.qualifier(domain, &qualifier.text).is_some() {
            return Err(DuplicateSubset(qualifier.text.clone(), set_name.clone()).at(qualifier.at));
        }
        self.warn_subset(qualifier, base, set);
        let index = self.schema.subsets.len();
        self.resolver
            .bind_qualifier(domain.clone(), qualifier.text.clone(), index);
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
