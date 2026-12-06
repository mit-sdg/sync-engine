//! Generates state installation and access to the flow.

use std::fmt::Write;

use spec::schema::{Owner, Type};

use crate::{
    facts,
    model::{BlockId, Location, Model, bare},
    render::row_type,
};

pub(crate) fn render(model: &Model<'_>, out: &mut String) {
    let stored: Vec<_> = (0..model.blocks.len())
        .filter(|&id| model.stored(id))
        .collect();
    let concept = &model.schema.concept;
    let _ = writeln!(
        out,
        "/// {concept}'s state.\n#[derive(Clone)]\npub struct State {{\n    relations: engine::Relations,"
    );
    for &id in &stored {
        let block = &model.blocks[id];
        let storage = storage(model, id);
        let row = row_type(model, id);
        let _ = writeln!(out, "    {}: engine::{storage}<{row}>,", block.method);
    }
    out.push_str("}\n\nimpl State {\n    pub fn new(store: &mut engine::Store) -> Result<Self, engine::Fault> {\n");
    let declarations = model
        .blocks
        .iter()
        .enumerate()
        .filter(|(id, block)| {
            !matches!(block.at, Location::Pair { .. })
                && (!matches!(block.at, Location::Set(_)) || has_members(model, *id))
        })
        .map(|(_, block)| block.key.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let _ = writeln!(
        out,
        "        let relations = engine::Relations::new(store, &[{declarations}]);"
    );
    for id in 0..model.blocks.len() {
        let block = &model.blocks[id];
        let method = &block.method;
        if model.stored(id) {
            let init = install(model, id);
            let _ = writeln!(out, "        let {method} = {init};");
        }
        if let Location::Set(set) = block.at
            && model.sub_blocks(set).any(|subset| model.stored(subset))
        {
            let members = members(model, set);
            if model.implicit(set) {
                let key = &block.key;
                let _ = writeln!(
                    out,
                    "        let {members} = engine::Members::new(store, relations, {key});"
                );
            } else {
                let _ = writeln!(out, "        let {members} = {method}.members();");
            }
        }
    }
    let fields = stored
        .iter()
        .map(|&id| format!(", {}", model.blocks[id].method))
        .collect::<String>();
    let state = model.tx_state_field();
    let _ = writeln!(out, "        Ok(Self {{ relations{fields} }})\n    }}");
    let _ = writeln!(
        out,
        "    pub fn tx<'a>(&'a mut self, flow: &'a mut engine::Flow) -> Result<Tx<'a>, engine::Fault> {{\n        self.relations.check_store(flow, {concept:?})?;\n        Ok(Tx {{ {state}: self, flow }})\n    }}\n}}\n"
    );
}

pub(crate) fn storage(model: &Model<'_>, block: BlockId) -> &'static str {
    match model.blocks[block].at {
        Location::Singleton(_) => "Single",
        _ if model.singleton_subset(block) => "SingleSubset",
        _ => "Table",
    }
}

pub(crate) fn has_members(model: &Model<'_>, set: BlockId) -> bool {
    !model.implicit(set) || model.sub_blocks(set).any(|id| model.stored(id))
}

fn members(model: &Model<'_>, set: BlockId) -> String {
    format!("_members_of_{}", bare(&model.blocks[set].method))
}

fn install(model: &Model<'_>, id: BlockId) -> String {
    let block = &model.blocks[id];
    let key = &block.key;
    let count = if model.exactly(id) {
        "Required"
    } else {
        "Optional"
    };
    let order = if model.seq(id) { "Seq" } else { "Set" };
    let order = format!("engine::TableOrder::{order}");
    match block.at {
        Location::Set(set) => match model.schema.sets[set].owner {
            Owner::Concept => format!("engine::Table::owned(store, relations, {key}, {order})?"),
            Owner::Parameter => format!("engine::Table::keyed(store, relations, {key}, {order})"),
        },
        Location::Singleton(_) => {
            let mut init =
                format!("engine::Single::new(store, relations, {key}, engine::Count::{count})");
            if model.exactly(id)
                && block.fields.iter().all(|field| {
                    field.ssf.optional || matches!(field.ssf.ty, Type::Collection { .. })
                })
            {
                let row = &block.row;
                let fields = block
                    .fields
                    .iter()
                    .map(|field| format!("{}: Default::default()", field.name))
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = write!(init, ".initially(store, || {row} {{ {fields} }})");
            }
            init
        }
        Location::Subset(_) => {
            let Some(base) = model.base(id) else {
                return String::new();
            };
            let members = members(model, base);
            let collect = facts::subset_collector(model, id, base);
            if model.singleton_subset(id) {
                format!(
                    "engine::SingleSubset::new(store, {members}, {key}, engine::Count::{count}, {collect})"
                )
            } else {
                format!("engine::Table::subset(store, {members}, {key}, {order}, {collect})")
            }
        }
        Location::Pair { .. } => String::new(),
    }
}
