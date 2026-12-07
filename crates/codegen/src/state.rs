//! Generates state installation and access to the flow.

use std::fmt::Write;

use spec::{
    schema::{SingletonCount, Type},
    written::Collection,
};

use crate::{
    model::{BlockId, BlockKind, Model, bare},
    names::Names,
};

pub(crate) fn locals(model: &Model<'_>) -> Vec<String> {
    let mut names = Names::default();
    // Collectors can capture a base table by its local name.
    for name in ["store", "relations", "row", "flow", "id", "facts"] {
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

pub(crate) fn render(
    model: &Model<'_>,
    locals: &[String],
    collectors: &[Option<String>],
    out: &mut String,
) {
    let concept = &model.schema.concept;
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
    out.push_str("}\n\nimpl State {\npub fn new(store: &mut engine::Store) -> Result<Self, engine::Fault> {\n");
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
        "Ok(Self {{ {fields} }})\n}}\n\npub fn tx<'a>(&'a mut self, flow: &'a mut engine::Flow) -> Result<Tx<'a>, engine::Fault> {{\nself.relations.check_store(flow, {concept:?})?;\nOk(Tx {{ {state}flow }})\n}}\n\npub fn read_tx<'a>(&'a self, flow: &'a engine::Flow) -> Result<ReadTx<'a>, engine::Fault> {{\nself.relations.check_read(flow, {concept:?})?;\nOk(ReadTx {{ {state}flow }})\n}}\n}}\n"
    );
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
        BlockKind::Singleton(required) => {
            let collect = collect.unwrap_or("|_, _| {}");
            let mut init = format!(
                "engine::Single::<{row}>::new(store, relations, {key}, {count}, {collect})"
            );
            if *required == SingletonCount::Exactly
                && block.fields.iter().all(|field| {
                    field.ssf.optional || matches!(field.ssf.ty, Type::Collection { .. })
                })
            {
                if block.row.is_some() {
                    let _ = write!(init, ".initially(store, || {row} {{");
                    for field in &block.fields {
                        let _ =
                            writeln!(init, "{}: ::std::default::Default::default(),", field.name);
                    }
                    init.push_str("})");
                } else {
                    init.push_str(".initially(store, ::std::default::Default::default)");
                }
            }
            init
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
                        "engine::Table::<{row}>::new(store, relations, {key}, {order}, engine::TableSource::Subset({members}), {collect})?"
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
