//! Generates typed access to state blocks and their read views.

use std::fmt::Write;

use spec::schema::Owner;

use crate::{
    collections, facts,
    model::{BlockId, Location, Model, bare, field_setter},
    names::{Names, snake},
    render::{row_type, stage_block},
    state,
};

pub(crate) fn render(model: &mut Model<'_>, kinds: &[crate::classifications::Kind<'_>]) -> String {
    let mut out = String::new();
    facts::render(model, &mut out);
    state::render(model, &mut out);
    let state = model.tx_state_field();
    let _ = writeln!(
        out,
        "pub struct Tx<'a> {{ {state}: &'a State, flow: &'a mut engine::Flow }}\n\nimpl Tx<'_> {{"
    );
    method(&mut out, "now(&self) -> u64", "self.flow.now()");
    method(&mut out, "random(&mut self) -> u64", "self.flow.random()");
    for (_, block) in model
        .blocks
        .iter()
        .enumerate()
        .filter(|(id, _)| model.stored(*id))
    {
        let name = &block.method;
        let access = &block.access;
        method(
            &mut out,
            &format!("{name}(&mut self) -> {access}<'_>"),
            &format!("{access}(self.{state}.{name}.tx(self.flow))"),
        );
    }
    let collections = collections::names(model, kinds);
    for field in &collections {
        field.factory(&mut out);
    }
    out.push_str("}\n\n");

    for (id, block) in model.blocks.iter().enumerate() {
        let row = row_type(model, id);
        if (model.stored(id) || matches!(block.at, Location::Pair { .. })) && row != "()" {
            view(model, id, &mut out);
        }
        if !model.stored(id) {
            continue;
        }
        let access = &block.access;
        let storage = state::storage(model, id);
        let _ = writeln!(
            out,
            "pub struct {access}<'a>(engine::{storage}Tx<'a, {row}>);\nimpl {access}<'_> {{"
        );
        if storage == "Table" {
            table(model, id, &mut out);
        } else {
            singleton(model, id, &mut out);
        }
        lookups(model, id, &mut out);
        out.push_str("}\n\n");
    }
    for field in &collections {
        field.render(model, &mut out);
    }
    out
}

fn view(model: &Model<'_>, id: BlockId, out: &mut String) {
    let block = &model.blocks[id];
    let view = &block.view;
    let row = &block.row;
    let field = if block.fields.is_empty() {
        "_row"
    } else {
        "row"
    };
    let _ = writeln!(
        out,
        "#[derive(Clone, Copy)]\npub struct {view}<'a> {{ {field}: &'a {row} }}"
    );
    if !block.fields.is_empty() {
        let _ = writeln!(out, "impl<'a> {view}<'a> {{");
        for field in &block.fields {
            let name = &field.name;
            method(
                out,
                &format!("{name}(&self) -> &'a {}", field.ty),
                &format!("&self.row.{name}"),
            );
        }
        out.push_str("}\n");
    }
    out.push('\n');
}

fn table(model: &Model<'_>, id: BlockId, out: &mut String) {
    let Some(base) = model.base(id) else { return };
    let identity = &model.identities[base];
    let block = &model.blocks[id];
    let row = row_type(model, id);
    let owned = base == id && model.schema.sets[base].owner == Owner::Concept;
    let ordered = model.seq(id);
    if owned {
        let add = if ordered { "append" } else { "add" };
        method(
            out,
            &format!("{add}(&mut self, row: {row}) -> {identity}"),
            &format!("{identity}(self.0.add(row))"),
        );
        method(
            out,
            &format!("reserve(&mut self) -> {identity}"),
            &format!("{identity}(self.0.reserve())"),
        );
        method(
            out,
            &format!("fill(&mut self, id: {identity}, row: {row})"),
            "self.0.fill(id.0, row);",
        );
    } else {
        let verb = if base == id {
            "set"
        } else if ordered {
            "append"
        } else {
            "add"
        };
        let (parameter, value) = row_argument(row);
        method(
            out,
            &format!("{verb}(&mut self, id: {identity}{parameter})"),
            &format!("self.0.set(id.0, {value});"),
        );
        if base == id && ordered {
            method(
                out,
                &format!("append(&mut self, id: {identity}, row: {row})"),
                "self.set(id, row);",
            );
        }
    }
    if row != "()" {
        let view = &block.view;
        let init = view_init(block);
        method(
            out,
            &format!("get(&self, id: {identity}) -> {}<{view}<'_>>", model.option),
            &format!("self.0.get(id.0).map(|row| {view} {{ {init} }})"),
        );
    }
    method(
        out,
        &format!("contains(&self, id: {identity}) -> bool"),
        "self.0.contains(id.0)",
    );
    method(
        out,
        &format!("iter(&self) -> impl Iterator<Item = {identity}> + '_"),
        &format!("self.0.iter().map({identity})"),
    );
    if ordered {
        method(
            out,
            &format!("move_before(&mut self, id: {identity}, before: {identity}) -> bool"),
            "self.0.move_before(id.0, before.0)",
        );
    }
    method(
        out,
        &format!("remove(&mut self, id: {identity}) -> bool"),
        "self.0.remove(id.0)",
    );
    for field in &block.fields {
        let name = &field.name;
        method(
            out,
            &format!(
                "{}(&mut self, id: {identity}, value: {})",
                field_setter(field),
                field.ty
            ),
            &format!(
                "self.0.update(id.0, |{row}| {row}.{name} = value);",
                row = row_local(&block.owner)
            ),
        );
    }
}

fn row_local(owner: &str) -> String {
    let name = snake(owner);
    if name == "value" {
        "row".into()
    } else {
        crate::names::identifier(&name)
    }
}

fn row_argument(row: &str) -> (String, &'static str) {
    if row == "()" {
        (String::new(), "()")
    } else {
        (format!(", row: {row}"), "row")
    }
}

pub(crate) fn view_init(block: &crate::model::Block<'_>) -> &'static str {
    if block.fields.is_empty() {
        "_row: row"
    } else {
        "row"
    }
}

fn singleton(model: &Model<'_>, id: BlockId, out: &mut String) {
    let block = &model.blocks[id];
    let view = &block.view;
    let row = row_type(model, id);
    let init = view_init(block);
    let option = model.option;
    let (ty, map, set, value) = if let Some(base) = model.base(id) {
        let identity = &model.identities[base];
        if row != "()" {
            method(
                out,
                &format!("fields(&self) -> {option}<{view}<'_>>"),
                &format!("self.0.fields().map(|row| {view} {{ {init} }})"),
            );
        }
        let (param, value) = row_argument(row);
        (
            identity.clone(),
            identity.clone(),
            format!("id: {identity}{param}"),
            format!("id.0, {value}"),
        )
    } else {
        (
            format!("{view}<'_>"),
            format!("|row| {view} {{ {init} }}"),
            format!("row: {row}"),
            "row".into(),
        )
    };
    if model.exactly(id) {
        method(
            out,
            &format!("get(&mut self) -> Result<{ty}, engine::Fault>"),
            &format!("self.0.get().map({map})"),
        );
        method(
            out,
            &format!("try_get(&mut self) -> {option}<{ty}>"),
            &format!("self.0.try_get().map({map})"),
        );
    } else {
        method(
            out,
            &format!("get(&self) -> {option}<{ty}>"),
            &format!("self.0.optional().map({map})"),
        );
        method(out, "clear(&mut self)", "self.0.clear();");
    }
    method(
        out,
        &format!("set(&mut self, {set})"),
        &format!("self.0.set({value});"),
    );
}

fn lookups(model: &Model<'_>, block: BlockId, out: &mut String) {
    let Some(base) = model.base(block) else {
        return;
    };
    let identity = &model.identities[base];
    let option = model.option;
    let mut names = Names::default();
    for name in [
        "get",
        "set",
        "try_get",
        "clear",
        "fields",
        "contains",
        "add",
        "append",
        "reserve",
        "fill",
        "remove",
        "move_before",
        "iter",
    ] {
        names.claim(name);
    }
    for field in &model.blocks[block].fields {
        names.claim(&field_setter(field));
    }

    let mut scopes = vec![(block, String::new())];
    for stage in model
        .sub_blocks(base)
        .filter(|&stage| stage_block(model, stage))
    {
        let mut root = stage;
        while let Some((parent, ..)) = model.variant(root) {
            root = parent;
        }
        if if model.stored(base) {
            block != base
        } else {
            root != block
        } {
            continue;
        }
        let Some(scope) = model.scope(stage) else {
            continue;
        };
        let qualifier = snake(scope.within.unwrap_or_default());
        let name = names.claim(&qualifier);
        let key = &model.blocks[stage].key;
        method(
            out,
            &format!("{name}(&self) -> impl Iterator<Item = {identity}> + '_"),
            &format!("self.0.members({key}).map({identity})"),
        );
        scopes.push((stage, format!("{qualifier}_")));
    }
    for (scope, prefix) in scopes {
        for (unique, key) in model.blocks[scope]
            .uniques
            .iter()
            .zip(&model.blocks[scope].unique_keys)
        {
            let Some(fields) = model.unique_fields(scope, unique) else {
                continue;
            };
            let (params, parts, suffix) = lookup_key(model, &fields);
            let name = names.claim(&format!("find_{prefix}by_{suffix}"));
            let (find, parts) = match parts.as_slice() {
                [part] => ("find", part.clone()),
                _ => ("find_parts", facts::key_parts(&parts)),
            };
            method(
                out,
                &format!("{name}(&mut self, {params}) -> {option}<{identity}>"),
                &format!("self.0.{find}({key}, {parts}).map({identity})"),
            );
        }
    }
}

pub(crate) fn lookup_key(
    model: &Model<'_>,
    fields: &[&crate::model::MemberField<'_>],
) -> (String, Vec<String>, String) {
    let mut names = Names::default();
    let mut parameters = Vec::new();
    let mut parts = Vec::new();
    let mut suffix = Vec::new();
    for field in fields {
        let name = names.claim(bare(&field.name));
        let ty = field.stage.map_or(field.value.as_str(), |stage| {
            model.stages[stage].kind.name.as_str()
        });
        parameters.push(format!("{name}: &{ty}"));
        suffix.push(bare(&name).to_owned());
        parts.push(name);
    }
    (parameters.join(", "), parts, suffix.join("_and_"))
}

pub(crate) fn method(out: &mut String, signature: &str, body: &str) {
    let _ = writeln!(out, "    pub fn {signature} {{ {body} }}");
}
