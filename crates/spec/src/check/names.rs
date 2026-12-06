//! Binds parameters, sets, singletons, and declared subsets.

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Declared, Owner, Schema, Set, Singleton, SingletonCount, Subset, SubsetKind};
use crate::written::{Collection, Concept, Count, Declaration, Field, Member, Name, TopLevel};

use super::resolve::{BlockId, Lookup, Resolver, SetName};
use super::warnings;

#[derive(Clone, Copy)]
pub(super) enum Scope {
    Set(usize),
    Singleton(usize),
    Subset(usize),
}

impl Scope {
    pub fn order(self) -> u8 {
        match self {
            Self::Set(_) => 0,
            Self::Singleton(_) => 1,
            Self::Subset(_) => 2,
        }
    }
}

pub(super) struct Block<'a> {
    pub declaration: &'a Declaration,
    pub members: &'a [Member],
    pub domain: Option<BlockId>,
    pub scope: Option<Scope>,
    pub origin: Position,
}

impl Block<'_> {
    pub fn id(&self) -> BlockId {
        if self.scope.is_some()
            && let Some(domain) = &self.domain
        {
            return domain.clone();
        }
        BlockId::Local(self.declaration.at.line)
    }
}

#[derive(Default)]
pub(super) struct Names<'a> {
    pub blocks: Vec<Block<'a>>,
    pub unread: Vec<Block<'a>>,
}

enum Form<'a> {
    Set(&'a Name, Collection),
    Singleton(&'a Name, SingletonCount),
    Subset(&'a Name, &'a Name, SubsetKind),
    Invalid,
}

impl<'a> Form<'a> {
    fn of(declaration: &'a Declaration) -> Self {
        let kind = match declaration.count {
            Count::Set => SubsetKind::Plain {
                collection: Collection::Set,
            },
            Count::Seq => SubsetKind::Plain {
                collection: Collection::Seq,
            },
            Count::One => SubsetKind::Singleton {
                count: SingletonCount::Exactly,
            },
            Count::Optional => SubsetKind::Singleton {
                count: SingletonCount::AtMost,
            },
        };
        match declaration.words.as_slice() {
            [name] => match kind {
                SubsetKind::Plain { collection } => Self::Set(name, collection),
                SubsetKind::Singleton { count } => Self::Singleton(name, count),
                SubsetKind::Stage { .. } => Self::Invalid,
            },
            [qualifier, base] => Self::Subset(qualifier, base, kind),
            _ => Self::Invalid,
        }
    }
}

pub(super) fn collect<'a>(
    concept: &'a Concept,
    resolver: &mut Resolver,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Names<'a> {
    let mut binder = Binder {
        resolver,
        schema,
        diagnostics,
    };
    for parameter in &concept.parameters {
        if binder
            .resolver
            .parameters
            .get(&parameter.text)
            .found()
            .is_some()
        {
            binder
                .diagnostics
                .push(errors::duplicate_parameter(parameter.at, &parameter.text));
        } else {
            binder.resolver.parameters.bind(parameter.text.clone(), ());
            binder.schema.parameters.push(parameter.text.clone());
        }
    }
    let mut names = Names::default();
    // A subset can reference a set or parameter declared anywhere in the concept.
    for sets in [true, false] {
        for line in &concept.state {
            match line {
                TopLevel::Declaration(declaration) => {
                    let form = Form::of(declaration);
                    if sets == matches!(form, Form::Set(..)) {
                        names.blocks.push(binder.declaration(
                            declaration,
                            &declaration.members,
                            form,
                            None,
                        ));
                    }
                }
                TopLevel::Unrecognized(line) => {
                    for reading in &line.readings {
                        if let TopLevel::Declaration(declaration) = reading {
                            let form = Form::of(declaration);
                            if sets == matches!(form, Form::Set(..)) {
                                // The alternatives share the one written block.
                                names.unread.push(binder.declaration(
                                    declaration,
                                    &line.members,
                                    form,
                                    Some(line.text.at),
                                ));
                            }
                        }
                    }
                }
                TopLevel::Containment(_) | TopLevel::Rule(_) => {}
            }
        }
        if sets {
            binder.implicit_sets();
        }
    }
    names
}

struct Binder<'a> {
    resolver: &'a mut Resolver,
    schema: &'a mut Schema,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Binder<'_> {
    fn declaration<'a>(
        &mut self,
        declaration: &'a Declaration,
        members: &'a [Member],
        form: Form<'a>,
        unread: Option<Position>,
    ) -> Block<'a> {
        let (scope, domain, origin) = match form {
            Form::Set(name, collection) => {
                let member = declaration
                    .singular
                    .as_ref()
                    .map(|name| name.text.as_str())
                    .or_else(|| name.text.strip_suffix('s'));
                let scope = if unread.is_none() {
                    self.bind_set(name, member, collection, declaration.singular.is_some())
                } else {
                    None
                };
                let origin = unread.unwrap_or(name.at);
                if scope.is_none() {
                    self.resolver.sets.fail(name.text.clone(), origin);
                    if let Some(member) = member {
                        self.resolver.members.fail(member.into(), origin);
                    }
                }
                (
                    scope,
                    Some(BlockId::Set(SetName::Written(name.text.clone()))),
                    origin,
                )
            }
            Form::Singleton(name, count) => {
                let scope = if unread.is_none() {
                    self.bind_singleton(declaration, name, count)
                } else {
                    None
                };
                let origin = unread.unwrap_or(name.at);
                if scope.is_none() {
                    self.resolver.singletons.fail(name.text.clone(), origin);
                }
                let domain = self
                    .resolver
                    .singletons
                    .get(&name.text)
                    .copied()
                    .found()
                    .map(BlockId::Singleton);
                (scope, domain, origin)
            }
            Form::Subset(qualifier, base, kind) => {
                let collection = matches!(kind, SubsetKind::Plain { .. });
                let (binding, set) = if collection {
                    (
                        self.resolver.sets.get(&base.text).copied(),
                        SetName::Written(base.text.clone()),
                    )
                } else {
                    self.resolver.member_set(&base.text, self.schema)
                };
                let scope = if unread.is_none() {
                    if let Some(singular) = &declaration.singular {
                        self.diagnostics.push(errors::subset_singular(singular.at));
                    }
                    binding
                        .require(self.diagnostics, || {
                            errors::unknown_subset_set(base.at, &base.text, collection)
                        })
                        .and_then(|index| self.bind_subset(qualifier, base, index, &set, kind))
                } else {
                    None
                };
                let origin = unread.unwrap_or(match binding {
                    Lookup::Found(_) => qualifier.at,
                    Lookup::Failed(origin) => origin,
                    Lookup::Missing => base.at,
                });
                if scope.is_none() {
                    self.resolver
                        .fail_qualifier(set.clone(), qualifier.text.clone(), origin);
                }
                (
                    scope,
                    Some(BlockId::Subset(set, qualifier.text.clone())),
                    origin,
                )
            }
            Form::Invalid => {
                if unread.is_none() {
                    self.diagnostics
                        .push(errors::subset_word_count(declaration.at));
                }
                (None, None, unread.unwrap_or(declaration.at))
            }
        };
        Block {
            declaration,
            members,
            domain,
            scope,
            origin,
        }
    }

    fn bind_set(
        &mut self,
        name: &Name,
        member: Option<&str>,
        collection: Collection,
        explicit: bool,
    ) -> Option<Scope> {
        if self.resolver.sets.get(&name.text).found().is_some() {
            self.diagnostics
                .push(errors::duplicate_declaration(name.at, &name.text));
            return None;
        }
        let Some(member) = member else {
            self.diagnostics.push(errors::missing_set_singular(
                name.at, &name.text, collection,
            ));
            return None;
        };
        let is_parameter = |word: &str| self.resolver.parameters.get(word).found().is_some();
        if let Some(singular) = name.text.strip_suffix('s')
            && singular != member
            && is_parameter(singular)
        {
            self.diagnostics
                .push(errors::parameter_set_name(name.at, &name.text));
            return None;
        }
        if self.resolver.members.get(member).found().is_some() {
            self.diagnostics
                .push(errors::duplicate_member_type(name.at, member));
            return None;
        }
        let owner = if is_parameter(member) {
            Owner::Parameter
        } else {
            if !explicit {
                warnings::parameter_plural(name.at, &name.text, self.schema, self.diagnostics);
            }
            Owner::Concept
        };
        Some(Scope::Set(self.add_set(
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
            if self.resolver.members.get(&parameter).found().is_none() {
                self.add_set(
                    &format!("{parameter}s"),
                    &parameter,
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
        member: &str,
        collection: Collection,
        owner: Owner,
        declared: Declared,
    ) -> usize {
        let index = self.schema.sets.len();
        self.resolver.sets.bind(name.into(), index);
        self.resolver.members.bind(member.into(), index);
        self.schema.sets.push(Set {
            name: name.into(),
            member: member.into(),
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
    ) -> Option<Scope> {
        if let Some(singular) = &declaration.singular {
            self.diagnostics
                .push(errors::singleton_singular(singular.at, &name.text));
        }
        if self.resolver.singletons.get(&name.text).found().is_some() {
            self.diagnostics
                .push(errors::duplicate_declaration(name.at, &name.text));
            return None;
        }
        if self
            .resolver
            .sets
            .get(&name.text)
            .or(|| self.resolver.members.get(&name.text))
            .found()
            .is_some()
        {
            self.diagnostics
                .push(errors::singleton_name_collision(name.at, &name.text));
            return None;
        }
        let index = self.schema.singletons.len();
        self.resolver.singletons.bind(name.text.clone(), index);
        self.schema.singletons.push(Singleton {
            name: name.text.clone(),
            count,
            fields: Vec::new(),
        });
        Some(Scope::Singleton(index))
    }

    fn bind_subset(
        &mut self,
        qualifier: &Name,
        base: &Name,
        set: usize,
        domain: &SetName,
        kind: SubsetKind,
    ) -> Option<Scope> {
        let parent = &self.schema.sets[set];
        if self
            .resolver
            .qualifier(domain, &qualifier.text)
            .found()
            .is_some()
        {
            self.diagnostics.push(errors::duplicate_subset(
                qualifier.at,
                &qualifier.text,
                &parent.name,
            ));
            return None;
        }
        warnings::subset(
            qualifier,
            base,
            parent,
            self.resolver,
            self.schema,
            self.diagnostics,
        );
        let index = self.schema.subsets.len();
        self.resolver
            .bind_qualifier(domain.clone(), qualifier.text.clone(), index);
        self.schema.subsets.push(Subset {
            qualifier: qualifier.text.clone(),
            set: parent.name.clone(),
            kind,
            fields: Vec::new(),
            uniques: Vec::new(),
        });
        Some(Scope::Subset(index))
    }
}

pub(super) fn written_fields(members: &[Member]) -> impl Iterator<Item = &Field> {
    members.iter().filter_map(|member| match member {
        Member::Field(field) => Some(field),
        _ => None,
    })
}
