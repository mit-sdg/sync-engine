//! Generates state installation and access to the flow.

use std::fmt::Write;

use concept::{
    schema::{Field, SingletonCount, Type},
    written::Collection,
};

use crate::{
    model::{Block, BlockId, BlockKind, Model, bare},
    names::Names,
};

pub(crate) fn locals(model: &Model<'_>) -> Vec<String> {
    let mut names = Names::default();
    // Collectors can capture a base table by its local name.
    for name in [
        "store",
        "initial",
        "relations",
        "row",
        "flow",
        "id",
        "facts",
    ] {
        names.claim(name);
    }
    model
        .blocks
        .iter()
        .enumerate()
        .map(|(id, block)| match &block.access {
            Some(access) => names.claim(bare(&access.method)),
            None => names.claim(&format!("members_{id}")),
        })
        .collect()
}

pub(crate) fn needs_initial<'a>(
    count: &SingletonCount,
    mut fields: impl Iterator<Item = &'a Field>,
) -> bool {
    *count == SingletonCount::Exactly
        && fields.any(|field| !field.optional && !matches!(field.ty, Type::Collection { .. }))
}

fn initial_field<'a>(block: &'a Block<'_>) -> Option<&'a str> {
    let BlockKind::Singleton(count) = block.kind else {
        return None;
    };
    if needs_initial(count, block.fields.iter().map(|field| field.ssf)) {
        Some(&block.access.as_ref()?.method)
    } else {
        None
    }
}

pub(crate) fn render(
    model: &Model<'_>,
    locals: &[String],
    collectors: &[Option<String>],
    out: &mut String,
) {
    let concept = &model.schema.concept;
    let mut initial = model
        .blocks
        .iter()
        .filter_map(|block| Some((initial_field(block)?, block.row_type())))
        .peekable();
    let parameter = if initial.peek().is_some() {
        out.push_str("pub struct Initial {\n");
        for (name, row) in initial {
            let _ = writeln!(out, "pub {name}: {row},");
        }
        out.push_str("}\n\n");
        ", initial: Initial"
    } else {
        ""
    };
    let _ = writeln!(
        out,
        "/// {concept}'s state.\n#[derive(Clone)]\npub struct State {{\nrelations: engine::Relations,"
    );
    let mut fields = String::from("relations,");
    for (block, local) in model.blocks.iter().zip(locals) {
        if let (Some(access), Some(storage)) = (&block.access, block.kind.storage()) {
            let name = &access.method;
            let _ = writeln!(
                out,
                "{name}: engine::{}<{}>,",
                storage.name(),
                block.row_type()
            );
            if name == local {
                let _ = write!(fields, "{name},");
            } else {
                let _ = write!(fields, "{name}: {local},");
            }
        }
    }
    let _ = writeln!(
        out,
        "}}\n\nimpl State {{\npub fn new(store: &mut engine::Store{parameter}) -> Result<Self, engine::Fault> {{"
    );
    let declarations = model
        .blocks
        .iter()
        .enumerate()
        .filter(|(id, _)| has_key(model, *id))
        .map(|(_, block)| block.key.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let _ = writeln!(
        out,
        "let relations = engine::Relations::new(store, &[{declarations}]);"
    );
    for (id, (block, local)) in model.blocks.iter().zip(locals).enumerate() {
        if block.access.is_some() {
            let init = install(model, id, locals, collectors[id].as_deref());
            let _ = writeln!(out, "let {local} = {init};");
            if matches!(
                block.kind,
                BlockKind::OwnedSet(Collection::Seq) | BlockKind::ParameterSet(Collection::Seq)
            ) {
                for stage in model.sub_blocks(id).map(|stage| &model.blocks[stage]) {
                    if matches!(stage.kind, BlockKind::Stage { .. }) {
                        let _ = writeln!(
                            out,
                            "relations.order_stage(store, {}, {});",
                            stage.key, block.key
                        );
                    }
                }
            }
            if block.row.is_some() {
                let sets: Vec<_> = model
                    .blocks
                    .iter()
                    .enumerate()
                    .filter(|(candidate, _)| model.root(*candidate) == id)
                    .flat_map(|(_, candidate)| &candidate.fields)
                    .filter_map(|field| {
                        matches!(
                            field.ssf.ty,
                            Type::Collection {
                                collection: Collection::Set,
                                ..
                            }
                        )
                        .then_some(field.ssf.name.as_str())
                    })
                    .collect();
                let observe = if matches!(block.kind, BlockKind::SingletonSubset(_)) {
                    "observe_subset_wire"
                } else {
                    "observe_wire"
                };
                let _ = writeln!(
                    out,
                    "#[cfg(debug_assertions)]\nlet {local} = {local}.{observe}(&{sets:?});"
                );
            }
        } else if matches!(block.kind, BlockKind::ImplicitSet) && has_key(model, id) {
            let _ = writeln!(
                out,
                "let {local} = engine::Members::implicit(store, relations, {});",
                block.key
            );
        }
    }
    let state = if fields == "relations," {
        ""
    } else {
        "state: self, "
    };
    let _ = writeln!(
        out,
        "Ok(Self {{ {fields} }})\n}}\n\npub fn tx<'a>(&'a self, flow: &'a mut engine::Flow<'static>) -> Result<Tx<'a>, engine::Fault> {{\nself.relations.check_store(flow, {concept:?})?;\nOk(Tx {{ {state}flow }})\n}}\n\npub fn read_tx<'a>(&'a self, flow: &'a engine::Flow<'a>) -> Result<ReadTx<'a>, engine::Fault> {{\nself.relations.check_read(flow, {concept:?})?;\nOk(ReadTx {{ {state}flow }})\n}}\n"
    );
    out.push_str("#[cfg(debug_assertions)]\npub fn wrote_between(&self, flow: &engine::Flow, start: engine::Mark, end: engine::Mark) -> bool {\nself.relations.wrote_between(flow, start, end)\n}\n");
    out.push_str("/// The owned sets and seqs and their allocating origins, in declaration order.\npub fn wire_origins(&self) -> impl Iterator<Item = (&'static str, engine::Origin)> + use<> {\n");
    let origins: Vec<_> = model
        .blocks
        .iter()
        .filter(|block| matches!(block.kind, BlockKind::OwnedSet(_)))
        .filter_map(|block| Some((&block.declaration, &block.access.as_ref()?.method)))
        .collect();
    if origins.is_empty() {
        out.push_str("::std::iter::empty()\n");
    } else {
        out.push_str("[\n");
        for (name, method) in origins {
            let _ = writeln!(out, "({name:?}, self.{method}.origin()),");
        }
        out.push_str(
            "].into_iter().filter_map(|(name, origin)| origin.map(|origin| (name, origin)))\n",
        );
    }
    out.push_str("}\n}\n");
}

pub(crate) fn has_key(model: &Model<'_>, id: BlockId) -> bool {
    match model.blocks[id].kind {
        BlockKind::ImplicitSet => model
            .sub_blocks(id)
            .any(|id| model.blocks[id].access.is_some()),
        BlockKind::Pair { .. } => false,
        _ => true,
    }
}

fn install(model: &Model<'_>, id: BlockId, locals: &[String], collect: Option<&str>) -> String {
    let block = &model.blocks[id];
    let key = &block.key;
    let count = match block.kind.count() {
        Some(SingletonCount::Exactly) => "engine::Count::Required",
        _ => "engine::Count::Optional",
    };
    let order = |collection| match collection {
        Collection::Set => "engine::TableOrder::Set",
        Collection::Seq => "engine::TableOrder::Seq",
    };
    let row = block.row_type();
    match block.kind {
        BlockKind::OwnedSet(collection) | BlockKind::ParameterSet(collection) => {
            let source = if matches!(block.kind, BlockKind::OwnedSet(_)) {
                "Owned"
            } else {
                "Parameter"
            };
            let order = order(collection);
            let collect = collect.unwrap_or("|_, _, _, _| {}");
            format!(
                "engine::Table::<{row}>::new(store, relations, {key}, {order}, engine::TableSource::{source}, {collect})?"
            )
        }
        BlockKind::Singleton(SingletonCount::Exactly) => {
            let collect = collect.unwrap_or("|_, _| {}");
            let initial = initial_field(block)
                .map_or_else(|| empty_row(block), |name| format!("initial.{name}"));
            format!("engine::Required::<{row}>::new(store, relations, {key}, {initial}, {collect})")
        }
        BlockKind::Singleton(_) => {
            let collect = collect.unwrap_or("|_, _| {}");
            format!("engine::Single::<{row}>::new(store, relations, {key}, {collect})")
        }
        BlockKind::Subset(_) | BlockKind::SingletonSubset(_) => {
            let Some(base) = block.base else {
                return String::new();
            };
            let local = &locals[base];
            let members = if model.blocks[base].access.is_some() {
                format!("{local}.members()")
            } else {
                local.clone()
            };
            let collect = collect.unwrap_or("|_, _, _, _| {}");
            match block.kind {
                BlockKind::Subset(collection) => {
                    let order = order(collection);
                    format!(
                        "engine::Table::<{row}>::subset(store, {members}, {key}, {order}, {collect})"
                    )
                }
                _ => format!(
                    "engine::SingleSubset::<{row}>::subset(store, {members}, {key}, {count}, {collect})"
                ),
            }
        }
        _ => String::new(),
    }
}

fn empty_row(block: &Block<'_>) -> String {
    let Some(row) = &block.row else {
        return "()".into();
    };
    let mut value = format!("{row} {{");
    for field in &block.fields {
        let _ = writeln!(value, "{}: ::std::default::Default::default(),", field.name);
    }
    value.push('}');
    value
}
