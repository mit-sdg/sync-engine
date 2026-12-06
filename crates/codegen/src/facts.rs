//! Generates the facts declared by fields, stages, and keys.

use std::{collections::BTreeSet, fmt::Write};

use spec::schema::Type;

use crate::{
    model::{BlockId, Location, Model, bare, unique_description},
    names::{Names, identifier, snake},
    render::row_type,
    state,
};

pub(crate) fn render(model: &Model<'_>, out: &mut String) {
    let mut writer = Writer {
        model,
        pairs: BTreeSet::new(),
    };
    let mut rows = String::new();
    for id in 0..model.blocks.len() {
        if model.stored(id) {
            writer.row(id, &mut rows);
        }
    }
    for (id, block) in model.blocks.iter().enumerate() {
        if match block.at {
            Location::Set(set) => state::has_members(model, set),
            Location::Pair { .. } => writer.pairs.contains(&id),
            _ => true,
        } {
            key(out, &block.key, &block.declaration);
        }
        for (unique, name) in block.uniques.iter().zip(&block.unique_keys) {
            key(out, name, &unique_description(block, unique));
        }
    }
    if !out.ends_with("\n\n") {
        out.push('\n');
    }
    out.push_str(&rows);
}

fn key(out: &mut String, name: &str, description: &str) {
    let _ = writeln!(
        out,
        "const {name}: engine::Key = engine::Key::new({description:?});"
    );
}

pub(crate) fn subset_collector(model: &Model<'_>, id: BlockId, base: BlockId) -> String {
    let function = collector_name(model, id);
    if inherits_key(model, id, base) {
        let base = &model.blocks[base].method;
        format!("move |row, flow, id, facts| {function}(row, {base}.get(flow, id), facts)")
    } else {
        format!("|row, _, _, facts| {function}(row, facts)")
    }
}

fn collector_name(model: &Model<'_>, id: BlockId) -> String {
    format!("collect_{}", bare(&model.blocks[id].method))
}

fn inherits_key(model: &Model<'_>, id: BlockId, base: BlockId) -> bool {
    if model.implicit(base) {
        return false;
    }
    model.sub_blocks(base).any(|block| {
        let mut root = block;
        while let Some((parent, ..)) = model.variant(root) {
            root = parent;
        }
        root == id
            && model.blocks[block].uniques.iter().any(|unique| {
                unique.fields.iter().any(|field| {
                    model
                        .key_field(block, field)
                        .is_some_and(|(owner, _)| owner == base)
                })
            })
    })
}

#[derive(Default)]
struct Bindings {
    base: Option<BlockId>,
    fields: Vec<(BlockId, Vec<String>)>,
}

struct Writer<'a> {
    model: &'a Model<'a>,
    pairs: BTreeSet<BlockId>,
}

impl Writer<'_> {
    fn row(&mut self, id: BlockId, out: &mut String) {
        let item = &self.model.blocks[id];
        let mut body = String::new();
        let mut bindings = Bindings::default();
        if let Location::Subset(_) = item.at {
            let Some(base) = self.model.base(id) else {
                return;
            };
            self.containment(id, None, &mut body);
            let base_key = &self.model.blocks[base].key;
            if self.model.implicit(base) {
                self.containment(base, None, &mut body);
            } else {
                let _ = writeln!(
                    body,
                    "facts.parent_member({base_key}, {:?});",
                    item.declaration
                );
            }
            let base_param = if inherits_key(self.model, id, base) {
                bindings.base = Some(base);
                bindings.fields.push((base, self.fields(base, "base")));
                format!(
                    ", base: {}<&{}>",
                    self.model.option,
                    row_type(self.model, base)
                )
            } else {
                String::new()
            };
            self.block(id, self.fields(id, "row"), &mut bindings, &mut body);
            let row = if body.contains("row.") { "row" } else { "_row" };
            let facts = if body.is_empty() { "_facts" } else { "facts" };
            let ty = row_type(self.model, id);
            let function = collector_name(self.model, id);
            nested(
                out,
                &format!("fn {function}({row}: &{ty}{base_param}, {facts}: &mut engine::Facts)"),
                &body,
            );
        } else {
            self.containment(id, None, &mut body);
            self.block(id, self.fields(id, "self"), &mut bindings, &mut body);
            let ty = &item.row;
            if body.is_empty() {
                let _ = writeln!(out, "impl engine::Row for {ty} {{}}");
            } else {
                let mut implementation = String::new();
                nested(
                    &mut implementation,
                    "fn facts(&self, facts: &mut engine::Facts)",
                    &body,
                );
                nested(out, &format!("impl engine::Row for {ty}"), &implementation);
            }
        }
        out.push('\n');
    }

    fn fields(&self, id: BlockId, row: &str) -> Vec<String> {
        self.model.blocks[id]
            .fields
            .iter()
            .map(|field| format!("&{row}.{}", field.name))
            .collect()
    }

    fn block(
        &mut self,
        id: BlockId,
        fields: Vec<String>,
        bindings: &mut Bindings,
        out: &mut String,
    ) {
        let item = &self.model.blocks[id];
        bindings.fields.push((id, fields.clone()));
        for (field, expression) in item.fields.iter().zip(&fields) {
            let declaration = format!("{}.{}", item.declaration, field.ssf.name);
            let value = if field.ssf.optional {
                "value"
            } else {
                unborrow(expression)
            };
            let mut body = String::new();
            if let Some(stage) = field.stage {
                self.stages(
                    stage,
                    if field.ssf.optional {
                        value
                    } else {
                        expression
                    },
                    bindings,
                    &mut body,
                );
            } else if let Type::Collection { element, .. } = &field.ssf.ty {
                let mut each = String::new();
                self.reference(element, "element", &declaration, &mut each);
                if let Some(pair) = field.pair {
                    let has_element = !each.is_empty();
                    self.block(pair, self.fields(pair, "pair"), bindings, &mut each);
                    if !each.is_empty() {
                        self.pairs.insert(pair);
                        let key = &self.model.blocks[pair].key;
                        let element = if has_element { "element" } else { "_element" };
                        let pair = if each.contains("pair.") {
                            "pair"
                        } else {
                            "_pair"
                        };
                        let value = if field.ssf.optional {
                            value
                        } else {
                            expression
                        };
                        let _ = writeln!(
                            body,
                            "facts.pairs({key}, {value}, |facts, {element}, {pair}| {{"
                        );
                        indent(&mut body, &each);
                        body.push_str("});\n");
                    }
                } else if !each.is_empty() {
                    nested(&mut body, &format!("for element in {value}.iter()"), &each);
                }
            } else {
                self.reference(&field.ssf.ty, value, &declaration, &mut body);
            }
            if field.ssf.optional && !body.is_empty() {
                nested(
                    out,
                    &format!("if let Some(value) = {}.as_ref()", unborrow(expression)),
                    &body,
                );
            } else {
                out.push_str(&body);
            }
        }
        self.uniques(id, bindings, out);
        bindings.fields.pop();
    }

    fn uniques(&self, id: BlockId, bindings: &Bindings, out: &mut String) {
        let item = &self.model.blocks[id];
        for (unique, key) in item.uniques.iter().zip(&item.unique_keys) {
            let mut names = Names::default();
            for (_, fields) in &bindings.fields {
                for field in fields.iter().filter(|field| !field.starts_with('&')) {
                    names.claim(field);
                }
            }
            let mut guards = vec![];
            let mut uses_base = false;
            let parts = unique
                .fields
                .iter()
                .map(|name| {
                    let (owner, index) = self.model.key_field(id, name)?;
                    uses_base |= bindings.base == Some(owner);
                    let value = &bindings
                        .fields
                        .iter()
                        .rev()
                        .find(|(block, _)| *block == owner)?
                        .1[index];
                    let field = &self.model.blocks[owner].fields[index];
                    let part = if field.ssf.optional {
                        let local = names.claim(&format!("key_{}", bare(&field.name)));
                        guards.push(format!("let Some({local}) = {}.as_ref()", unborrow(value)));
                        local
                    } else {
                        value.clone()
                    };
                    Some(if field.stage.is_some() {
                        format!("&{}.kind()", unborrow(&part))
                    } else {
                        part
                    })
                })
                .collect::<Option<Vec<_>>>();
            let Some(parts) = parts else { continue };
            let (method, value) = match parts.as_slice() {
                [value] => ("unique", value.clone()),
                _ => ("unique_parts", key_parts(&parts)),
            };
            if uses_base {
                guards.insert(0, "let Some(base) = base".into());
            }
            let fact = format!("facts.{method}({key}, {value});\n");
            if guards.is_empty() {
                out.push_str(&fact);
            } else {
                nested(out, &format!("if {}", guards.join(" && ")), &fact);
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
            if self.model.implicit(set) {
                self.containment(set, Some(&format!("{value}.0")), out);
            } else {
                let key = &self.model.blocks[set].key;
                let _ = writeln!(out, "facts.set_member({key}, {value}.0, {declaration:?});");
            }
        }
        if let Some(subset) = subset {
            let key = &self.model.blocks[subset].key;
            let _ = writeln!(
                out,
                "facts.subset_member({key}, {value}.0, {declaration:?});"
            );
        }
    }

    fn containment(&self, id: BlockId, member: Option<&str>, out: &mut String) {
        let Some(scope) = self.model.scope(id) else {
            return;
        };
        for rule in &self.model.schema.containments {
            if rule.set == scope.set
                && rule.subject.as_deref() == scope.within
                && let Some(target) = self.model.subset(scope.set, &rule.target)
            {
                let name = self.model.member_name(scope.set);
                let qualifier = scope
                    .within
                    .map_or(String::new(), |within| format!("{within} "));
                let description = format!("a {qualifier}{name} is {}", rule.target);
                let key = &self.model.blocks[target].key;
                if let Some(member) = member {
                    let _ = writeln!(
                        out,
                        "facts.containment_of({key}, {member}, {description:?});"
                    );
                } else {
                    let _ = writeln!(out, "facts.containment({key}, {description:?});");
                }
            }
        }
    }

    fn stages(&mut self, stage: usize, value: &str, bindings: &mut Bindings, out: &mut String) {
        let definition = &self.model.stages[stage];
        let ty = &definition.name;
        let mut arms = String::new();
        let mut unmatched = false;
        for (qualifier, variant) in &definition.kind.variants {
            let Some(id) = self
                .model
                .subset(definition.scope.set, qualifier)
                .filter(|&id| {
                    self.model.variant(id).is_some_and(|(parent, field, _)| {
                        self.model.blocks[parent].fields[field].stage == Some(stage)
                    })
                })
            else {
                unmatched = true;
                continue;
            };
            let item = &self.model.blocks[id];
            let variables: Vec<_> = item
                .fields
                .iter()
                .map(|field| identifier(&format!("{}_{}", snake(qualifier), bare(&field.name))))
                .collect();
            let mut arm = String::new();
            let _ = writeln!(arm, "facts.member_of({});", item.key);
            self.containment(id, None, &mut arm);
            self.block(id, variables.clone(), bindings, &mut arm);
            let mut fields: Vec<_> = item
                .fields
                .iter()
                .zip(&variables)
                .filter(|(_, variable)| {
                    arm.split(|c| !unicode_ident::is_xid_continue(c))
                        .any(|word| word == bare(variable))
                })
                .map(|(field, variable)| format!("{}: {variable}", field.name))
                .collect();
            if fields.len() < variables.len() {
                fields.push("..".into());
            }
            let pattern = if fields.is_empty() {
                String::new()
            } else {
                format!(" {{ {} }}", fields.join(", "))
            };
            nested(&mut arms, &format!("{ty}::{variant}{pattern} =>"), &arm);
        }
        if !arms.is_empty() {
            if unmatched {
                arms.push_str("_ => {}\n");
            }
            nested(out, &format!("match {value}"), &arms);
        }
    }
}

pub(crate) fn key_parts(parts: &[String]) -> String {
    format!(
        "vec![{}]",
        parts
            .iter()
            .map(|value| format!("engine::KeyPart::new({value})"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn unborrow(value: &str) -> &str {
    value.strip_prefix('&').unwrap_or(value)
}

fn nested(out: &mut String, head: &str, body: &str) {
    if body.is_empty() {
        let _ = writeln!(out, "{head} {{}}");
    } else {
        let _ = writeln!(out, "{head} {{");
        indent(out, body);
        out.push_str("}\n");
    }
}

fn indent(out: &mut String, body: &str) {
    for line in body.lines() {
        let _ = writeln!(out, "    {line}");
    }
}
