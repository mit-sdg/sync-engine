//! Generates state installation and access to the flow.

use std::fmt::Write;

use spec::{
    schema::{SingletonCount, Type},
    written::Collection,
};

use crate::{
    format::indent,
    model::{BlockId, BlockKind, Model, bare},
};

pub(crate) fn render(model: &Model<'_>, collectors: &[Option<String>], out: &mut String) {
    let stored: Vec<_> = model
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(id, block)| block.kind.storage().map(|storage| (id, storage)))
        .collect();
    let concept = &model.schema.concept;
    let _ = writeln!(
        out,
        "/// {concept}'s state.\n#[derive(Clone)]\npub struct State {{\n    relations: engine::Relations,"
    );
    for &(id, storage) in &stored {
        let block = &model.blocks[id];
        let row = block.row_type();
        let _ = writeln!(out, "    {}: engine::{storage}<{row}>,", block.method);
    }
    out.push_str("}\n\nimpl State {\n");
    if collectors.iter().any(Option::is_some) {
        out.push_str("    #[allow(unused_variables)]\n");
    }
    out.push_str("    pub fn new(store: &mut engine::Store) -> Result<Self, engine::Fault> {\n");
    let declarations = model
        .blocks
        .iter()
        .enumerate()
        .filter(|(id, _)| has_key(model, *id))
        .map(|(_, block)| block.key.as_str())
        .collect::<Vec<_>>();
    let declarations = declarations.join(", ");
    if declarations.len() <= 24 {
        let _ = writeln!(
            out,
            "        let relations = engine::Relations::new(store, &[{declarations}]);"
        );
    } else {
        let _ = writeln!(out, "        let relations = engine::Relations::new(");
        let _ = writeln!(out, "            store,\n            &[");
        for declaration in declarations.split(", ") {
            let _ = writeln!(out, "                {declaration},");
        }
        let _ = writeln!(out, "            ],\n        );");
    }
    for (id, block) in model.blocks.iter().enumerate() {
        if block.kind.storage().is_some() {
            let init = install(model, id, collectors[id].as_deref());
            let mut lines = String::new();
            let _ = writeln!(lines, "let {} = {init};", local(model, id));
            let mut indented = String::new();
            indent(&mut indented, &lines);
            indent(out, &indented);
        }
        if block.base == Some(id)
            && model
                .sub_blocks(id)
                .any(|subset| model.blocks[subset].kind.storage().is_some())
        {
            let members = members(model, id);
            if matches!(block.kind, BlockKind::ImplicitSet) {
                let key = &block.key;
                let _ = writeln!(
                    out,
                    "        let {members} = engine::Members::new(\n            store, relations, {key},\n        );"
                );
            } else {
                let _ = writeln!(
                    out,
                    "        let {members} = {}.members();",
                    local(model, id)
                );
            }
        }
    }
    if stored.is_empty() {
        out.push_str("        Ok(Self { relations })\n");
    } else {
        out.push_str("        Ok(Self {\n            relations,\n");
        for &(id, _) in &stored {
            let _ = writeln!(
                out,
                "            {}: {},",
                model.blocks[id].method,
                local(model, id)
            );
        }
        out.push_str("        })\n");
    }
    let state = if stored.is_empty() {
        ""
    } else {
        "state: self, "
    };
    let _ = writeln!(
        out,
        "    }}\n\n    pub fn tx<'a>(\n        &'a mut self,\n        flow: &'a mut engine::Flow,\n    ) -> Result<Tx<'a>, engine::Fault> {{\n        self.relations.check_store(flow, {concept:?})?;\n        Ok(Tx {{ {state}flow }})\n    }}\n}}\n"
    );
}

pub(crate) fn has_key(model: &Model<'_>, id: BlockId) -> bool {
    match model.blocks[id].kind {
        BlockKind::ImplicitSet => model
            .sub_blocks(id)
            .any(|id| model.blocks[id].kind.storage().is_some()),
        BlockKind::Pair { .. } => false,
        _ => true,
    }
}

pub(crate) fn local(model: &Model<'_>, id: BlockId) -> String {
    format!("table_{}", bare(&model.blocks[id].method))
}

fn members(model: &Model<'_>, base: BlockId) -> String {
    format!("members_of_{}", bare(&model.blocks[base].method))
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
    match block.kind {
        BlockKind::OwnedSet(collection) | BlockKind::ParameterSet(collection) => {
            let (create, fallible) = if matches!(block.kind, BlockKind::OwnedSet(_)) {
                ("owned", "?")
            } else {
                ("keyed", "")
            };
            let order = order(collection);
            let row = block.row_type();
            format!(
                "engine::Table::<{row}>::{create}(\n    store,\n    relations,\n    {key},\n    {order},\n){fallible}"
            )
        }
        BlockKind::Singleton(required) => {
            let mut init = format!(
                "engine::Single::new(\n    store,\n    relations,\n    {key},\n    {count},\n)"
            );
            if *required == SingletonCount::Exactly
                && block.fields.iter().all(|field| {
                    field.ssf.optional || matches!(field.ssf.ty, Type::Collection { .. })
                })
            {
                if block.fields.is_empty() {
                    init.push_str(".initially(store, ::std::default::Default::default)");
                } else {
                    let _ = writeln!(init, "\n    .initially(store, || {} {{", block.row);
                    for field in &block.fields {
                        let _ = writeln!(
                            init,
                            "        {}: ::std::default::Default::default(),",
                            field.name
                        );
                    }
                    init.push_str("    })");
                }
            }
            init
        }
        BlockKind::Subset(_) | BlockKind::SingletonSubset(_) => {
            let Some(base) = block.base else {
                return String::new();
            };
            let members = members(model, base);
            let mut collector = String::new();
            indent(&mut collector, collect.unwrap_or("None"));
            let (table, constructor, mode) = match block.kind {
                BlockKind::Subset(collection) => ("Table", "subset", order(collection)),
                _ => ("SingleSubset", "new", count),
            };
            let row = block.row_type();
            format!(
                "engine::{table}::<{row}>::{constructor}(\n    store,\n    {members},\n    {key},\n    {mode},\n{},\n)",
                collector.trim_end()
            )
        }
        _ => String::new(),
    }
}
