//! Emits installation, startup, and row propagation shared by the accessors.

use std::fmt::Write;

use spec::schema::{Owner, Type};

use crate::{
    model::{Location, Model},
    render::row_type,
};

pub(crate) fn render(model: &Model<'_>, out: &mut String) {
    out.push_str("#[derive(Clone)]\npub struct State {\n    relations: ::engine::Relations,\n");
    for (i, block) in model
        .blocks
        .iter()
        .enumerate()
        .filter(|(i, _)| model.stored(*i))
    {
        let row = row_type(model, i);
        let ty = match block.at {
            Location::Set(set) => {
                if model.schema.sets[set].owner == Owner::Concept {
                    let _ = writeln!(out, "    origin_{i}: ::engine::Origin,");
                }
                format!("::engine::Rows<::std::option::Option<{row}>>")
            }
            Location::Singleton(_) => format!("::engine::Cell<{row}>"),
            Location::Subset(_) if model.singleton_subset(i) => {
                format!("::engine::Cell<(::engine::Ref, {row})>")
            }
            _ => format!("::engine::Rows<{row}>"),
        };
        let _ = writeln!(out, "    data_{i}: {ty},");
        if model.seq(i) {
            let _ = writeln!(out, "    order_{i}: ::engine::Order,");
        }
    }
    out.push_str("}\n\nimpl State {\n    pub fn new(store: &mut ::engine::Store) -> ::std::result::Result<Self, ::engine::Fault> {\n        let state = Self {\n            relations: ::engine::Relations::new(store),\n");
    for (i, block) in model
        .blocks
        .iter()
        .enumerate()
        .filter(|(i, _)| model.stored(*i))
    {
        if matches!(block.at, Location::Set(set) if model.schema.sets[set].owner == Owner::Concept)
        {
            let _ = writeln!(
                out,
                "            origin_{i}: ::engine::Origin::new(store)?,"
            );
        }
        let storage = if matches!(block.at, Location::Singleton(_)) || model.singleton_subset(i) {
            "Cell"
        } else {
            "Rows"
        };
        let _ = writeln!(
            out,
            "            data_{i}: ::engine::{storage}::new(store),"
        );
        if model.seq(i) {
            let _ = writeln!(out, "            order_{i}: ::engine::Order::new(store),");
        }
    }
    out.push_str("        };\n        let startup = state.clone();\n        store.on_startup(move |flow| startup.startup(flow));\n        __Ok(state)\n    }\n");
    let concept = &model.schema.concept;
    let state_field = model.tx_state_field();
    let _ = writeln!(
        out,
        "    pub fn tx<'a, 'store>(&'a mut self, flow: &'a mut ::engine::Flow<'store>) -> ::std::result::Result<Tx<'a, 'store>, ::engine::Fault> {{\n        if !self.relations.belongs_to(flow) {{\n            return __Err(flow.fault(::engine::Fault::new(::engine::FaultKind::WrongStore, {concept:?}, vec![])));\n        }}\n        __Ok(Tx {{ {state_field}: self, flow }})\n    }}"
    );
    out.push_str("    fn startup(&self, _flow: &mut ::engine::Flow<'_>) {\n");
    for (i, block) in model
        .blocks
        .iter()
        .enumerate()
        .filter(|(i, _)| model.exactly(*i))
    {
        if matches!(block.at, Location::Singleton(_))
            && block
                .fields
                .iter()
                .all(|field| field.ssf.optional || matches!(field.ssf.ty, Type::Collection { .. }))
        {
            let values = block
                .fields
                .iter()
                .map(|field| format!("{}: ::std::default::Default::default()", field.name))
                .collect::<Vec<_>>()
                .join(", ");
            let row = &block.row;
            let _ = writeln!(
                out,
                "        if self.data_{i}.get(_flow).is_none() {{ self.data_{i}.put(_flow, __Some({row} {{ {values} }})); }}"
            );
        }
        let previous = if model.singleton_subset(i) {
            ", __None"
        } else {
            ""
        };
        let _ = writeln!(out, "        self.refresh_{i}(_flow{previous});");
    }
    out.push_str("    }\n}\n\n");
}
