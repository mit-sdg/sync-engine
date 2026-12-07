//! Shared names and storage for checked declarations.

use std::collections::BTreeMap;

use concept::{
    schema::{Declared, Field, Owner, Schema, SingletonCount, SubsetKind, Type, Unique},
    written::Collection,
};

use crate::{
    classifications::{Kind, Stages},
    names::{Names, identifier, snake},
};

pub(crate) type BlockId = usize;
pub(crate) const OPTION: &str = "::std::option::Option";

#[derive(Clone, Copy)]
pub(crate) enum BlockKind<'a> {
    OwnedSet(Collection),
    ParameterSet(Collection),
    ImplicitSet,
    Singleton(&'a SingletonCount),
    Subset(Collection),
    SingletonSubset(&'a SingletonCount),
    Stage {
        owner: BlockId,
        field: usize,
        variant: &'a str,
    },
    Pair {
        owner: BlockId,
        field: usize,
        element: &'a Type,
    },
}

#[derive(Clone, Copy)]
pub(crate) enum Storage {
    Table,
    Single,
    Required,
    SingleSubset,
}

impl Storage {
    pub fn name(self) -> &'static str {
        match self {
            Self::Table => "Table",
            Self::Single => "Single",
            Self::Required => "Required",
            Self::SingleSubset => "SingleSubset",
        }
    }
}

impl<'a> BlockKind<'a> {
    pub fn storage(self) -> Option<Storage> {
        match self {
            Self::OwnedSet(_) | Self::ParameterSet(_) | Self::Subset(_) => Some(Storage::Table),
            Self::Singleton(SingletonCount::Exactly) => Some(Storage::Required),
            Self::Singleton(_) => Some(Storage::Single),
            Self::SingletonSubset(_) => Some(Storage::SingleSubset),
            _ => None,
        }
    }

    pub fn count(self) -> Option<&'a SingletonCount> {
        match self {
            Self::Singleton(count) | Self::SingletonSubset(count) => Some(count),
            _ => None,
        }
    }
}

pub(crate) struct MemberField<'a> {
    pub ssf: &'a Field,
    pub name: String,
    pub value: String,
    pub ty: String,
    pub stage: Option<usize>,
    pub pair: Option<BlockId>,
}

pub(crate) struct IdentityTarget<'a> {
    pub set: BlockId,
    pub member_key: Option<&'a str>,
    pub subset_key: Option<&'a str>,
}

pub(crate) struct Block<'a> {
    pub kind: BlockKind<'a>,
    pub base: Option<BlockId>,
    pub qualifier: Option<&'a str>,
    pub row: Option<String>,
    pub owner: String,
    pub declaration: String,
    pub fields: Vec<MemberField<'a>>,
    pub uniques: &'a [Unique],
    pub key: String,
    pub unique_keys: Vec<String>,
    pub view: Option<String>,
    pub access: Option<Accessor>,
}

pub(crate) struct Accessor {
    pub stem: String,
    pub ty: String,
    pub method: String,
}

impl Block<'_> {
    pub fn row_type(&self) -> &str {
        self.row.as_deref().unwrap_or("()")
    }

    pub fn field_declaration(&self, field: &MemberField<'_>) -> String {
        format!("{}.{}", self.declaration, field.ssf.name)
    }
}

pub(crate) struct Model<'a> {
    pub schema: &'a Schema,
    pub stages: Vec<Stages<'a>>,
    pub identities: Vec<String>,
    pub blocks: Vec<Block<'a>>,
    pub names: Names,
    pub tx_names: Names,
    stage_links: BTreeMap<(BlockId, usize), Stages<'a>>,
}

pub(crate) fn member(set: &concept::schema::Set) -> &str {
    set.member.as_deref().unwrap_or(&set.name)
}

pub(crate) fn bare(name: &str) -> &str {
    name.strip_prefix("r#").unwrap_or(name)
}

impl<'a> Model<'a> {
    pub fn new(
        schema: &'a Schema,
        kinds: &'a [Kind<'a>],
        names: Names,
        identities: Vec<String>,
        rows: Vec<Option<String>>,
        singleton_rows: Vec<Option<String>>,
    ) -> Self {
        let mut tx_names = Names::default();
        for name in ["now", "random", "entropy", "relations"] {
            tx_names.claim(name);
        }
        let mut model = Self {
            schema,
            stages: vec![],
            identities,
            blocks: vec![],
            names,
            tx_names,
            stage_links: Default::default(),
        };
        for (index, set) in schema.sets.iter().enumerate() {
            let kind = match (&set.declared, &set.owner, set.collection) {
                (Declared::Implicit, _, _) => BlockKind::ImplicitSet,
                (_, Owner::Concept, collection) => BlockKind::OwnedSet(collection),
                (_, Owner::Parameter, Collection::Set) if set.fields.is_empty() => {
                    BlockKind::ImplicitSet
                }
                (_, Owner::Parameter, collection) => BlockKind::ParameterSet(collection),
            };
            let row = if matches!(kind, BlockKind::ParameterSet(_)) && !set.fields.is_empty() {
                Some(model.names.claim(&format!("{}Fields", member(set))))
            } else {
                rows[index].clone()
            };
            model.push(
                kind,
                Some(index),
                None,
                row,
                member(set).into(),
                set.name.clone(),
                &set.fields,
                &set.uniques,
                &set.name,
            );
        }
        for (singleton, row) in schema.singletons.iter().zip(singleton_rows) {
            model.push(
                BlockKind::Singleton(&singleton.count),
                None,
                None,
                row,
                singleton.name.clone(),
                singleton.name.clone(),
                &singleton.fields,
                &[],
                &singleton.name,
            );
        }
        for subset in &schema.subsets {
            let Some(base) = model.set(&subset.set) else {
                continue;
            };
            let id = model.blocks.len();
            let kind = match &subset.kind {
                SubsetKind::Plain { collection } => BlockKind::Subset(*collection),
                SubsetKind::Singleton { count } => BlockKind::SingletonSubset(count),
                SubsetKind::Stage {
                    classification,
                    field,
                    within,
                } => {
                    let owner = within
                        .as_deref()
                        .and_then(|name| model.subset(&subset.set, name))
                        .unwrap_or(base);
                    let fields = if owner == base {
                        &schema.sets[base].fields
                    } else {
                        &schema.subsets[owner - schema.sets.len() - schema.singletons.len()].fields
                    };
                    let Some(field) = fields.iter().position(|candidate| candidate.name == *field)
                    else {
                        continue;
                    };
                    let Some(kind) = kinds.iter().find(|kind| kind.ssf_name == classification)
                    else {
                        continue;
                    };
                    let Some((variant, (_, variant_name))) = kind
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, (value, _))| *value == subset.qualifier)
                    else {
                        continue;
                    };
                    // A stage can be declared before its owner.
                    model.link_stage(owner, field, kind, variant, id);
                    BlockKind::Stage {
                        owner,
                        field,
                        variant: variant_name,
                    }
                }
            };
            let member = member(&schema.sets[base]);
            let owner = format!("{}{member}", subset.qualifier);
            let (declaration, method) = if matches!(kind, BlockKind::SingletonSubset(_)) {
                (format!("{} {member}", subset.qualifier), owner.clone())
            } else {
                (
                    format!("{} {}", subset.qualifier, subset.set),
                    format!("{}{}", subset.qualifier, subset.set),
                )
            };
            let row = if kind.storage().is_some() && !subset.fields.is_empty() {
                Some(model.names.claim(&owner))
            } else {
                None
            };
            model.push(
                kind,
                Some(base),
                Some(&subset.qualifier),
                row,
                owner,
                declaration,
                &subset.fields,
                &subset.uniques,
                &method,
            );
        }
        model.name_stages();
        let mut block = 0;
        while block < model.blocks.len() {
            model.name_fields(block, kinds);
            block += 1;
        }
        model
    }

    fn link_stage(
        &mut self,
        owner: BlockId,
        field: usize,
        kind: &'a Kind<'a>,
        variant: usize,
        id: BlockId,
    ) {
        let stages = self
            .stage_links
            .entry((owner, field))
            .or_insert_with(|| Stages {
                kind,
                name: String::new(),
                blocks: vec![None; kind.variants.len()],
            });
        stages.blocks[variant] = Some(id);
    }

    fn name_stages(&mut self) {
        for ((owner, field), mut stages) in std::mem::take(&mut self.stage_links) {
            let owner = &mut self.blocks[owner];
            stages.name = self
                .names
                .claim(&format!("{}{}", owner.owner, stages.kind.ssf_name));
            owner.fields[field].stage = Some(self.stages.len());
            self.stages.push(stages);
        }
    }

    fn field_names(&self, block: BlockId) -> Names {
        let mut names = self.enclosing_field_names(block);
        for field in &self.blocks[block].fields {
            names.claim(&snake(&field.ssf.name));
        }
        names
    }

    fn enclosing_field_names(&self, block: BlockId) -> Names {
        match self.blocks[block].kind {
            BlockKind::Stage { owner, .. } => self.field_names(owner),
            _ => Names::default(),
        }
    }

    fn name_fields(&mut self, block: BlockId, kinds: &[Kind<'_>]) {
        let mut names = self.enclosing_field_names(block);
        for field in 0..self.blocks[block].fields.len() {
            let entry = &self.blocks[block].fields[field];
            let ssf = entry.ssf;
            let value = if let Some(stage) = entry.stage {
                self.stages[stage].name.clone()
            } else if let Type::Collection {
                collection,
                element,
                fields,
                uniques,
            } = &ssf.ty
            {
                let element_ty = self.atom(element, kinds);
                match collection {
                    Collection::Seq => format!("engine::Sequence<{element_ty}>"),
                    Collection::Set if fields.is_empty() && uniques.is_empty() => {
                        format!("engine::Set<{element_ty}>")
                    }
                    Collection::Set => {
                        let element_name = match &**element {
                            Type::Member { set } | Type::SubsetMember { set, .. } => {
                                self.member_name(set)
                            }
                            Type::Value(name) | Type::Classification(name) => name,
                            Type::Collection { .. } => &ssf.name,
                        };
                        let parent = &self.blocks[block];
                        let owner = format!("{}{element_name}", parent.owner);
                        let row = (!fields.is_empty()).then(|| self.names.claim(&owner));
                        let path = format!("{}.{}", parent.declaration, ssf.name);
                        let pair = self.blocks.len();
                        self.push(
                            BlockKind::Pair {
                                owner: block,
                                field,
                                element,
                            },
                            None,
                            None,
                            row.clone(),
                            owner,
                            path,
                            fields,
                            uniques,
                            &ssf.name,
                        );
                        self.blocks[block].fields[field].pair = Some(pair);
                        format!(
                            "engine::Pairs<{element_ty}, {}>",
                            row.as_deref().unwrap_or("()")
                        )
                    }
                }
            } else {
                self.atom(&ssf.ty, kinds)
            };
            let entry = &mut self.blocks[block].fields[field];
            entry.name = names.claim(&snake(&ssf.name));
            entry.ty = if ssf.optional {
                format!("{OPTION}<{value}>")
            } else {
                value.clone()
            };
            entry.value = value;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        kind: BlockKind<'a>,
        base: Option<BlockId>,
        qualifier: Option<&'a str>,
        row: Option<String>,
        owner: String,
        declaration: String,
        fields: &'a [Field],
        uniques: &'a [Unique],
        method_name: &str,
    ) {
        let view = row
            .as_ref()
            .map(|row| self.names.claim(&format!("{}View", bare(row))));
        let access = kind.storage().map(|_| Accessor {
            stem: method_name.into(),
            ty: self.names.claim(&format!("{method_name}Tx")),
            method: self.tx_names.claim(&snake(method_name)),
        });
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
            kind,
            base,
            qualifier,
            row,
            owner,
            declaration,
            uniques,
            key,
            unique_keys,
            view,
            access,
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
        });
    }

    pub fn set(&self, name: &str) -> Option<BlockId> {
        self.schema.sets.iter().position(|set| set.name == name)
    }

    pub fn identity_target(&self, ty: &Type) -> Option<IdentityTarget<'_>> {
        let (set, subset) = match ty {
            Type::Member { set } => (set, None),
            Type::SubsetMember { set, qualifier } => (set, self.subset(set, qualifier)),
            _ => return None,
        };
        let set = self.set(set)?;
        let block = &self.blocks[set];
        Some(IdentityTarget {
            set,
            member_key: (!matches!(block.kind, BlockKind::ImplicitSet)).then_some(&block.key),
            subset_key: subset.map(|id| self.blocks[id].key.as_str()),
        })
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

    pub fn atom(&self, ty: &Type, kinds: &[Kind<'_>]) -> String {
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

    pub fn sub_blocks(&self, base: BlockId) -> impl Iterator<Item = BlockId> + '_ {
        self.blocks
            .iter()
            .enumerate()
            .filter_map(move |(i, block)| (block.base == Some(base) && base != i).then_some(i))
    }

    pub fn root(&self, mut id: BlockId) -> BlockId {
        while let BlockKind::Stage { owner, .. } | BlockKind::Pair { owner, .. } =
            self.blocks[id].kind
        {
            id = owner;
        }
        id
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
        while let Some(id) = candidate {
            let block = &self.blocks[id];
            if let Some(i) = block.fields.iter().position(|field| field.ssf.name == name) {
                return Some((id, i));
            }
            candidate = match block.kind {
                BlockKind::Stage { owner, .. } => Some(owner),
                _ => block.base.filter(|&base| base != id),
            };
        }
        None
    }
}

pub(crate) fn field_setter(field: &MemberField<'_>) -> String {
    identifier(&format!("set_{}", bare(&field.name)))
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
