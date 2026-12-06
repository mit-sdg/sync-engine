//! Generates typed access to sets, subsets, and singletons.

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
    state::render(model, &mut out);

    // The reborrow is shorter than the store's exclusive borrow by the flow.
    let state_field = model.tx_state_field();
    let _ = writeln!(
        out,
        "pub struct Tx<'a, 'store> {{\n    {state_field}: &'a State,\n    flow: &'a mut ::engine::Flow<'store>,\n}}\n\nimpl<'store> Tx<'_, 'store> {{\n    pub fn now(&self) -> u64 {{ self.flow.now() }}\n    pub fn random(&mut self) -> u64 {{ self.flow.random() }}"
    );
    for (_, block) in model
        .blocks
        .iter()
        .enumerate()
        .filter(|(i, _)| model.stored(*i))
    {
        let _ = writeln!(
            out,
            "    pub fn {}(&mut self) -> {}<'_, 'store> {{ {} {{ state: self.state, flow: self.flow }} }}",
            block.method, block.access, block.access
        );
    }
    let collections = collections::names(model, kinds);
    for field in &collections {
        field.factory(&mut out);
    }
    out.push_str("}\n\n");

    for (i, block) in model.blocks.iter().enumerate() {
        if !stage_block(model, i)
            && (!block.fields.is_empty()
                || matches!(
                    block.at,
                    Location::Set(_) | Location::Singleton(_) | Location::Pair { .. }
                ))
            && (model.stored(i) || matches!(block.at, Location::Pair { .. }))
        {
            let view = &block.view;
            let row = &block.row;
            let _ = writeln!(
                out,
                "#[derive(Clone, Copy)]\npub struct {view}<'a> {{ _row: &'a {row} }}"
            );
            if !block.fields.is_empty() {
                let _ = writeln!(out, "impl<'a> {view}<'a> {{");
                for field in &block.fields {
                    let _ = writeln!(
                        out,
                        "    pub fn {}(&self) -> &'a {} {{ &self._row.{} }}",
                        field.name, field.ty, field.name
                    );
                }
                out.push_str("}\n");
            }
            out.push('\n');
        }
        if model.stored(i) {
            let access = &block.access;
            let _ = writeln!(
                out,
                "pub struct {access}<'a, 'store> {{\n    state: &'a State,\n    flow: &'a mut ::engine::Flow<'store>,\n}}\nimpl {access}<'_, '_> {{"
            );
            if matches!(block.at, Location::Singleton(_)) || model.singleton_subset(i) {
                singleton(model, i, &mut out);
            } else {
                set(model, i, &mut out);
            }
            lookups(model, i, &mut out);
            out.push_str("}\n\n");
        }
    }
    for field in &collections {
        field.render(model, &mut out);
    }
    facts::render(model, &mut out);
    out
}

fn set(model: &Model<'_>, block: BlockId, out: &mut String) {
    let item = &model.blocks[block];
    let Some(base) = model.base(block) else {
        return;
    };
    let identity = &model.identities[base];
    let row = row_type(model, block);
    let declaration = &item.declaration;
    let view = &item.view;
    let owned = base == block && model.schema.sets[base].owner == Owner::Concept;
    let append = if model.seq(block) {
        format!(" self.state.order_{block}.append(self.flow, id.0);")
    } else {
        String::new()
    };
    let input = if row == "()" { "" } else { ", row: " };
    let parameter = if row == "()" {
        String::new()
    } else {
        format!("{input}{row}")
    };
    let value = if row == "()" { "()" } else { "row" };

    if owned {
        let add = if model.seq(block) { "append" } else { "add" };
        let _ = writeln!(
            out,
            "    pub fn {add}(&mut self, row: {row}) -> {identity} {{\n        let id = self.reserve();\n        self.fill(id, row);\n        id\n    }}\n    pub fn reserve(&mut self) -> {identity} {{\n        let id = self.state.origin_{block}.allocate(self.flow);\n        self.state.data_{block}.put(self.flow, id, __Some(__None));\n        self.state.refresh_{base}(self.flow, id);\n        {identity}(id)\n    }}\n    pub fn fill(&mut self, id: {identity}, row: {row}) {{\n        if !matches!(self.state.data_{block}.get(self.flow, id.0), __Some(__None)) {{\n            self.flow.fault(::engine::Fault::new(::engine::FaultKind::NoReservation, {declaration:?}, vec![::engine::Subject::member(id.0)]));\n            return;\n        }}\n        self.state.data_{block}.put(self.flow, id.0, __Some(__Some(row)));{append}\n        self.state.refresh_{base}(self.flow, id.0);\n    }}"
        );
    } else {
        let verb = if base == block {
            "set"
        } else if model.seq(block) {
            "append"
        } else {
            "add"
        };
        let value = if base == block {
            format!("__Some({value})")
        } else {
            value.into()
        };
        let _ = writeln!(
            out,
            "    pub fn {verb}(&mut self, id: {identity}{parameter}) {{\n        self.state.data_{block}.put(self.flow, id.0, __Some({value}));{append}\n        self.state.refresh_{base}(self.flow, id.0);\n    }}"
        );
    }

    if base == block && !owned && model.seq(block) {
        let _ = writeln!(
            out,
            "    pub fn append(&mut self, id: {identity}, row: {row}) {{ self.set(id, row); }}"
        );
    }
    let unfilled = if base == block {
        ".and_then(|row| row.as_ref())"
    } else {
        ""
    };
    if row != "()" {
        let _ = writeln!(
            out,
            "    pub fn get(&self, id: {identity}) -> ::std::option::Option<{view}<'_>> {{\n        self.state.data_{block}.get(self.flow, id.0){unfilled}.map(|row| {view} {{ _row: row }})\n    }}"
        );
    }
    let _ = writeln!(
        out,
        "    pub fn contains(&self, id: {identity}) -> bool {{ self.state.data_{block}.get(self.flow, id.0){unfilled}.is_some() }}"
    );
    let iter = if model.seq(block) {
        format!("self.state.order_{block}.iter(self.flow)")
    } else {
        format!("self.state.relations.members(self.flow, {block})")
    };
    let _ = writeln!(
        out,
        "    pub fn iter(&self) -> impl ::std::iter::Iterator<Item = {identity}> + '_ {{ {iter}.map({identity}) }}"
    );
    if model.seq(block) {
        let _ = writeln!(
            out,
            "    pub fn move_before(&mut self, id: {identity}, before: {identity}) -> bool {{ self.state.order_{block}.move_before(self.flow, id.0, before.0) }}"
        );
    }
    let _ = writeln!(
        out,
        "    pub fn remove(&mut self, id: {identity}) -> bool {{\n        if !self.contains(id) {{ return false; }}"
    );
    if owned {
        for subset in model.sub_blocks(base).filter(|&i| model.stored(i)) {
            if model.singleton_subset(subset) {
                let _ = writeln!(
                    out,
                    "        if self.state.data_{subset}.get(self.flow).is_some_and(|(member, _)| *member == id.0) {{\n            self.state.data_{subset}.put(self.flow, __None);"
                );
                if model.exactly(subset) {
                    let _ = writeln!(
                        out,
                        "            self.state.refresh_{subset}(self.flow, __Some(id.0));"
                    );
                }
                out.push_str("        }\n");
            } else {
                let _ = writeln!(
                    out,
                    "        self.state.data_{subset}.put(self.flow, id.0, __None);"
                );
                if model.seq(subset) {
                    let _ = writeln!(
                        out,
                        "        self.state.order_{subset}.remove(self.flow, id.0);"
                    );
                }
            }
        }
    }
    let _ = writeln!(
        out,
        "        self.state.data_{block}.put(self.flow, id.0, __None);"
    );
    if model.seq(block) {
        let _ = writeln!(
            out,
            "        self.state.order_{block}.remove(self.flow, id.0);"
        );
    }
    let _ = writeln!(
        out,
        "        self.state.refresh_{base}(self.flow, id.0);\n        true\n    }}"
    );

    for field in &item.fields {
        let setter = field_setter(field);
        let ty = &field.ty;
        let name = &field.name;
        let value = if base == block { "__Some(row)" } else { "row" };
        let _ = writeln!(
            out,
            "    pub fn {setter}(&mut self, id: {identity}, value: {ty}) {{\n        let __Some(mut row) = self.state.data_{block}.get(self.flow, id.0){unfilled}.cloned() else {{\n            self.flow.fault(::engine::Fault::new(::engine::FaultKind::MissingMember, {declaration:?}, vec![::engine::Subject::member(id.0)]));\n            return;\n        }};\n        row.{name} = value;\n        self.state.data_{block}.put(self.flow, id.0, __Some({value}));\n        self.state.refresh_{base}(self.flow, id.0);\n    }}"
        );
    }
}

fn singleton(model: &Model<'_>, block: BlockId, out: &mut String) {
    let item = &model.blocks[block];
    let decl = &item.declaration;
    let row = row_type(model, block);
    let view = &item.view;
    let data = format!("self.state.data_{block}.get(self.flow)");
    let base = model.base(block);
    let (ty, read, params, write) = if let Some(set) = base {
        let id = &model.identities[set];
        let (params, stored) = if row == "()" {
            (format!("id: {id}"), "()")
        } else {
            (format!("id: {id}, row: {row}"), "row")
        };
        if row != "()" {
            let _ = writeln!(
                out,
                "    pub fn fields(&self) -> ::std::option::Option<{view}<'_>> {{ {data}.map(|(_, row)| {view} {{ _row: row }}) }}"
            );
        }
        (
            id.clone(),
            format!("{data}.map(|(id, _)| {id}(*id))"),
            params,
            format!("(id.0, {stored})"),
        )
    } else {
        (
            format!("{view}<'_>"),
            format!("{data}.map(|row| {view} {{ _row: row }})"),
            format!("row: {row}"),
            "row".into(),
        )
    };

    if model.exactly(block) {
        let _ = writeln!(
            out,
            "    pub fn get(&mut self) -> ::std::result::Result<{ty}, ::engine::Fault> {{\n        if {data}.is_none() {{\n            return __Err(self.flow.fault(::engine::Fault::new(::engine::FaultKind::MissingSingleton, {decl:?}, vec![])));\n        }}\n        {read}.ok_or_else(|| ::engine::Fault::new(::engine::FaultKind::MissingSingleton, {decl:?}, vec![]))\n    }}\n    pub fn try_get(&mut self) -> ::std::option::Option<{ty}> {{\n        if !self.flow.is_startup() {{\n            self.flow.fault(::engine::Fault::new(::engine::FaultKind::StartupOnly, {decl:?}, vec![]));\n            return __None;\n        }}\n        {read}\n    }}"
        );
    } else {
        let _ = writeln!(
            out,
            "    pub fn get(&self) -> ::std::option::Option<{ty}> {{ {read} }}"
        );
    }

    let _ = writeln!(out, "    pub fn set(&mut self, {params}) {{");
    if base.is_some() {
        let _ = writeln!(out, "        let previous = {data}.map(|(id, _)| *id);");
    }
    let _ = writeln!(
        out,
        "        self.state.data_{block}.put(self.flow, __Some({write}));"
    );
    if let Some(base) = base {
        let _ = writeln!(
            out,
            "        if let __Some(previous) = previous.filter(|previous| *previous != id.0) {{ self.state.refresh_{base}(self.flow, previous); }}\n        self.state.refresh_{base}(self.flow, id.0);"
        );
    }
    if base.is_none() || model.exactly(block) {
        let previous = if base.is_some() { ", __None" } else { "" };
        let _ = writeln!(
            out,
            "        self.state.refresh_{block}(self.flow{previous});"
        );
    }
    out.push_str("    }\n");
    if !model.exactly(block) {
        out.push_str("    pub fn clear(&mut self) {\n");
        if base.is_some() {
            let _ = writeln!(out, "        let previous = {data}.map(|(id, _)| *id);");
        }
        let _ = writeln!(
            out,
            "        self.state.data_{block}.put(self.flow, __None);"
        );
        if let Some(base) = base {
            let _ = writeln!(
                out,
                "        if let __Some(previous) = previous {{ self.state.refresh_{base}(self.flow, previous); }}"
            );
        } else {
            let _ = writeln!(out, "        self.state.refresh_{block}(self.flow);");
        }
        out.push_str("    }\n");
    }
}

fn lookups(model: &Model<'_>, block: BlockId, out: &mut String) {
    let Some(base) = model.base(block) else {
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

    let stages = model.sub_blocks(base).filter(|&stage| {
        stage_block(model, stage)
            && if model.stored(base) {
                block == base
            } else {
                let mut parent = stage;
                while let Some((next, ..)) = model.variant(parent) {
                    parent = next;
                }
                parent == block
            }
    });
    let mut scopes = vec![(block, String::new())];
    for stage in stages {
        if let Location::Subset(i) = model.blocks[stage].at {
            let qualifier = snake(&model.schema.subsets[i].qualifier);
            let method = names.claim(&qualifier);
            let _ = writeln!(
                out,
                "    pub fn {method}(&self) -> impl ::std::iter::Iterator<Item = {identity}> + '_ {{ self.state.relations.members(self.flow, {stage}).map({identity}) }}"
            );
            scopes.push((stage, format!("{qualifier}_")));
        }
    }
    for (scope, prefix) in scopes {
        let item = &model.blocks[scope];
        for (key, index) in item.uniques.iter().zip(&item.lookup_ids) {
            let Some(fields) = key
                .fields
                .iter()
                .map(|name| {
                    model
                        .key_field(scope, name)
                        .map(|(owner, index)| &model.blocks[owner].fields[index])
                })
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let (parameters, parts) = lookup_key(model, &fields);
            let name = names.claim(&format!(
                "find_{prefix}by_{}",
                fields
                    .iter()
                    .map(|field| bare(&field.name))
                    .collect::<Vec<_>>()
                    .join("_and_")
            ));
            let description = format!("{}: unique {}", item.declaration, key.fields.join(" and "));
            let _ = writeln!(
                out,
                "    /// Records a fault if the key is ambiguous during this flow.\n    pub fn {name}(&mut self, {parameters}) -> ::std::option::Option<{identity}> {{\n        self.state.relations.find(self.flow, {index}, __None, vec![{parts}], {description:?})?.id().map({identity})\n    }}"
            );
        }
    }
}

pub(crate) fn lookup_key(
    model: &Model<'_>,
    fields: &[&crate::model::MemberField<'_>],
) -> (String, String) {
    let mut names = Names::default();
    let mut parameters = Vec::new();
    let mut parts = Vec::new();
    for field in fields {
        let name = names.claim(bare(&field.name));
        let ty = field.stage.map_or(field.value.as_str(), |stage| {
            model.stages[stage].kind.name.as_str()
        });
        parameters.push(format!("{name}: &{ty}"));
        parts.push(format!("::engine::KeyPart::new({name})"));
    }
    (parameters.join(", "), parts.join(", "))
}
