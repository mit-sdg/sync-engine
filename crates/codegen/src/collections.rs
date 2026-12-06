//! Generates access to a collection projected through a row, stage, or pair.

use std::fmt::Write;

use spec::{schema::Type, written::Collection};

use crate::{
    access::{lookup_key, method, view_init},
    classifications::Kind,
    facts::key_parts,
    model::{BlockId, Location, Model, bare},
    names::{Names, snake},
};

pub(crate) struct Access<'a> {
    block: BlockId,
    field: usize,
    name: String,
    method: String,
    coordinates: Vec<Coordinate>,
    root: BlockId,
    element: String,
    element_type: &'a Type,
    collection: Collection,
}

struct Coordinate {
    pair: Option<BlockId>,
    name: String,
    ty: String,
}

pub(crate) fn names<'a>(model: &mut Model<'a>, kinds: &[Kind<'_>]) -> Vec<Access<'a>> {
    let mut result = vec![];
    for (block, item) in model.blocks.iter().enumerate() {
        for (field, member) in item.fields.iter().enumerate() {
            let Type::Collection {
                collection,
                element,
                ..
            } = &member.ssf.ty
            else {
                continue;
            };
            let mut field_name = bare(&member.name).chars();
            let first = field_name
                .next()
                .into_iter()
                .flat_map(char::to_uppercase)
                .collect::<String>();
            let name = model.names.claim(&format!(
                "{}{first}{}Collection",
                item.owner,
                field_name.as_str()
            ));
            let method =
                model
                    .tx_names
                    .claim(&format!("{}_{}", snake(&item.owner), bare(&member.name)));
            let mut root = block;
            let mut coordinates = vec![];
            let mut names = Names::default();
            while !model.stored(root) {
                if let Some((parent, ..)) = model.variant(root) {
                    root = parent;
                } else if let Location::Pair {
                    block,
                    field,
                    element,
                } = model.blocks[root].at
                {
                    let field = bare(&model.blocks[block].fields[field].name);
                    coordinates.push(Coordinate {
                        pair: Some(root),
                        name: names.claim(&format!("key_for_{field}")),
                        ty: model.atom(element, kinds),
                    });
                    root = block;
                } else {
                    break;
                }
            }
            if let Some(set) = model.base(root).filter(|_| !model.singleton_subset(root)) {
                coordinates.push(Coordinate {
                    pair: None,
                    name: "id".into(),
                    ty: model.identities[set].clone(),
                });
            }
            coordinates.reverse();
            result.push(Access {
                block,
                field,
                name,
                method,
                coordinates,
                root,
                element: model.atom(element, kinds),
                element_type: element,
                collection: *collection,
            });
        }
    }
    result
}

impl Access<'_> {
    pub fn factory(&self, out: &mut String) {
        let name = &self.name;
        let params = self
            .coordinates
            .iter()
            .map(|coord| format!(", {}: {}", coord.name, coord.ty))
            .collect::<String>();
        let values = self
            .coordinates
            .iter()
            .map(|coord| format!(", {}", coord.name))
            .collect::<String>();
        method(
            out,
            &format!("{}(&mut self{params}) -> {name}<'_>", self.method),
            &format!("{name} {{ state: self.state, flow: self.flow{values} }}"),
        );
    }

    pub fn render(&self, model: &Model<'_>, out: &mut String) {
        let name = &self.name;
        let field = &model.blocks[self.block].fields[self.field];
        let option = model.option;
        let element = &self.element;
        let (argument, borrowed) = if matches!(
            self.element_type,
            Type::Member { .. } | Type::SubsetMember { .. }
        ) {
            (element.clone(), "&element")
        } else {
            (format!("&{element}"), "element")
        };
        let _ = writeln!(
            out,
            "pub struct {name}<'a> {{\n    state: &'a State,\n    flow: &'a mut engine::Flow,"
        );
        for coord in &self.coordinates {
            let _ = writeln!(out, "    {}: {},", coord.name, coord.ty);
        }
        let _ = writeln!(out, "}}\nimpl {name}<'_> {{");
        let scoped = field
            .pair
            .is_some_and(|pair| !model.blocks[pair].uniques.is_empty());
        self.read(model, out, &field.ty, scoped);
        self.change(model, out, &field.ty);
        match (self.collection, field.pair) {
            (Collection::Seq, _) => {
                method(
                    out,
                    &format!("append(&mut self, element: {element}) -> bool"),
                    "self.change(|seq| seq.append(element)).is_some()",
                );
                method(
                    out,
                    "move_before(&mut self, position: usize, before: usize) -> bool",
                    "self.change(|seq| seq.move_before(position, before)).unwrap_or(false)",
                );
                method(
                    out,
                    &format!("remove(&mut self, position: usize) -> {option}<{element}>"),
                    "self.change(|seq| seq.remove(position)).flatten()",
                );
                method(
                    out,
                    &format!("iter(&self) -> impl Iterator<Item = &{element}>"),
                    "self.collection().into_iter().flat_map(|seq| seq.iter())",
                );
            }
            (Collection::Set, None) => {
                method(
                    out,
                    &format!("add(&mut self, element: {element}) -> bool"),
                    "self.change(|set| set.insert(element)).unwrap_or(false)",
                );
                method(
                    out,
                    &format!("remove(&mut self, element: {argument}) -> bool"),
                    &format!("self.change(|set| set.remove({borrowed})).unwrap_or(false)"),
                );
                method(
                    out,
                    &format!("contains(&self, element: {argument}) -> bool"),
                    &format!("self.collection().is_some_and(|set| set.contains({borrowed}))"),
                );
                method(
                    out,
                    &format!("iter(&self) -> impl Iterator<Item = &{element}>"),
                    "self.collection().into_iter().flat_map(|set| set.iter())",
                );
            }
            (Collection::Set, Some(pair)) => {
                let item = &model.blocks[pair];
                let row = &item.row;
                let view = &item.view;
                let init = view_init(item);
                method(
                    out,
                    &format!("set(&mut self, element: {element}, row: {row}) -> bool"),
                    "self.change(|pairs| pairs.set(element, row)).is_some()",
                );
                method(
                    out,
                    &format!("remove(&mut self, element: {argument}) -> bool"),
                    &format!("self.change(|pairs| pairs.remove({borrowed})).flatten().is_some()"),
                );
                method(
                    out,
                    &format!("get(&self, element: {argument}) -> {option}<{view}<'_>>"),
                    &format!("self.collection()?.get({borrowed}).map(|row| {view} {{ {init} }})"),
                );
                method(
                    out,
                    &format!("iter(&self) -> impl Iterator<Item = (&{element}, {view}<'_>)>"),
                    &format!(
                        "self.collection().into_iter().flat_map(|pairs| pairs.iter()).map(|(element, row)| (element, {view} {{ {init} }}))"
                    ),
                );
                self.lookups(model, pair, out);
            }
        }
        out.push_str("}\n\n");
    }

    fn lookups(&self, model: &Model<'_>, pair: BlockId, out: &mut String) {
        let item = &model.blocks[pair];
        let element = &self.element;
        let option = model.option;
        let mut names = Names::default();
        for (unique, key) in item.uniques.iter().zip(&item.unique_keys) {
            let Some(fields) = model.unique_fields(pair, unique) else {
                continue;
            };
            let (params, parts, suffix) = lookup_key(model, &fields);
            let name = names.claim(&format!("find_by_{suffix}"));
            let parts = key_parts(&parts);
            let _ = writeln!(
                out,
                "    pub fn {name}(&mut self, {params}) -> {option}<{element}> {{"
            );
            let _ = writeln!(out, "        let parts = {parts};");
            out.push_str("        let (_, owner) = self.project()?;\n");
            let _ = writeln!(
                out,
                "        let position = self.state.relations.find_pair(self.flow, {key}, owner, parts)?;"
            );
            out.push_str("        self.collection()?.element(position).cloned()\n    }\n");
        }
    }

    fn read(&self, model: &Model<'_>, out: &mut String, ty: &str, scoped: bool) {
        let root = &model.blocks[self.root];
        let option = model.option;
        let name = if scoped { "project" } else { "collection" };
        let result = if scoped {
            format!("(&{ty}, engine::RowRef)")
        } else {
            format!("&{ty}")
        };
        let _ = writeln!(out, "    fn {name}(&self) -> {option}<{result}> {{");
        let id = self.id_arg();
        let pattern = if model.singleton_subset(self.root) {
            if scoped { "(member, row)" } else { "(_, row)" }
        } else {
            "row"
        };
        let _ = writeln!(
            out,
            "        let {pattern} = self.state.{}.get(self.flow{id})?;",
            root.method
        );
        if scoped {
            let address = if let Some(base) = model.base(self.root) {
                let member = if model.singleton_subset(self.root) {
                    "*member"
                } else {
                    "self.id.0"
                };
                format!("row({}, {member})", model.blocks[base].key)
            } else {
                format!("singleton({})", root.key)
            };
            let _ = writeln!(out, "        let owner = engine::RowRef::{address};");
        }
        let value = self.project(
            model,
            self.block,
            self.field,
            Projection::Read { scoped },
            out,
        );
        if scoped {
            let _ = writeln!(out, "        Some(({value}, owner))\n    }}");
            let _ = writeln!(
                out,
                "    fn collection(&self) -> {option}<&{ty}> {{ self.project().map(|(collection, _)| collection) }}"
            );
        } else {
            let _ = writeln!(out, "        Some({value})\n    }}");
        }
    }

    fn change(&self, model: &Model<'_>, out: &mut String, ty: &str) {
        let root = &model.blocks[self.root].method;
        let option = model.option;
        let id = if self.id_arg().is_empty() {
            ""
        } else {
            "self.id.0, "
        };
        let _ = writeln!(
            out,
            "    fn change<Output>(&mut self, edit: impl FnOnce(&mut {ty}) -> Output) -> {option}<Output> {{"
        );
        let _ = writeln!(
            out,
            "        self.state.{root}.tx(self.flow).change({id}|row| {{"
        );
        let value = self.project(model, self.block, self.field, Projection::Write, out);
        let _ = writeln!(out, "            Some(edit({value}))\n        }})\n    }}");
    }

    fn id_arg(&self) -> &str {
        if self.coordinates.iter().any(|coord| coord.pair.is_none()) {
            ", self.id.0"
        } else {
            ""
        }
    }

    fn project(
        &self,
        model: &Model<'_>,
        block: BlockId,
        index: usize,
        mode: Projection,
        out: &mut String,
    ) -> String {
        let field = &model.blocks[block].fields[index].name;
        let (indent, borrow, get, optional) = match mode {
            Projection::Read { .. } => ("        ", "&", "get", "as_ref"),
            Projection::Write => ("            ", "&mut ", "get_mut", "as_mut"),
        };
        if block == self.root {
            return format!("{borrow}row.{field}");
        }
        if let Some((parent, index, variant)) = model.variant(block) {
            let value = self.project(model, parent, index, mode, out);
            let owner = &model.blocks[parent].fields[index];
            let ty = &owner.value;
            let value = if owner.ssf.optional {
                format!(
                    "{}.{optional}()?",
                    value.strip_prefix(borrow).unwrap_or(&value)
                )
            } else {
                value
            };
            let failure = if owner
                .stage
                .is_some_and(|stage| model.stages[stage].kind.variants.len() == 1)
            {
                ""
            } else {
                " else { return None }"
            };
            let _ = writeln!(
                out,
                "{indent}let {ty}::{variant} {{ {field}: collection, .. }} = {value}{failure};"
            );
            return "collection".into();
        }
        if let Location::Pair {
            block: parent,
            field: index,
            ..
        } = model.blocks[block].at
        {
            let value = self.project(model, parent, index, mode, out);
            let Some(coord) = self
                .coordinates
                .iter()
                .find(|coord| coord.pair == Some(block))
            else {
                return String::new();
            };
            let name = &coord.name;
            let value = value.strip_prefix(borrow).unwrap_or(&value);
            if let Projection::Read { scoped: true } = mode {
                let key = &model.blocks[block].key;
                let _ = writeln!(
                    out,
                    "{indent}let (pair, owner) = {value}.locate(&self.{name}, owner, {key})?;"
                );
            } else {
                let _ = writeln!(out, "{indent}let pair = {value}.{get}(&self.{name})?;");
            }
            return format!("{borrow}pair.{field}");
        }
        String::new()
    }
}

#[derive(Clone, Copy)]
enum Projection {
    Read { scoped: bool },
    Write,
}
