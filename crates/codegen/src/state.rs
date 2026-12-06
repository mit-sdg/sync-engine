//! Generates state installation and access to the flow.

use std::fmt::Write;

use spec::{
    schema::{SingletonCount, Type},
    written::Collection,
};

use crate::model::{BlockId, BlockKind, Model};

pub(crate) fn render(model: &Model<'_>, collectors: &[Option<String>], out: &mut String) {
    let concept = &model.schema.concept;
    let _ = writeln!(
        out,
        "/// {concept}'s state.\n#[derive(Clone)]\npub struct State {{\nrelations: engine::Relations,"
    );
    let mut fields = String::from("relations,");
    for block in &model.blocks {
        if let (Some(access), Some(storage)) = (&block.access, block.kind.storage()) {
            let name = &access.method;
            let _ = writeln!(
                out,
                "{name}: engine::{}<{}>,",
                storage.name(),
                block.row_type()
            );
            let _ = write!(fields, "{name},");
        }
    }
    out.push_str("}\n\nimpl State {\npub fn new(__store: &mut engine::Store) -> Result<Self, engine::Fault> {\n");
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
        "let relations = engine::Relations::new(__store, &[{declarations}]);"
    );
    for (id, block) in model.blocks.iter().enumerate() {
        if let Some(access) = &block.access {
            let init = install(model, id, collectors[id].as_deref());
            let _ = writeln!(out, "let {} = {init};", access.method);
        } else if matches!(block.kind, BlockKind::ImplicitSet) && has_key(model, id) {
            let _ = writeln!(
                out,
                "let __members_{id} = engine::Members::implicit(__store, relations, {});",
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
        "Ok(Self {{ {fields} }})\n}}\n\npub fn tx<'a>(&'a mut self, flow: &'a mut engine::Flow) -> Result<Tx<'a>, engine::Fault> {{\nself.relations.check_store(flow, {concept:?})?;\nOk(Tx {{ {state}flow }})\n}}\n}}\n"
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

fn install(model: &Model<'_>, id: BlockId, collect: Option<&str>) -> String {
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
                "engine::Table::<{row}>::new(__store, relations, {key}, {order}, engine::TableSource::{source}, {collect})?"
            )
        }
        BlockKind::Singleton(required) => {
            let collect = collect.unwrap_or("|_, _| {}");
            let mut init = format!(
                "engine::Single::<{row}>::new(__store, relations, {key}, {count}, {collect})"
            );
            if *required == SingletonCount::Exactly
                && block.fields.iter().all(|field| {
                    field.ssf.optional || matches!(field.ssf.ty, Type::Collection { .. })
                })
            {
                if block.row.is_some() {
                    let _ = write!(init, ".initially(__store, || {row} {{");
                    for field in &block.fields {
                        let _ =
                            writeln!(init, "{}: ::std::default::Default::default(),", field.name);
                    }
                    init.push_str("})");
                } else {
                    init.push_str(".initially(__store, ::std::default::Default::default)");
                }
            }
            init
        }
        BlockKind::Subset(_) | BlockKind::SingletonSubset(_) => {
            let Some(base) = block.base else {
                return String::new();
            };
            let members = model.blocks[base].access.as_ref().map_or_else(
                || format!("__members_{base}"),
                |access| format!("{}.members()", access.method),
            );
            let collect = collect.unwrap_or("|_, _, _, _| {}");
            match block.kind {
                BlockKind::Subset(collection) => {
                    let order = order(collection);
                    format!(
                        "engine::Table::<{row}>::new(__store, relations, {key}, {order}, engine::TableSource::Subset({members}), {collect})?"
                    )
                }
                _ => format!(
                    "engine::SingleSubset::<{row}>::subset(__store, {members}, {key}, {count}, {collect})"
                ),
            }
        }
        _ => String::new(),
    }
}
