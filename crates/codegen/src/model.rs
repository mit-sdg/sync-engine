//! Shared names and storage locations for checked declarations.

use spec::{
    schema::{Declared, Field, Owner, Schema, SingletonCount, SubsetKind, Type, Unique},
    written::Collection,
};

use crate::{
    classifications::{Scope, Stages},
    names::{self, Names, identifier, snake},
};

pub(crate) type BlockId = usize;

#[derive(Clone, Copy)]
pub(crate) enum Location<'a> {
    Set(usize),
    Singleton(usize),
    Subset(usize),
    Pair {
        block: BlockId,
        field: usize,
        element: &'a Type,
    },
}

pub(crate) struct MemberField<'a> {
    pub ssf: &'a Field,
    pub name: String,
    pub value: String,
    pub ty: String,
    pub stage: Option<usize>,
    pub pair: Option<BlockId>,
}

pub(crate) struct Block<'a> {
    pub at: Location<'a>,
    pub row: String,
    pub owner: String,
    pub declaration: String,
    pub fields: Vec<MemberField<'a>>,
    pub uniques: &'a [Unique],
    pub key: String,
    pub unique_keys: Vec<String>,
    pub view: String,
    pub access: String,
    pub method: String,
}

pub(crate) struct Model<'a> {
    pub schema: &'a Schema,
    pub stages: &'a [Stages<'a>],
    pub identities: Vec<String>,
    pub blocks: Vec<Block<'a>>,
    pub names: Names,
    pub tx_names: Names,
    pub option: &'static str,
}

pub(crate) fn member(set: &spec::schema::Set) -> &str {
    set.member.as_deref().unwrap_or(&set.name)
}

pub(crate) fn bare(name: &str) -> &str {
    name.strip_prefix("r#").unwrap_or(name)
}

impl<'a> Model<'a> {
    pub fn new(
        schema: &'a Schema,
        kinds: &[crate::classifications::Kind<'_>],
        stages: &'a [Stages<'a>],
        names: Names,
        identities: Vec<String>,
        rows: Vec<String>,
        singleton_rows: Vec<String>,
    ) -> Self {
        let mut tx_names = Names::default();
        for name in ["now", "random", "relations", "store"] {
            tx_names.claim(name);
        }
        let option = if names.contains("Option") {
            "std::option::Option"
        } else {
            "Option"
        };
        let mut model = Self {
            schema,
            stages,
            identities,
            blocks: vec![],
            names,
            tx_names,
            option,
        };
        for (index, set) in schema.sets.iter().enumerate() {
            let preferred = &rows[index];
            let row = if set.owner == Owner::Parameter {
                model.names.claim(&format!("{}Fields", member(set)))
            } else {
                preferred.clone()
            };
            model.push(
                Location::Set(index),
                row,
                member(set).into(),
                set.name.clone(),
                &set.fields,
                &set.uniques,
                &set.name,
            );
        }
        for (index, singleton) in schema.singletons.iter().enumerate() {
            model.push(
                Location::Singleton(index),
                singleton_rows[index].clone(),
                singleton.name.clone(),
                singleton.name.clone(),
                &singleton.fields,
                &[],
                &singleton.name,
            );
        }
        for (index, subset) in schema.subsets.iter().enumerate() {
            let member = model.member_name(&subset.set);
            let owner = format!("{}{member}", subset.qualifier);
            let row = model.names.claim(&owner);
            let declaration = if matches!(subset.kind, SubsetKind::Singleton { .. }) {
                format!("{} {member}", subset.qualifier)
            } else {
                format!("{} {}", subset.qualifier, subset.set)
            };
            let method_name = if matches!(subset.kind, SubsetKind::Singleton { .. }) {
                owner.clone()
            } else {
                format!("{}{}", subset.qualifier, subset.set)
            };
            model.push(
                Location::Subset(index),
                row,
                owner,
                declaration,
                &subset.fields,
                &subset.uniques,
                &method_name,
            );
        }
        let mut block = 0;
        while block < model.blocks.len() {
            let mut field_names = Names::default();
            for field in 0..model.blocks[block].fields.len() {
                let ssf = model.blocks[block].fields[field].ssf;
                let name = field_names.claim(&snake(&ssf.name));
                let scope = model.scope(block);
                let stage = stages
                    .iter()
                    .position(|stage| Some(stage.scope) == scope && stage.field == ssf.name);
                let value = if let Some(stage) = stage {
                    stages[stage].name.clone()
                } else {
                    match &ssf.ty {
                        Type::Collection {
                            collection,
                            element,
                            fields,
                            uniques,
                        } => {
                            let element_ty = model.atom(element, kinds);
                            match collection {
                                Collection::Seq => format!("engine::Sequence<{element_ty}>"),
                                Collection::Set if fields.is_empty() && uniques.is_empty() => {
                                    format!("engine::Set<{element_ty}>")
                                }
                                Collection::Set => {
                                    let element_name = match &**element {
                                        Type::Member { set } | Type::SubsetMember { set, .. } => {
                                            model.member_name(set)
                                        }
                                        Type::Value(name) | Type::Classification(name) => name,
                                        Type::Collection { .. } => &ssf.name,
                                    };
                                    let parent = &model.blocks[block];
                                    let owner = format!("{}{element_name}", parent.owner);
                                    let row = model.names.claim(&owner);
                                    let path = format!("{}.{}", parent.declaration, ssf.name);
                                    let pair = model.blocks.len();
                                    model.push(
                                        Location::Pair {
                                            block,
                                            field,
                                            element,
                                        },
                                        row.clone(),
                                        owner,
                                        path,
                                        fields,
                                        uniques,
                                        "",
                                    );
                                    model.blocks[block].fields[field].pair = Some(pair);
                                    format!("engine::Pairs<{element_ty}, {row}>")
                                }
                            }
                        }
                        atom => model.atom(atom, kinds),
                    }
                };
                let ty = if ssf.optional {
                    format!("{}<{value}>", model.option)
                } else {
                    value.clone()
                };
                let entry = &mut model.blocks[block].fields[field];
                entry.name = name;
                entry.value = value;
                entry.ty = ty;
                entry.stage = stage;
            }
            block += 1;
        }
        model
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "a declaration carries both SSF and generated names"
    )]
    fn push(
        &mut self,
        at: Location<'a>,
        row: String,
        owner: String,
        declaration: String,
        fields: &'a [Field],
        uniques: &'a [Unique],
        method_name: &str,
    ) {
        let view = self.names.claim(&format!("{}View", bare(&row)));
        let access = if !method_name.is_empty() && !self.names.contains(method_name) {
            self.names.claim(method_name)
        } else {
            self.names.claim(&format!("{}Access", bare(&row)))
        };
        let method = if method_name.is_empty() {
            String::new()
        } else {
            self.tx_names.claim(&snake(method_name))
        };
        let key = self.names.claim(&key_name(&declaration));
        let unique_keys = uniques
            .iter()
            .map(|unique| {
                self.names.claim(&format!(
                    "{key}_UNIQUE_{}",
                    key_name(&unique.fields.join(" and "))
                ))
            })
            .collect();
        self.blocks.push(Block {
            at,
            row,
            owner,
            declaration,
            fields: fields
                .iter()
                .map(|ssf| MemberField {
                    ssf,
                    name: String::new(),
                    value: String::new(),
                    ty: String::new(),
                    stage: None,
                    pair: None,
                })
                .collect(),
            uniques,
            key,
            unique_keys,
            view,
            access,
            method,
        });
    }

    pub fn set(&self, name: &str) -> Option<BlockId> {
        self.schema.sets.iter().position(|set| set.name == name)
    }

    pub fn subset(&self, set: &str, qualifier: &str) -> Option<BlockId> {
        self.schema
            .subsets
            .iter()
            .position(|sub| sub.set == set && sub.qualifier == qualifier)
            .map(|i| self.schema.sets.len() + self.schema.singletons.len() + i)
    }

    pub fn member_name<'s>(&self, set: &'s str) -> &'s str
    where
        'a: 's,
    {
        self.set(set)
            .map_or(set, |index| member(&self.schema.sets[index]))
    }

    pub fn implicit(&self, set: BlockId) -> bool {
        let set = &self.schema.sets[set];
        set.declared == Declared::Implicit
            || (set.owner == Owner::Parameter
                && set.collection == Collection::Set
                && set.fields.is_empty())
    }

    pub fn tx_state_field(&self) -> &str {
        if (0..self.blocks.len()).any(|block| self.stored(block)) {
            "state"
        } else {
            "_state"
        }
    }

    pub fn atom(&self, ty: &Type, kinds: &[crate::classifications::Kind<'_>]) -> String {
        match ty {
            Type::Value(name) => format!("values::{}", identifier(name)),
            Type::Member { set } | Type::SubsetMember { set, .. } => self
                .set(set)
                .map_or_else(|| identifier(set), |i| self.identities[i].clone()),
            Type::Classification(name) => kinds
                .iter()
                .find(|kind| kind.ssf_name == name)
                .map_or_else(|| identifier(name), |kind| kind.name.clone()),
            Type::Collection { .. } => String::from("()"),
        }
    }

    pub fn scope(&self, block: BlockId) -> Option<Scope<'a>> {
        match self.blocks[block].at {
            Location::Set(i) => Some(Scope {
                set: &self.schema.sets[i].name,
                within: None,
            }),
            Location::Subset(i) => {
                let sub = &self.schema.subsets[i];
                Some(Scope {
                    set: &sub.set,
                    within: Some(&sub.qualifier),
                })
            }
            _ => None,
        }
    }

    pub fn variant(&self, block: BlockId) -> Option<(BlockId, usize, &str)> {
        let Location::Subset(i) = self.blocks[block].at else {
            return None;
        };
        let sub = &self.schema.subsets[i];
        let SubsetKind::Stage { field, within, .. } = &sub.kind else {
            return None;
        };
        let owner = match within {
            Some(within) => self.subset(&sub.set, within)?,
            None => self.set(&sub.set)?,
        };
        let index = self.blocks[owner]
            .fields
            .iter()
            .position(|item| item.ssf.name == *field)?;
        let stage = self.blocks[owner].fields[index].stage?;
        let (_, variant) = self.stages[stage]
            .kind
            .variants
            .iter()
            .find(|(value, _)| *value == sub.qualifier)?;
        Some((owner, index, variant))
    }

    pub fn exactly(&self, block: BlockId) -> bool {
        match self.blocks[block].at {
            Location::Singleton(i) => self.schema.singletons[i].count == SingletonCount::Exactly,
            Location::Subset(i) => matches!(
                self.schema.subsets[i].kind,
                SubsetKind::Singleton {
                    count: SingletonCount::Exactly
                }
            ),
            _ => false,
        }
    }

    pub fn singleton_subset(&self, block: BlockId) -> bool {
        matches!(self.blocks[block].at, Location::Subset(i) if matches!(self.schema.subsets[i].kind, SubsetKind::Singleton { .. }))
    }

    pub fn seq(&self, block: BlockId) -> bool {
        match self.blocks[block].at {
            Location::Set(i) => self.schema.sets[i].collection == Collection::Seq,
            Location::Subset(i) => matches!(
                self.schema.subsets[i].kind,
                SubsetKind::Plain {
                    collection: Collection::Seq
                }
            ),
            _ => false,
        }
    }

    pub fn stored(&self, block: BlockId) -> bool {
        match self.blocks[block].at {
            Location::Set(i) => !self.implicit(i),
            Location::Subset(i) => !matches!(self.schema.subsets[i].kind, SubsetKind::Stage { .. }),
            Location::Singleton(_) => true,
            Location::Pair { .. } => false,
        }
    }

    pub fn base(&self, block: BlockId) -> Option<BlockId> {
        let scope = self.scope(block)?;
        self.set(scope.set)
    }

    pub fn sub_blocks(&self, set: BlockId) -> impl Iterator<Item = BlockId> + '_ {
        self.blocks
            .iter()
            .enumerate()
            .filter_map(move |(i, block)| {
                (matches!(block.at, Location::Subset(_)) && self.base(i) == Some(set)).then_some(i)
            })
    }

    pub fn unique_fields(&self, block: BlockId, unique: &Unique) -> Option<Vec<&MemberField<'a>>> {
        unique
            .fields
            .iter()
            .map(|name| {
                let (owner, index) = self.key_field(block, name)?;
                Some(&self.blocks[owner].fields[index])
            })
            .collect()
    }

    pub fn key_field(&self, block: BlockId, name: &str) -> Option<(BlockId, usize)> {
        let mut candidate = Some(block);
        while let Some(block) = candidate {
            if let Some(i) = self.blocks[block]
                .fields
                .iter()
                .position(|field| field.ssf.name == name)
            {
                return Some((block, i));
            }
            candidate = self
                .variant(block)
                .map(|(owner, ..)| owner)
                .or_else(|| self.base(block).filter(|&base| base != block));
        }
        None
    }
}

pub(crate) fn field_setter(field: &MemberField<'_>) -> String {
    names::identifier(&format!("set_{}", bare(&field.name)))
}

fn key_name(declaration: &str) -> String {
    declaration
        .split([' ', '.'])
        .map(|word| snake(word).to_uppercase())
        .collect::<Vec<_>>()
        .join("_")
}

pub(crate) fn unique_description(block: &Block<'_>, key: &Unique) -> String {
    format!("{}: unique {}", block.declaration, key.fields.join(" and "))
}
