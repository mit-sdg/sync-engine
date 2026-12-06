//! Generates the facts declared by fields, stages, and keys.

use std::{collections::BTreeSet, fmt::Write};

use spec::schema::Type;

use crate::{
    model::{BlockId, BlockKind, Model, unique_description},
    state,
};

pub(crate) fn render(model: &Model<'_>, out: &mut String) -> Vec<Option<String>> {
    let mut writer = Writer {
        model,
        pairs: BTreeSet::new(),
    };
    let collectors = (0..model.blocks.len())
        .map(|id| writer.collector(id))
        .collect();
    for (id, block) in model.blocks.iter().enumerate() {
        if state::has_key(model, id) || writer.pairs.contains(&id) {
            let set = block.base.filter(|&base| base != id);
            let declaration = &block.declaration;
            let key = &block.key;
            let constructor = match set {
                Some(base) => format!(
                    "within({declaration:?}, {:?})",
                    model.blocks[base].declaration
                ),
                None => format!("new({declaration:?})"),
            };
            let _ = writeln!(
                out,
                "const {key}: engine::Key = engine::Key::{constructor};"
            );
        }
        for (unique, key) in block.uniques.iter().zip(&block.unique_keys) {
            let declaration = unique_description(block, unique);
            let _ = writeln!(
                out,
                "const {key}: engine::Key = engine::Key::new({declaration:?});"
            );
        }
    }
    out.push('\n');
    collectors
}

struct Binding {
    block: BlockId,
    row: Option<&'static str>,
    used: BTreeSet<usize>,
}

impl Binding {
    fn new(block: BlockId, row: Option<&'static str>) -> Self {
        Self {
            block,
            row,
            used: BTreeSet::new(),
        }
    }

    fn value(&self, field: &str) -> String {
        match self.row {
            Some(row) => format!("&{row}.{field}"),
            None => field.into(),
        }
    }
}

struct Writer<'a> {
    model: &'a Model<'a>,
    pairs: BTreeSet<BlockId>,
}

impl Writer<'_> {
    fn collector(&mut self, id: BlockId) -> Option<String> {
        let item = &self.model.blocks[id];
        item.access.as_ref()?;
        let is_single = matches!(item.kind, BlockKind::Singleton(_));
        let mut body = String::new();
        let mut bindings = vec![];
        self.containment(id, None, &mut body);
        let base = item.base.filter(|&base| base != id);
        if let Some(base) = base {
            if matches!(self.model.blocks[base].kind, BlockKind::ImplicitSet) {
                self.containment(base, None, &mut body);
            } else {
                bindings.push(Binding::new(base, Some("__base")));
            }
        }
        let row = self.block(Binding::new(id, Some("__row")), &mut bindings, &mut body);
        if body.is_empty() {
            return None;
        }
        let row = if row.used.is_empty() { "_" } else { "__row" };
        let base_access = base.and_then(|base| self.model.blocks[base].access.as_ref());
        let tail = if let Some(access) =
            base_access.filter(|_| bindings.last().is_some_and(|b| !b.used.is_empty()))
        {
            body.insert_str(
                0,
                &format!("let __base = {}.get(__flow, __id);\n", access.method),
            );
            ", __flow, __id, __facts"
        } else if is_single {
            ", __facts"
        } else {
            ", _, _, __facts"
        };
        Some(format!("move |{row}{tail}| {{\n{body}}}"))
    }

    fn block(
        &mut self,
        binding: Binding,
        bindings: &mut Vec<Binding>,
        out: &mut String,
    ) -> Binding {
        let id = binding.block;
        let item = &self.model.blocks[id];
        let depth = bindings.len();
        bindings.push(binding);
        for (index, field) in item.fields.iter().enumerate() {
            let declaration = format!("{}.{}", item.declaration, field.ssf.name);
            let expression = bindings[depth].value(&field.name);
            let value = if field.ssf.optional {
                "__value"
            } else {
                &expression
            };
            let mut body = String::new();
            if let Some(stage) = field.stage {
                self.stages(stage, value, bindings, &mut body);
            } else if let Type::Collection { element, .. } = &field.ssf.ty {
                let mut each = String::new();
                self.reference(element, "__element", &declaration, &mut each);
                let element_param = if each.is_empty() { "_" } else { "__element" };
                if let Some(pair) = field.pair {
                    let pair_row =
                        self.block(Binding::new(pair, Some("__pair")), bindings, &mut each);
                    if !each.is_empty() {
                        self.pairs.insert(pair);
                        let key = &self.model.blocks[pair].key;
                        let pair_param = if pair_row.used.is_empty() {
                            "_"
                        } else {
                            "__pair"
                        };
                        let _ = writeln!(
                            body,
                            "__facts.pairs({key}, {value}, |__facts, {element_param}, {pair_param}| {{\n{each}}});"
                        );
                    }
                } else if !each.is_empty() {
                    let _ = writeln!(
                        body,
                        "for __element in {}.iter() {{\n{each}}}",
                        unborrow(value)
                    );
                }
            } else {
                self.reference(&field.ssf.ty, unborrow(value), &declaration, &mut body);
            }
            if body.is_empty() {
                continue;
            }
            bindings[depth].used.insert(index);
            if field.ssf.optional {
                let _ = writeln!(
                    out,
                    "if let Some(__value) = {}.as_ref() {{\n{body}}}",
                    unborrow(&expression)
                );
            } else {
                out.push_str(&body);
            }
        }
        self.uniques(id, bindings, out);
        bindings.pop().unwrap_or_else(|| Binding::new(id, None))
    }

    fn uniques(&self, id: BlockId, bindings: &mut [Binding], out: &mut String) {
        let item = &self.model.blocks[id];
        for (unique, key) in item.uniques.iter().zip(&item.unique_keys) {
            let mut guards = vec![];
            let mut uses_base = false;
            let parts = unique
                .fields
                .iter()
                .enumerate()
                .map(|(position, name)| {
                    let (owner, index) = self.model.key_field(id, name)?;
                    let binding = bindings.iter_mut().find(|b| b.block == owner)?;
                    uses_base |= binding.row == Some("__base");
                    let field = &self.model.blocks[owner].fields[index];
                    binding.used.insert(index);
                    let mut value = binding.value(&field.name);
                    if field.ssf.optional {
                        let local = format!("__key_{position}");
                        guards.push(format!("let Some({local}) = {}.as_ref()", unborrow(&value)));
                        value = local;
                    }
                    if field.stage.is_some() {
                        value = format!("&{}.kind()", unborrow(&value));
                    }
                    Some(value)
                })
                .collect::<Option<Vec<_>>>();
            let Some(parts) = parts else { continue };
            let fact = match parts.as_slice() {
                [value] => format!("__facts.unique({key}, {value});"),
                _ => format!("__facts.unique_parts({key}, {});", key_parts(&parts)),
            };
            if uses_base {
                guards.insert(0, "let Some(__base) = __base".into());
            }
            if guards.is_empty() {
                let _ = writeln!(out, "{fact}");
            } else {
                let _ = writeln!(out, "if {} {{\n{fact}\n}}", guards.join(" && "));
            }
        }
    }

    fn reference(&self, ty: &Type, value: &str, declaration: &str, out: &mut String) {
        let (set, subset) = match ty {
            Type::Member { set } => (set, None),
            Type::SubsetMember { set, qualifier } => (set, self.model.subset(set, qualifier)),
            _ => return,
        };
        if let Some(set) = self.model.set(set) {
            if matches!(self.model.blocks[set].kind, BlockKind::ImplicitSet) {
                self.containment(set, Some(&format!("{value}.0")), out);
            } else {
                let key = &self.model.blocks[set].key;
                let _ = writeln!(
                    out,
                    "__facts.set_member({key}, {value}.0, {declaration:?});"
                );
            }
        }
        if let Some(subset) = subset {
            let key = &self.model.blocks[subset].key;
            let _ = writeln!(
                out,
                "__facts.subset_member({key}, {value}.0, {declaration:?});"
            );
        }
    }

    fn containment(&self, id: BlockId, member: Option<&str>, out: &mut String) {
        let block = &self.model.blocks[id];
        let Some(base) = block.base else { return };
        let set = &self.model.blocks[base].declaration;
        for rule in &self.model.schema.containments {
            if rule.set == *set
                && rule.subject.as_deref() == block.qualifier
                && let Some(target) = self.model.subset(set, &rule.target)
            {
                let name = self.model.member_name(set);
                let qualifier = block
                    .qualifier
                    .map_or(String::new(), |within| format!("{within} "));
                let description = format!("a {qualifier}{name} is {}", rule.target);
                let key = &self.model.blocks[target].key;
                if let Some(member) = member {
                    let _ = writeln!(
                        out,
                        "__facts.containment_of({key}, {member}, {description:?});"
                    );
                } else {
                    let _ = writeln!(out, "__facts.containment({key}, {description:?});");
                }
            }
        }
    }

    fn stages(&mut self, stage: usize, value: &str, bindings: &mut Vec<Binding>, out: &mut String) {
        let definition = &self.model.stages[stage];
        let ty = &definition.name;
        let _ = writeln!(out, "match {value} {{");
        for ((_, variant), &id) in definition.kind.variants.iter().zip(&definition.blocks) {
            let Some(id) = id else { continue };
            let item = &self.model.blocks[id];
            let mut arm = String::new();
            let _ = writeln!(arm, "__facts.member_of({});", item.key);
            self.containment(id, None, &mut arm);
            let binding = self.block(Binding::new(id, None), bindings, &mut arm);
            let pattern = if item.fields.is_empty() {
                String::new()
            } else {
                let mut fields = binding
                    .used
                    .iter()
                    .map(|&i| item.fields[i].name.as_str())
                    .collect::<Vec<_>>();
                if fields.len() != item.fields.len() {
                    fields.push("..");
                }
                format!(" {{ {} }}", fields.join(", "))
            };
            let _ = writeln!(out, "{ty}::{variant}{pattern} => {{\n{arm}}}");
        }
        if definition.blocks.iter().any(Option::is_none) {
            out.push_str("_ => {}\n");
        }
        out.push_str("}\n");
    }
}

pub(crate) fn key_parts(parts: &[String]) -> String {
    let parts = parts
        .iter()
        .map(|value| format!("engine::KeyPart::new({value})"))
        .collect::<Vec<_>>();
    format!("vec![{}]", parts.join(", "))
}

fn unborrow(value: &str) -> &str {
    value.strip_prefix('&').unwrap_or(value)
}
