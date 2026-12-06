//! Generates typed access to state blocks and their read views.

use std::fmt::Write;

use spec::{schema::SingletonCount, written::Collection};

use crate::{
    collections, facts,
    format::{chain, method},
    model::{BlockId, BlockKind, Model, OPTION, bare, field_setter},
    names::{Names, snake},
    state,
};

pub(crate) fn render(model: &mut Model<'_>, kinds: &[crate::classifications::Kind<'_>]) -> String {
    let mut out = String::new();
    let collectors = facts::render(model, &mut out);
    state::render(model, &collectors, &mut out);
    out.push_str("pub struct Tx<'a> {\n");
    if model
        .blocks
        .iter()
        .any(|block| block.kind.storage().is_some())
    {
        out.push_str("    state: &'a State,\n");
    }
    out.push_str("    flow: &'a mut engine::Flow,\n}\n\nimpl Tx<'_> {\n");
    method(&mut out, "now(&self) -> engine::Time", "self.flow.now()");
    method(&mut out, "random(&mut self) -> u64", "self.flow.random()");
    for block in model
        .blocks
        .iter()
        .filter(|block| block.kind.storage().is_some())
    {
        let name = &block.method;
        let access = &block.access;
        method(
            &mut out,
            &format!("{name}(&mut self) -> {access}<'_>"),
            &format!("{access}(self.state.{name}.tx(self.flow))"),
        );
    }
    let collections = collections::names(model, kinds);
    for field in &collections {
        field.factory(model, &mut out);
    }
    out.push_str("}\n\n");

    for (id, block) in model.blocks.iter().enumerate() {
        let row = block.row_type();
        if !block.view.is_empty() {
            view(model, id, &mut out);
        }
        let Some(storage) = block.kind.storage() else {
            continue;
        };
        let access = &block.access;
        let _ = writeln!(
            out,
            "pub struct {access}<'a>(engine::{storage}Tx<'a, {row}>);\n\nimpl {access}<'_> {{"
        );
        if storage == "Table" {
            table(model, id, &mut out);
        } else {
            singleton(model, id, &mut out);
        }
        lookups(model, id, &mut out);
        out.push_str("}\n\n");
    }
    let edit_result = model.names.claim("EditResult");
    for field in &collections {
        field.render(model, &edit_result, &mut out);
    }
    out
}

fn view(model: &Model<'_>, id: BlockId, out: &mut String) {
    let block = &model.blocks[id];
    let view = &block.view;
    let row = &block.row;
    let _ = writeln!(
        out,
        "#[derive(Clone, Copy)]\npub struct {view}<'a>(&'a {row});\n"
    );
    let _ = writeln!(out, "impl<'a> {view}<'a> {{");
    for field in &block.fields {
        let name = &field.name;
        method(
            out,
            &format!("{name}(&self) -> &'a {}", field.ty),
            &format!("&self.0.{name}"),
        );
    }
    out.push_str("}\n\n");
}

fn table(model: &Model<'_>, id: BlockId, out: &mut String) {
    let block = &model.blocks[id];
    let Some(base) = block.base else { return };
    let identity = &model.identities[base];
    let row = block.row_type();
    let ordered = matches!(
        block.kind,
        BlockKind::OwnedSet(Collection::Seq)
            | BlockKind::ParameterSet(Collection::Seq)
            | BlockKind::Subset(Collection::Seq)
    );
    if matches!(block.kind, BlockKind::OwnedSet(_)) {
        let (parameter, value) = row_argument(row);
        let add = if ordered { "append" } else { "add" };
        method(
            out,
            &format!("{add}(&mut self{parameter}) -> {identity}"),
            &format!("{identity}(self.0.add({value}))"),
        );
        method(
            out,
            &format!("reserve(&mut self) -> {identity}"),
            &format!("{identity}(self.0.reserve())"),
        );
        method(
            out,
            &format!("fill(&mut self, id: {identity}{parameter})"),
            &format!("self.0.fill(id.0, {value});"),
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
    }
    if row != "()" {
        let view = &block.view;
        method(
            out,
            &format!("get(&self, id: {identity}) -> {OPTION}<{view}<'_>>"),
            &format!("self.0.get(id.0).map({view})"),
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
            &format!("self.0.update(id.0, |row| row.{name} = value);"),
        );
    }
}

fn row_argument(row: &str) -> (String, &'static str) {
    if row == "()" {
        (String::new(), "()")
    } else {
        (format!(", row: {row}"), "row")
    }
}

fn singleton(model: &Model<'_>, id: BlockId, out: &mut String) {
    let block = &model.blocks[id];
    let view = &block.view;
    let row = block.row_type();
    let required = block.kind.count() == Some(&SingletonCount::Exactly);
    let (ty, map, set, value) = if let Some(base) = block.base {
        let identity = &model.identities[base];
        if row != "()" {
            if required {
                method(
                    out,
                    &format!("fields(&mut self) -> Result<{view}<'_>, engine::Fault>"),
                    &format!("self.0.required_fields().map({view})"),
                );
            } else {
                method(
                    out,
                    &format!("fields(&self) -> {OPTION}<{view}<'_>>"),
                    &format!("self.0.fields().map({view})"),
                );
            }
        }
        let (param, value) = row_argument(row);
        (
            identity.clone(),
            format!(".map({identity})"),
            format!(", id: {identity}{param}"),
            format!("id.0, {value}"),
        )
    } else if row == "()" {
        ("()".into(), ".copied()".into(), String::new(), "()".into())
    } else {
        (
            format!("{view}<'_>"),
            format!(".map({view})"),
            ", row: ".to_owned() + row,
            "row".into(),
        )
    };
    if required {
        method(
            out,
            &format!("get(&mut self) -> Result<{ty}, engine::Fault>"),
            &format!("self.0.get(){map}"),
        );
        method(
            out,
            &format!("try_get(&mut self) -> {OPTION}<{ty}>"),
            &format!("self.0.try_get(){map}"),
        );
    } else {
        method(
            out,
            &format!("get(&self) -> {OPTION}<{ty}>"),
            &format!("self.0.optional(){map}"),
        );
        method(out, "clear(&mut self)", "self.0.clear();");
    }
    method(
        out,
        &format!("set(&mut self{set})"),
        &format!("self.0.set({value});"),
    );
}

fn lookups(model: &Model<'_>, block: BlockId, out: &mut String) {
    let Some(base) = model.blocks[block].base else {
        return;
    };
    let identity = &model.identities[base];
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
    for stage in model.sub_blocks(base) {
        let item = &model.blocks[stage];
        if !matches!(item.kind, BlockKind::Stage { .. }) {
            continue;
        }
        let accessor = if model.blocks[base].kind.storage().is_some() {
            base
        } else {
            model.root(stage)
        };
        if accessor != block {
            continue;
        }
        let qualifier = snake(item.qualifier.unwrap_or_default());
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
            let body = if find == "find_parts" {
                format!("let parts = {parts};\nself.0.find_parts({key}, parts).map({identity})")
            } else {
                chain(
                    "self.0",
                    &[
                        &format!(".find({key}, {parts})"),
                        &format!(".map({identity})"),
                    ],
                )
            };
            method(
                out,
                &format!("{name}(&mut self, {params}) -> {OPTION}<{identity}>"),
                &body,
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
