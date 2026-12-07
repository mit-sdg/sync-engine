//! Generates projections through rows, stages, and pairs.

use std::fmt::Write;

use concept::schema::Type;

use crate::{
    access::{Mode, lookup_key, method},
    classifications::Kind,
    facts::key_parts,
    model::{BlockId, BlockKind, Model, OPTION, Storage, bare},
    names::{snake, title},
};

pub(crate) struct Access {
    block: BlockId,
    field: usize,
    root: BlockId,
    method: String,
    pairs: Vec<(BlockId, String)>,
    lookups: Option<PairLookups>,
}

struct PairLookups {
    pair: BlockId,
    element: String,
    write: String,
    read: String,
}

impl PairLookups {
    fn name(&self, mode: Mode) -> &str {
        match mode {
            Mode::Write => &self.write,
            Mode::Read => &self.read,
        }
    }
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
                let stem = format!("{}{}Pairs", item.owner, title(&member.ssf.name));
                Some(PairLookups {
                    pair,
                    element: model.atom(element, kinds),
                    write: model.names.claim(&format!("{stem}Tx")),
                    read: model.names.claim(&format!("{stem}Read")),
                })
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
    fn handle(&self, model: &Model<'_>, mode: Mode, lifetime: &str) -> String {
        let row = model.blocks[self.root].row_type();
        let ty = &model.blocks[self.block].fields[self.field].value;
        let keys = self
            .pairs
            .iter()
            .map(|(_, ty)| format!("{ty},"))
            .collect::<String>();
        format!(
            "engine::Field{}<{lifetime}, {row}, {ty}, ({keys})>",
            mode.suffix()
        )
    }

    pub fn factory(&self, model: &Model<'_>, mode: Mode, out: &mut String) {
        let root = &model.blocks[self.root];
        let Some(access) = &root.access else { return };
        let stored = format!("self.state.{}", access.method);
        let mut params = String::new();
        let source = match root.kind.storage() {
            Some(Storage::Single) => format!("Single({stored})"),
            Some(Storage::Required) => format!("Required({stored}.clone())"),
            Some(Storage::SingleSubset) => format!("Subset({stored})"),
            _ => {
                let Some(base) = root.base else { return };
                let _ = write!(params, ", id: {}", model.identities[base]);
                format!("Table({stored}, id.0)")
            }
        };
        let mut ids = String::new();
        for (pair, ty) in &self.pairs {
            let _ = write!(params, ", key_{pair}: {ty}");
            let _ = write!(ids, "key_{pair},");
        }
        let keys = if ids.is_empty() {
            "_".into()
        } else {
            format!("({ids})")
        };
        let suffix = mode.suffix();
        let mut handle = format!(
            "engine::Field{suffix}::new(self.flow, engine::RowSource::{source}, ({ids}),\n"
        );
        let projections = if mode == Mode::Write {
            &[Mode::Read, Mode::Write][..]
        } else {
            &[Mode::Read][..]
        };
        for &projection in projections {
            let _ = writeln!(handle, "|row, {keys}| {{");
            let value = self.project(model, self.block, self.field, projection, &mut handle);
            let _ = writeln!(handle, "Some({value})\n}},");
        }
        handle.push(')');
        let (ty, body) = if let Some(lookups) = &self.lookups {
            let name = lookups.name(mode);
            (format!("{name}<'_>"), format!("{name}({handle})"))
        } else {
            (self.handle(model, mode, "'_"), handle)
        };
        method(
            out,
            &format!("{}({}{params}) -> {ty}", self.method, mode.receiver()),
            &body,
        );
    }

    pub fn lookups(&self, model: &Model<'_>, mode: Mode, out: &mut String) {
        let Some(lookups) = &self.lookups else {
            return;
        };
        let name = lookups.name(mode);
        let handle = self.handle(model, mode, "'a");
        let _ = writeln!(
            out,
            "pub struct {name}<'a>({handle});
impl<'a> ::std::ops::Deref for {name}<'a> {{
type Target = {handle};
fn deref(&self) -> &Self::Target {{ &self.0 }}
}}"
        );
        if mode == Mode::Write {
            let _ = writeln!(
                out,
                "impl ::std::ops::DerefMut for {name}<'_> {{
fn deref_mut(&mut self) -> &mut Self::Target {{ &mut self.0 }}
}}"
            );
        }
        let _ = writeln!(out, "impl {name}<'_> {{");
        let item = &model.blocks[lookups.pair];
        let element = &lookups.element;
        let mut names = crate::names::Names::default();
        let mut parameters = String::new();
        let mut path = String::from("owner");
        for (pair, _) in &self.pairs {
            let key = &model.blocks[*pair].key;
            let _ = write!(parameters, "key_{pair},");
            let _ = write!(path, ".pair({key}, engine::KeyPart::new(key_{pair}))");
        }
        let keys = if parameters.is_empty() {
            "_".into()
        } else {
            format!("({parameters})")
        };
        for (unique, key) in item.uniques.iter().zip(&item.unique_keys) {
            let Some(fields) = model.unique_fields(lookups.pair, unique) else {
                continue;
            };
            let (params, parts, suffix) = lookup_key(model, &fields);
            let name = names.claim(&format!("find_by_{suffix}"));
            method(
                out,
                &format!(
                    "{name}({}, {params}) -> {OPTION}<{element}>",
                    mode.receiver()
                ),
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
        mode: Mode,
        out: &mut String,
    ) -> String {
        let member = &model.blocks[block].fields[index];
        let field = &member.name;
        let (borrow, get, optional) = match mode {
            Mode::Read => ("&", "get", "as_ref"),
            Mode::Write => ("&mut ", "get_mut", "as_mut"),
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
                    "let {ty}::{variant} {{ {field}: field, .. }} = {value}"
                );
                if classification
                    .stage
                    .is_some_and(|id| model.stages[id].kind.variants.len() > 1)
                {
                    out.push_str(" else { return None; }");
                }
                out.push_str(";\n");
                "field".into()
            }
            BlockKind::Pair {
                owner,
                field: index,
                ..
            } => {
                let value = self.project(model, owner, index, mode, out);
                let value = value.strip_prefix(borrow).unwrap_or(&value);
                let _ = writeln!(out, "let pair = {value}.{get}(key_{block})?;");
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
