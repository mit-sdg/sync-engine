//! Projects collection accessors through rows, stages, and pair fields.

use std::fmt::Write;

use spec::{schema::Type, written::Collection};

use crate::{
    access::lookup_key,
    classifications::Kind,
    model::{BlockId, Location, Model, bare},
    names::{Names, snake},
    render::row_type,
};

pub(crate) struct Access<'a> {
    block: BlockId,
    field: usize,
    name: String,
    method: String,
    coordinates: Vec<(String, String)>,
    root: BlockId,
    element: String,
    element_type: &'a Type,
    collection: &'a Collection,
}

pub(crate) fn names<'a>(model: &mut Model<'a>, kinds: &[Kind<'_>]) -> Vec<Access<'a>> {
    let mut result = Vec::new();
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
            let name = model.names.claim(&format!(
                "{}{}Collection",
                item.owner,
                capitalize(bare(&member.name))
            ));
            let method =
                model
                    .tx_names
                    .claim(&format!("{}_{}", snake(&item.owner), bare(&member.name)));
            let mut root = block;
            let mut coordinates = vec![];
            loop {
                if model.stored(root) {
                    break;
                }
                if let Some((parent, ..)) = model.variant(root) {
                    root = parent;
                } else if let Location::Pair { block, element, .. } = model.blocks[root].at {
                    coordinates.push((format!("element_{root}"), model.atom(element, kinds)));
                    root = block;
                } else {
                    break;
                }
            }
            if let Some(set) = model.base(root).filter(|_| !model.singleton_subset(root)) {
                coordinates.push(("id".into(), model.identities[set].clone()));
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
                collection,
            });
        }
    }
    result
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars)
        .collect()
}

impl Access<'_> {
    pub fn factory(&self, out: &mut String) {
        let name = &self.name;
        let method = &self.method;
        let params = self
            .coordinates
            .iter()
            .map(|(name, ty)| format!(", {name}: {ty}"))
            .collect::<String>();
        let values = self
            .coordinates
            .iter()
            .map(|(name, _)| format!(", {name}"))
            .collect::<String>();
        let _ = writeln!(
            out,
            "    pub fn {method}(&mut self{params}) -> {name}<'_, 'store> {{ {name} {{ state: self.state, flow: self.flow{values} }} }}"
        );
    }

    pub fn render(&self, model: &Model<'_>, out: &mut String) {
        let name = &self.name;
        let field = &model.blocks[self.block].fields[self.field];
        let ty = &field.ty;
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
            "pub struct {name}<'a, 'store> {{\n    state: &'a State,\n    flow: &'a mut ::engine::Flow<'store>,"
        );
        for (name, ty) in &self.coordinates {
            let _ = writeln!(out, "    {name}: {ty},");
        }
        let _ = writeln!(out, "}}\nimpl {name}<'_, '_> {{");
        let scoped = field
            .pair
            .is_some_and(|pair| !model.blocks[pair].uniques.is_empty());
        self.read(model, out, ty, scoped);
        self.change(model, out, ty);
        match (self.collection, field.pair) {
            (Collection::Seq, _) => {
                let _ = writeln!(
                    out,
                    "    pub fn append(&mut self, element: {element}) -> bool {{ self.change(|seq| seq.append(element)).is_some() }}\n    pub fn move_before(&mut self, position: usize, before: usize) -> bool {{ self.change(|seq| seq.move_before(position, before)).unwrap_or(false) }}\n    pub fn remove(&mut self, position: usize) -> ::std::option::Option<{element}> {{ self.change(|seq| seq.remove(position)).flatten() }}\n    pub fn iter(&self) -> impl ::std::iter::Iterator<Item = &{element}> {{ self.collection().into_iter().flat_map(|seq| seq.iter()) }}"
                );
            }
            (Collection::Set, None) => {
                let _ = writeln!(
                    out,
                    "    pub fn add(&mut self, element: {element}) -> bool {{ self.change(|set| set.insert(element)).unwrap_or(false) }}\n    pub fn remove(&mut self, element: {argument}) -> bool {{ self.change(|set| set.remove({borrowed})).unwrap_or(false) }}\n    pub fn contains(&self, element: {argument}) -> bool {{ self.collection().is_some_and(|set| set.contains({borrowed})) }}\n    pub fn iter(&self) -> impl ::std::iter::Iterator<Item = &{element}> {{ self.collection().into_iter().flat_map(|set| set.iter()) }}"
                );
            }
            (Collection::Set, Some(pair)) => {
                let item = &model.blocks[pair];
                let row = &item.row;
                let view = &item.view;
                let _ = writeln!(
                    out,
                    "    pub fn set(&mut self, element: {element}, row: {row}) -> bool {{ self.change(|pairs| pairs.set(element, row)).is_some() }}\n    pub fn remove(&mut self, element: {argument}) -> bool {{ self.change(|pairs| pairs.remove({borrowed})).flatten().is_some() }}\n    pub fn get(&self, element: {argument}) -> ::std::option::Option<{view}<'_>> {{ self.collection()?.get({borrowed}).map(|row| {view} {{ _row: row }}) }}\n    pub fn iter(&self) -> impl ::std::iter::Iterator<Item = (&{element}, {view}<'_>)> {{ self.collection().into_iter().flat_map(|pairs| pairs.iter()).map(|(element, row)| (element, {view} {{ _row: row }})) }}"
                );
                let mut names = Names::default();
                for (key, index) in item.uniques.iter().zip(&item.lookup_ids) {
                    let Some(fields) = key
                        .fields
                        .iter()
                        .map(|name| {
                            model
                                .key_field(pair, name)
                                .map(|(owner, index)| &model.blocks[owner].fields[index])
                        })
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    let (parameters, parts) = lookup_key(model, &fields);
                    let name = names.claim(&format!(
                        "find_by_{}",
                        fields
                            .iter()
                            .map(|field| bare(&field.name))
                            .collect::<Vec<_>>()
                            .join("_and_")
                    ));
                    let description =
                        format!("{}: unique {}", item.declaration, key.fields.join(" and "));
                    let _ = writeln!(
                        out,
                        "    /// Records a fault if the key is ambiguous during this flow.\n    pub fn {name}(&mut self, {parameters}) -> ::std::option::Option<{element}> {{\n        let (_collection, _owner) = self.project()?;\n        let position = self.state.relations.find(self.flow, {index}, __Some(_owner), vec![{parts}], {description:?})?.position()?;\n        self.collection()?.element(position).cloned()\n    }}"
                    );
                }
            }
        }
        out.push_str("}\n\n");
    }

    fn read(&self, model: &Model<'_>, out: &mut String, ty: &str, scoped: bool) {
        let root = self.root;
        let data = if model.singleton_subset(root) {
            format!("let (_id, row) = self.state.data_{root}.get(self.flow)?;")
        } else if matches!(model.blocks[root].at, Location::Singleton(_)) {
            format!("let row = self.state.data_{root}.get(self.flow)?;")
        } else {
            let fill = if matches!(model.blocks[root].at, Location::Set(_)) {
                ".as_ref()?"
            } else {
                ""
            };
            format!("let row = self.state.data_{root}.get(self.flow, self.id.0)?{fill};")
        };
        let method = if scoped { "project" } else { "collection" };
        let result = if scoped {
            format!("(&{ty}, ::engine::Subject)")
        } else {
            format!("&{ty}")
        };
        let _ = writeln!(
            out,
            "    fn {method}(&self) -> ::std::option::Option<{result}> {{\n        {data}"
        );
        if scoped {
            let subject = if model.singleton_subset(root) {
                format!("row({}, *_id)", model.base(root).unwrap_or(root))
            } else if model.base(root).is_some() {
                format!("row({}, self.id.0)", model.base(root).unwrap_or(root))
            } else {
                format!("singleton({root})")
            };
            let mutable = if self
                .coordinates
                .iter()
                .any(|(name, _)| name.starts_with("element_"))
            {
                "mut "
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "        let {mutable}subject = ::engine::Subject::{subject};"
            );
        }
        let value = Projection {
            model,
            root,
            out,
            write: false,
            subject: scoped,
        }
        .field(self.block, self.field);
        if scoped {
            let _ = writeln!(
                out,
                "        __Some(({value}, subject))\n    }}\n    fn collection(&self) -> ::std::option::Option<&{ty}> {{ self.project().map(|(collection, _)| collection) }}"
            );
        } else {
            let _ = writeln!(out, "        __Some({value})\n    }}");
        }
    }

    fn change(&self, model: &Model<'_>, out: &mut String, ty: &str) {
        let root = self.root;
        let singleton_subset = model.singleton_subset(root);
        let singleton = matches!(model.blocks[root].at, Location::Singleton(_));
        let set = matches!(model.blocks[root].at, Location::Set(_));
        let root_type = row_type(model, root);
        let data = if singleton_subset {
            format!("let (id, mut row) = self.state.data_{root}.get(self.flow).cloned()?;")
        } else if singleton {
            format!("let mut row = self.state.data_{root}.get(self.flow).cloned()?;")
        } else {
            let fill = if set { ".as_ref()?" } else { "" };
            format!(
                "let mut row: {root_type} = self.state.data_{root}.get(self.flow, self.id.0)?{fill}.clone();"
            )
        };
        let _ = writeln!(
            out,
            "    fn change<__Output>(&mut self, edit: impl ::std::ops::FnOnce(&mut {ty}) -> __Output) -> ::std::option::Option<__Output> {{\n        {data}"
        );
        let value = Projection {
            model,
            root,
            out,
            write: true,
            subject: false,
        }
        .field(self.block, self.field);
        let _ = writeln!(out, "        let result = edit({value});");
        if let Some(base) = model.base(root) {
            let (key, row, id) = if singleton_subset {
                ("", "(id, row)", "id")
            } else if set {
                ("self.id.0, ", "__Some(row)", "self.id.0")
            } else {
                ("self.id.0, ", "row", "self.id.0")
            };
            let _ = writeln!(
                out,
                "        self.state.data_{root}.put(self.flow, {key}__Some({row}));\n        self.state.refresh_{base}(self.flow, {id});"
            );
        } else {
            let _ = writeln!(
                out,
                "        self.state.data_{root}.put(self.flow, __Some(row));\n        self.state.refresh_{root}(self.flow);"
            );
        }
        out.push_str("        __Some(result)\n    }\n");
    }
}

struct Projection<'a, 'b> {
    model: &'a Model<'a>,
    root: BlockId,
    out: &'b mut String,
    write: bool,
    subject: bool,
}

impl Projection<'_, '_> {
    fn field(&mut self, block: BlockId, index: usize) -> String {
        let field = &self.model.blocks[block].fields[index].name;
        let borrow = if self.write { "&mut " } else { "&" };
        if block == self.root {
            return format!("{borrow}row.{field}");
        }
        if let Some((parent, index, variant)) = self.model.variant(block) {
            let value = self.field(parent, index);
            let field_model = &self.model.blocks[parent].fields[index];
            let ty = &field_model.value;
            let value = if field_model.ssf.optional {
                let method = if self.write { "as_mut" } else { "as_ref" };
                let _ = writeln!(self.out, "        let optional_{block} = {value};");
                format!("optional_{block}.{method}()?")
            } else {
                value
            };
            let failure = if field_model
                .stage
                .is_some_and(|stage| self.model.stages[stage].kind.variants.len() == 1)
            {
                ""
            } else {
                " else { return __None }"
            };
            let _ = writeln!(
                self.out,
                "        let {ty}::{variant} {{ {field}: field_{block}, .. }} = {value}{failure};"
            );
            return format!("field_{block}");
        }
        if let Location::Pair {
            block: parent,
            field: index,
            ..
        } = self.model.blocks[block].at
        {
            let value = self.field(parent, index);
            let get = if self.write { "get_mut" } else { "get" };
            let _ = writeln!(self.out, "        let pairs_{block} = {value};");
            if self.subject {
                let _ = writeln!(
                    self.out,
                    "        let position_{block} = pairs_{block}.position(&self.element_{block})?;\n        let element_{block} = pairs_{block}.element(position_{block})?;\n        subject = subject.pair({block}, position_{block}, element_{block});"
                );
            }
            let _ = writeln!(
                self.out,
                "        let pair_{block} = pairs_{block}.{get}(&self.element_{block})?;"
            );
            return format!("{borrow}pair_{block}.{field}");
        }
        String::from("()")
    }
}
