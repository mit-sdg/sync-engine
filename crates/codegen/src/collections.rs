//! Generates projections through rows, stages, and pairs.

use std::fmt::Write;

use spec::schema::Type;

use crate::{
    access::{lookup_key, method},
    classifications::Kind,
    facts::key_parts,
    model::{BlockId, BlockKind, Model, OPTION, bare},
    names::snake,
};

pub(crate) struct Access {
    block: BlockId,
    field: usize,
    root: BlockId,
    method: String,
    pairs: Vec<(BlockId, String)>,
    lookups: Option<(BlockId, String, String)>,
}

pub(crate) fn accessors(model: &mut Model<'_>, kinds: &[Kind<'_>]) -> Vec<Access> {
    let mut result = vec![];
    for (block, item) in model.blocks.iter().enumerate() {
        for (field, member) in item.fields.iter().enumerate() {
            let Type::Collection { element, .. } = &member.ssf.ty else {
                continue;
            };
            let method =
                model
                    .tx_names
                    .claim(&format!("{}_{}", snake(&item.owner), bare(&member.name)));
            let root = model.root(block);
            let mut pairs = vec![];
            let mut parent = block;
            while parent != root {
                match model.blocks[parent].kind {
                    BlockKind::Stage { owner, .. } => parent = owner,
                    BlockKind::Pair { owner, element, .. } => {
                        pairs.push((parent, model.atom(element, kinds)));
                        parent = owner;
                    }
                    _ => break,
                }
            }
            pairs.reverse();
            let lookups = if let Some(pair) = member.pair
                && !model.blocks[pair].uniques.is_empty()
            {
                let element = model.atom(element, kinds);
                let name =
                    model
                        .names
                        .claim(&format!("{}{}PairsTx", item.owner, title(&member.ssf.name)));
                Some((pair, name, element))
            } else {
                None
            };
            result.push(Access {
                block,
                field,
                root,
                method,
                pairs,
                lookups,
            });
        }
    }
    result
}

impl Access {
    fn handle(&self, model: &Model<'_>, lifetime: &str) -> String {
        let row = model.blocks[self.root].row_type();
        let ty = &model.blocks[self.block].fields[self.field].value;
        let keys = self
            .pairs
            .iter()
            .map(|(_, ty)| format!("{ty},"))
            .collect::<String>();
        format!("engine::FieldTx<{lifetime}, {row}, {ty}, ({keys})>")
    }

    pub fn factory(&self, model: &Model<'_>, out: &mut String) {
        let root = &model.blocks[self.root];
        let Some(access) = &root.access else { return };
        let stored = format!("self.state.{}", access.method);
        let mut params = String::new();
        let source = match root.kind {
            BlockKind::Singleton(_) => format!("Single({stored})"),
            BlockKind::SingletonSubset(_) => format!("Subset({stored})"),
            _ => {
                let Some(base) = root.base else { return };
                let _ = write!(params, ", id: {}", model.identities[base]);
                format!("Table({stored}, id.0)")
            }
        };
        let mut ids = String::new();
        for (pair, ty) in &self.pairs {
            let _ = write!(params, ", __key_{pair}: {ty}");
            let _ = write!(ids, "__key_{pair},");
        }
        let keys = if ids.is_empty() {
            "_".into()
        } else {
            format!("({ids})")
        };
        let mut handle =
            format!("engine::FieldTx::new(self.flow, engine::RowSource::{source}, ({ids}),\n");
        for mode in [Projection::Read, Projection::Write] {
            let _ = writeln!(handle, "|__row, {keys}| {{");
            let value = self.project(model, self.block, self.field, mode, &mut handle);
            let _ = writeln!(handle, "Some({value})\n}},");
        }
        handle.push(')');
        let (ty, body) = if let Some((_, name, _)) = &self.lookups {
            (format!("{name}<'_>"), format!("{name}({handle})"))
        } else {
            (self.handle(model, "'_"), handle)
        };
        method(
            out,
            &format!("{}(&mut self{params}) -> {ty}", self.method),
            &body,
        );
    }

    pub fn lookups(&self, model: &Model<'_>, out: &mut String) {
        let Some((pair, name, element)) = &self.lookups else {
            return;
        };
        let handle = self.handle(model, "'a");
        let _ = writeln!(
            out,
            "pub struct {name}<'a>({handle});
impl<'a> ::std::ops::Deref for {name}<'a> {{
type Target = {handle};
fn deref(&self) -> &Self::Target {{ &self.0 }}
}}
impl ::std::ops::DerefMut for {name}<'_> {{
fn deref_mut(&mut self) -> &mut Self::Target {{ &mut self.0 }}
}}
impl {name}<'_> {{"
        );
        let item = &model.blocks[*pair];
        let mut names = crate::names::Names::default();
        let mut parameters = String::new();
        let mut path = String::from("owner");
        for (pair, _) in &self.pairs {
            let key = &model.blocks[*pair].key;
            let _ = write!(parameters, "__key_{pair},");
            let _ = write!(path, ".pair({key}, engine::KeyPart::new(__key_{pair}))");
        }
        let keys = if parameters.is_empty() {
            "_".into()
        } else {
            format!("({parameters})")
        };
        for (unique, key) in item.uniques.iter().zip(&item.unique_keys) {
            let Some(fields) = model.unique_fields(*pair, unique) else {
                continue;
            };
            let (params, parts, suffix) = lookup_key(model, &fields);
            let name = names.claim(&format!("find_by_{suffix}"));
            method(
                out,
                &format!("{name}(&mut self, {params}) -> {OPTION}<{element}>"),
                &format!(
                    "self.0.find_pair({key}, {}, |owner, {keys}| {path})",
                    key_parts(&parts)
                ),
            );
        }
        out.push_str("}\n\n");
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
        let (borrow, get, optional) = match mode {
            Projection::Read => ("&", "get", "as_ref"),
            Projection::Write => ("&mut ", "get_mut", "as_mut"),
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
                    "let {ty}::{variant} {{ {field}: __field, .. }} = {value}"
                );
                if classification
                    .stage
                    .is_some_and(|id| model.stages[id].kind.variants.len() > 1)
                {
                    out.push_str(" else { return None; }");
                }
                out.push_str(";\n");
                "__field".into()
            }
            BlockKind::Pair {
                owner,
                field: index,
                ..
            } => {
                let value = self.project(model, owner, index, mode, out);
                let value = value.strip_prefix(borrow).unwrap_or(&value);
                let _ = writeln!(out, "let __pair = {value}.{get}(__key_{block})?;");
                format!("{borrow}__pair.{field}")
            }
            _ => format!("{borrow}__row.{field}"),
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

fn title(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars)
        .collect()
}

#[derive(Clone, Copy)]
enum Projection {
    Read,
    Write,
}
