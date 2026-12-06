//! Generates access to a collection projected through a row, stage, or pair.

use std::fmt::Write;

use spec::{
    schema::{SingletonCount, Type},
    written::Collection,
};

use crate::{
    access::lookup_key,
    classifications::Kind,
    facts::key_parts,
    format::{chain, function, indent, method},
    model::{BlockId, BlockKind, Model, OPTION, bare},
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
            let name =
                model
                    .names
                    .claim(&format!("{}{first}{}Tx", item.owner, field_name.as_str()));
            let method =
                model
                    .tx_names
                    .claim(&format!("{}_{}", snake(&item.owner), bare(&member.name)));
            let root = model.root(block);
            let mut coordinates = vec![];
            let mut names = Names::default();
            let mut parent = block;
            while parent != root {
                match model.blocks[parent].kind {
                    BlockKind::Stage { owner, .. } => parent = owner,
                    BlockKind::Pair {
                        owner,
                        field,
                        element,
                    } => {
                        let field = bare(&model.blocks[owner].fields[field].name);
                        coordinates.push(Coordinate {
                            pair: Some(parent),
                            name: names.claim(&format!("key_for_{field}")),
                            ty: model.atom(element, kinds),
                        });
                        parent = owner;
                    }
                    _ => break,
                }
            }
            let parent = &model.blocks[root];
            if let Some(set) = parent
                .base
                .filter(|_| !matches!(parent.kind, BlockKind::SingletonSubset(_)))
            {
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
    pub fn factory(&self, model: &Model<'_>, out: &mut String) {
        let name = &self.name;
        let params = self
            .coordinates
            .iter()
            .map(|coord| format!(", {}: {}", coord.name, coord.ty))
            .collect::<String>();
        let root = &model.blocks[self.root];
        let mut body = String::new();
        if root.kind.count() == Some(&SingletonCount::Exactly) {
            let _ = writeln!(
                body,
                "let _ = self.state.{}.tx(self.flow).get();",
                root.method
            );
        }
        let _ = writeln!(
            body,
            "{name} {{\n    state: self.state,\n    flow: self.flow,"
        );
        for coord in &self.coordinates {
            let _ = writeln!(body, "    {},", coord.name);
        }
        body.push('}');
        method(
            out,
            &format!("{}(&mut self{params}) -> {name}<'_>", self.method),
            &body,
        );
    }

    pub fn render(&self, model: &Model<'_>, edit_result: &str, out: &mut String) {
        let name = &self.name;
        let field = &model.blocks[self.block].fields[self.field];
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
        self.read(model, out, &field.value);
        self.change(model, out, &field.value, edit_result);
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
                    &format!("remove(&mut self, position: usize) -> {OPTION}<{element}>"),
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
                    &chain(
                        "self",
                        &[
                            &format!(".change(|set| set.remove({borrowed}))"),
                            ".unwrap_or(false)",
                        ],
                    ),
                );
                method(
                    out,
                    &format!("contains(&self, element: {argument}) -> bool"),
                    &chain(
                        "self",
                        &[
                            ".collection()",
                            &format!(".is_some_and(|set| set.contains({borrowed}))"),
                        ],
                    ),
                );
                method(
                    out,
                    &format!("iter(&self) -> impl Iterator<Item = &{element}>"),
                    "self.collection().into_iter().flat_map(|set| set.iter())",
                );
            }
            (Collection::Set, Some(pair)) => {
                let item = &model.blocks[pair];
                let row = item.row_type();
                let view = &item.view;
                let (param, value) = if row == "()" {
                    (String::new(), "()")
                } else {
                    (format!(", row: {row}"), "row")
                };
                let (ty, map): (String, String) = if row == "()" {
                    ("()".into(), ".copied()".into())
                } else {
                    (format!("{view}<'_>"), format!(".map({view})"))
                };
                method(
                    out,
                    &format!("set(&mut self, element: {element}{param}) -> bool"),
                    &format!(
                        "self.change(|pairs| pairs.set(element, {value}).is_none())\n    .unwrap_or(false)"
                    ),
                );
                method(
                    out,
                    &format!("remove(&mut self, element: {argument}) -> bool"),
                    &chain(
                        "self",
                        &[
                            &format!(".change(|pairs| pairs.remove({borrowed}))"),
                            ".flatten()",
                            ".is_some()",
                        ],
                    ),
                );
                method(
                    out,
                    &format!("get(&self, element: {argument}) -> {OPTION}<{ty}>"),
                    &chain(
                        "self",
                        &[".collection()?", &format!(".get({borrowed})"), &map],
                    ),
                );
                let map = if row == "()" {
                    ".map(|(element, ())| (element, ()))".into()
                } else {
                    format!(".map(|(element, row)| (element, {view}(row)))")
                };
                method(
                    out,
                    &format!("iter(&self) -> impl Iterator<Item = (&{element}, {ty})>"),
                    &chain(
                        "self",
                        &[
                            ".collection()",
                            ".into_iter()",
                            ".flat_map(|pairs| pairs.iter())",
                            &map,
                        ],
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
        let root = &model.blocks[self.root];
        let mut names = Names::default();
        for (unique, key) in item.uniques.iter().zip(&item.unique_keys) {
            let Some(fields) = model.unique_fields(pair, unique) else {
                continue;
            };
            let (params, parts, suffix) = lookup_key(model, &fields);
            let name = names.claim(&format!("find_by_{suffix}"));
            let mut body = format!("let parts = {};\n", key_parts(&parts));
            if let Some(base) = root.base {
                let member = if matches!(root.kind, BlockKind::SingletonSubset(_)) {
                    let _ = writeln!(
                        body,
                        "let (member, _) = self.state.{}.get(self.flow)?;",
                        root.method
                    );
                    "*member"
                } else {
                    "self.id.0"
                };
                let _ = writeln!(
                    body,
                    "let owner = engine::RowRef::row({}, {member});",
                    model.blocks[base].key
                );
            } else {
                let _ = writeln!(body, "let owner = engine::RowRef::singleton({});", root.key);
            }
            for coord in &self.coordinates {
                if let Some(pair) = coord.pair {
                    let key = &model.blocks[pair].key;
                    let name = &coord.name;
                    let _ = writeln!(
                        body,
                        "let owner = owner.pair({key}, engine::KeyPart::new(&self.{name}));"
                    );
                }
            }
            body.push_str(&chain(
                "self.state.relations",
                &[&format!(".find_pair(self.flow, {key}, owner, parts)")],
            ));
            method(
                out,
                &format!("{name}(&mut self, {params}) -> {OPTION}<{element}>"),
                &body,
            );
        }
    }

    fn read(&self, model: &Model<'_>, out: &mut String, ty: &str) {
        let root = &model.blocks[self.root];
        let id = self.id_arg();
        let pattern = if matches!(root.kind, BlockKind::SingletonSubset(_)) {
            "(_, row)"
        } else {
            "row"
        };
        let name = &root.method;
        let mut body = format!("let {pattern} = self.state.{name}.get(self.flow{id})?;\n");
        let value = self.project(model, self.block, self.field, Projection::Read, &mut body);
        let _ = writeln!(body, "Some({value})");
        let mut source = String::new();
        function(
            &mut source,
            &format!("fn collection(&self) -> {OPTION}<&{ty}>"),
            &body,
        );
        indent(out, &source);
    }

    fn change(&self, model: &Model<'_>, out: &mut String, ty: &str, edit_result: &str) {
        let root = &model.blocks[self.root];
        let (id, member) = if self.id_arg().is_empty() {
            ("", "None")
        } else {
            ("self.id.0, ", "Some(self.id.0)")
        };
        let _ = writeln!(
            out,
            "    fn change<{edit_result}>(\n        &mut self,\n        edit: impl FnOnce(&mut {ty}) -> {edit_result},\n    ) -> {OPTION}<{edit_result}> {{"
        );
        let _ = writeln!(
            out,
            "        let result = self.state.{}.tx(self.flow).change({id}|row| {{",
            root.method
        );
        let value = self.project(model, self.block, self.field, Projection::Write, out);
        let _ = writeln!(
            out,
            "            Some(edit({value}))\n        }});\n        if result.is_none() {{\n            self.flow.missing_member({}, {member});\n        }}\n        result\n    }}",
            root.key
        );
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
        let member = &model.blocks[block].fields[index];
        let field = &member.name;
        let (indent, borrow, get, optional) = match mode {
            Projection::Read => ("", "&", "get", "as_ref"),
            Projection::Write => ("            ", "&mut ", "get_mut", "as_mut"),
        };
        let value = match model.blocks[block].kind {
            BlockKind::Stage {
                owner,
                field: index,
                variant,
            } => {
                let value = self.project(model, owner, index, mode, out);
                let classification = &model.blocks[owner].fields[index];
                let ty = &classification.value;
                let _ = write!(
                    out,
                    "{indent}let {ty}::{variant} {{ {field}, .. }} = {value}"
                );
                if classification
                    .stage
                    .is_some_and(|stage| model.stages[stage].kind.variants.len() > 1)
                {
                    let _ = write!(out, " else {{\n{indent}    return None;\n{indent}}}");
                }
                out.push_str(";\n");
                field.clone()
            }
            BlockKind::Pair {
                owner,
                field: index,
                ..
            } => {
                let value = self.project(model, owner, index, mode, out);
                let Some(coord) = self
                    .coordinates
                    .iter()
                    .find(|coord| coord.pair == Some(block))
                else {
                    return String::new();
                };
                let name = &coord.name;
                let value = value.strip_prefix(borrow).unwrap_or(&value);
                let _ = writeln!(out, "{indent}let pair = {value}.{get}(&self.{name})?;");
                format!("{borrow}pair.{field}")
            }
            _ => format!("{borrow}row.{field}"),
        };
        if member.ssf.optional {
            format!(
                "{}.{optional}()?",
                value.strip_prefix(borrow).unwrap_or(&value)
            )
        } else {
            value
        }
    }
}

#[derive(Clone, Copy)]
enum Projection {
    Read,
    Write,
}
