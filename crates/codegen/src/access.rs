//! Generates typed access to state blocks and their read views.

use std::fmt::Write;

use concept::{
    schema::{SingletonCount, Type},
    written::Collection,
};

use crate::{
    collections, facts, identity_lookups,
    model::{BlockId, BlockKind, Model, OPTION, Storage, bare, field_setter},
    names::{Names, snake},
    state,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Write,
    Read,
}

impl Mode {
    const ALL: [Self; 2] = [Self::Write, Self::Read];

    pub(crate) fn suffix(self) -> &'static str {
        match self {
            Self::Write => "Tx",
            Self::Read => "Read",
        }
    }

    pub(crate) fn receiver(self) -> &'static str {
        match self {
            Self::Write => "&mut self",
            Self::Read => "&self",
        }
    }
}

pub(crate) fn render(model: &mut Model<'_>, kinds: &[crate::classifications::Kind<'_>]) -> String {
    let mut out = String::new();
    let locals = state::locals(model);
    let collectors = facts::render(model, &locals, &mut out);
    state::render(model, &locals, &collectors, &mut out);
    let collections = collections::accessors(model, kinds);
    let read_names: Vec<_> = model
        .blocks
        .iter()
        .map(|block| {
            block
                .access
                .as_ref()
                .map(|access| model.names.claim(&format!("{}Read", access.stem)))
        })
        .collect();
    for mode in Mode::ALL {
        let (tx, borrow, engine_method, slots) = match mode {
            Mode::Write => ("Tx", "&'a mut", "tx", "'static"),
            Mode::Read => ("ReadTx", "&'a", "read", "'a"),
        };
        if mode == Mode::Read {
            out.push_str("/// Read-only access to the concept's state.\n");
        }
        let _ = writeln!(out, "pub struct {tx}<'a> {{");
        if read_names.iter().any(Option::is_some) {
            out.push_str("state: &'a State,\n");
        }
        let _ = writeln!(
            out,
            "flow: {borrow} engine::Flow<{slots}>,\n}}\n\nimpl {tx}<'_> {{"
        );
        method(&mut out, "now(&self) -> engine::Time", "self.flow.now()");
        if mode == Mode::Write {
            method(
                &mut out,
                "record_fault(&self, fault: engine::Fault)",
                "self.flow.record_fault(fault)",
            );
            method(&mut out, "random(&mut self) -> u64", "self.flow.random()");
            method(
                &mut out,
                "entropy<const N: usize>(&mut self) -> [u8; N]",
                "self.flow.entropy()",
            );
        }
        for (block, read) in model.blocks.iter().zip(&read_names) {
            let (Some(access), Some(read)) = (&block.access, read) else {
                continue;
            };
            let name = &access.method;
            let wrapper = if mode == Mode::Write {
                &access.ty
            } else {
                read
            };
            method(
                &mut out,
                &format!("{name}({}) -> {wrapper}<'_>", mode.receiver()),
                &format!("{wrapper}(self.state.{name}.{engine_method}(self.flow))"),
            );
        }
        for field in &collections {
            field.factory(model, mode, &mut out);
        }
        out.push_str("}\n\n");
    }

    for (id, block) in model.blocks.iter().enumerate() {
        let row = block.row_type();
        if let Some(view_name) = &block.view {
            view(model, id, view_name, &mut out);
            if matches!(block.kind, BlockKind::Pair { .. }) {
                let _ = writeln!(
                    out,
                    "impl engine::PairRow for {row} {{\ntype View<'a> = {view_name}<'a>;\nfn view(&self) -> Self::View<'_> {{ {view_name}(self) }}\n}}\n"
                );
            }
        }
        let (Some(storage), Some(access), Some(read)) =
            (block.kind.storage(), &block.access, &read_names[id])
        else {
            continue;
        };
        for (mode, wrapper) in [(Mode::Write, &access.ty), (Mode::Read, read)] {
            let engine_tx = storage.name();
            let suffix = mode.suffix();
            let _ = writeln!(
                out,
                "pub struct {wrapper}<'a>(engine::{engine_tx}{suffix}<'a, {row}>);\n\nimpl {wrapper}<'_> {{"
            );
            if matches!(storage, Storage::Table) {
                table(model, id, mode, &mut out);
            } else {
                singleton(model, id, mode, &mut out);
            }
            lookups(model, id, mode, &mut out);
            out.push_str("}\n\n");
        }
    }
    for field in &collections {
        for mode in Mode::ALL {
            field.lookups(model, mode, &mut out);
        }
    }
    out
}

fn view(model: &Model<'_>, id: BlockId, view: &str, out: &mut String) {
    let block = &model.blocks[id];
    let row = block.row_type();
    let identity = match block.kind {
        BlockKind::OwnedSet(_) => block.base.map(|base| &model.identities[base]),
        _ => None,
    };
    let row_field = member_view_row(block);
    let row_access = if let Some(identity) = identity {
        let _ = writeln!(
            out,
            "#[derive(Clone, Copy)]\npub struct {view}<'a> {{ id: {identity}, {row_field}: &'a {row} }}\n"
        );
        row_field
    } else {
        let _ = writeln!(
            out,
            "#[derive(Clone, Copy)]\npub struct {view}<'a>(&'a {row});\n"
        );
        "0"
    };
    let lifetime = if block.fields.is_empty() { "'_" } else { "'a" };
    let generics = if block.fields.is_empty() { "" } else { "<'a>" };
    let _ = writeln!(out, "impl{generics} {view}<{lifetime}> {{");
    let mut names = Names::default();
    if let Some(identity) = identity {
        names.claim("id");
        method(out, &format!("id(&self) -> {identity}"), "self.id");
    }
    for field in &block.fields {
        let name = &field.name;
        let getter = if identity.is_some() {
            names.claim(&snake(&field.ssf.name))
        } else {
            name.clone()
        };
        method(
            out,
            &format!("{getter}(&self) -> &'a {}", field.ty),
            &format!("&self.{row_access}.{name}"),
        );
    }
    out.push_str("}\n\n");
}

fn member_view_row(block: &crate::model::Block<'_>) -> &'static str {
    if block.fields.is_empty() {
        "_row"
    } else {
        "row"
    }
}

fn ordered_table(kind: BlockKind<'_>) -> bool {
    matches!(
        kind,
        BlockKind::OwnedSet(Collection::Seq)
            | BlockKind::ParameterSet(Collection::Seq)
            | BlockKind::Subset(Collection::Seq)
    )
}

fn table(model: &Model<'_>, id: BlockId, mode: Mode, out: &mut String) {
    let block = &model.blocks[id];
    let Some(base) = block.base else { return };
    let identity = &model.identities[base];
    let ordered = ordered_table(block.kind);
    if mode == Mode::Write {
        table_insert(
            out,
            block.kind,
            block.row.as_deref(),
            identity,
            base == id,
            ordered,
        );
    }
    if let Some(view) = &block.view {
        let map = if matches!(block.kind, BlockKind::OwnedSet(_)) {
            let field = member_view_row(block);
            format!("|{field}| {view} {{ id, {field} }}")
        } else {
            view.clone()
        };
        method(
            out,
            &format!("get(&self, id: {identity}) -> {OPTION}<{view}<'_>>"),
            &format!("self.0.get(id.0).map({map})"),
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
    if mode == Mode::Read {
        if ordered {
            method(
                out,
                &format!(
                    "in_order(&self, ids: impl IntoIterator<Item = {identity}>) -> Vec<{identity}>"
                ),
                &format!(
                    "self.0.in_order(ids.into_iter().map(|id| id.0)).map({identity}).collect()"
                ),
            );
        }
        return;
    }
    if ordered {
        must_use(
            out,
            &format!("move_before(&mut self, id: {identity}, before: {identity}) -> bool"),
            "self.0.move_before(id.0, before.0)",
        );
    }
    must_use(
        out,
        &format!("remove(&mut self, id: {identity}) -> bool"),
        "self.0.remove(id.0)",
    );
    for field in &block.fields {
        let name = &field.name;
        let write = if matches!(field.ssf.ty, Type::Collection { .. }) {
            format!("self.0.update(id.0, |row| row.{name} = value);")
        } else {
            format!(
                "self.0.assign(id.0, {:?}, value, |row, value| row.{name} = value);",
                field.ssf.name
            )
        };
        method(
            out,
            &format!(
                "{}(&mut self, id: {identity}, value: {})",
                field_setter(field),
                field.ty
            ),
            &write,
        );
    }
}

fn table_insert(
    out: &mut String,
    kind: BlockKind<'_>,
    row: Option<&str>,
    identity: &str,
    is_base: bool,
    ordered: bool,
) {
    if matches!(kind, BlockKind::OwnedSet(_)) {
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
        let verb = if is_base {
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
}

fn row_argument(row: Option<&str>) -> (String, &'static str) {
    row.map_or_else(
        || (String::new(), "()"),
        |row| (format!(", row: {row}"), "row"),
    )
}

fn singleton(model: &Model<'_>, id: BlockId, mode: Mode, out: &mut String) {
    let block = &model.blocks[id];
    let required = matches!(block.kind.storage(), Some(Storage::Required));
    let (ty, map, set, value) = if let Some(base) = block.base {
        let identity = &model.identities[base];
        if let Some(view) = &block.view {
            method(
                out,
                &format!("fields(&self) -> {OPTION}<{view}<'_>>"),
                &format!("self.0.get().map(|(_, row)| {view}(row))"),
            );
        }
        let (param, value) = row_argument(block.row.as_deref());
        (
            identity.clone(),
            format!(".map(|(id, _)| {identity}(*id))"),
            format!(", id: {identity}{param}"),
            format!("(id.0, {value})"),
        )
    } else if let Some(view) = &block.view {
        (
            format!("{view}<'_>"),
            format!(".map({view})"),
            format!(", row: {}", block.row_type()),
            "row".into(),
        )
    } else {
        ("()".into(), ".copied()".into(), String::new(), "()".into())
    };
    if block.base.is_some() && block.kind.count() == Some(&SingletonCount::Exactly) {
        method(out, "is_set(&self) -> bool", "self.0.get().is_some()");
        method(
            out,
            &format!("get(&self) -> {ty}"),
            &format!("{ty}(self.0.required_identity())"),
        );
    } else if required {
        let body = block
            .view
            .as_ref()
            .map_or("*self.0.get()".to_owned(), |view| {
                format!("{view}(self.0.get())")
            });
        method(out, &format!("get(&self) -> {ty}"), &body);
    } else {
        method(
            out,
            &format!("get(&self) -> {OPTION}<{ty}>"),
            &format!("self.0.get(){map}"),
        );
        if mode == Mode::Write && block.kind.count() != Some(&SingletonCount::Exactly) {
            method(out, "clear(&mut self)", "self.0.clear();");
        }
    }
    if mode == Mode::Write {
        method(
            out,
            &format!("set(&mut self{set})"),
            &format!("self.0.set({value});"),
        );
    }
}

fn lookups(model: &Model<'_>, block: BlockId, mode: Mode, out: &mut String) {
    let Some(base) = model.blocks[block].base else {
        return;
    };
    let identity = &model.identities[base];
    let mut names = Names::default();
    for name in [
        "get",
        "set",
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
    if mode == Mode::Read && ordered_table(model.blocks[block].kind) {
        names.claim("in_order");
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
            let body = format!(
                "self.0.find_parts({key}, {}).map({identity})",
                facts::key_parts(&parts)
            );
            method(
                out,
                &format!(
                    "{name}({}, {params}) -> {OPTION}<{identity}>",
                    mode.receiver()
                ),
                &body,
            );
        }
    }
    if matches!(model.blocks[block].kind.storage(), Some(Storage::Table)) {
        identity_lookups::render(model, block, identity, &mut names, out);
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
    let _ = writeln!(out, "pub fn {signature} {{\n{}\n}}", body.trim_end());
}

fn must_use(out: &mut String, signature: &str, body: &str) {
    out.push_str("#[must_use]\n");
    method(out, signature, body);
}
