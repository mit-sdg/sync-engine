//! Generates the facts declared by fields, stages, and keys.

use std::{collections::BTreeSet, fmt::Write};

use spec::schema::Type;

use crate::{
    format::{function, indent},
    model::{BlockId, BlockKind, Model, bare, unique_description},
    names::{Names, snake},
    state,
};

pub(crate) fn render(model: &Model<'_>, out: &mut String) -> Vec<Option<String>> {
    let mut writer = Writer {
        model,
        pairs: BTreeSet::new(),
    };
    let mut rows = String::new();
    let collectors = model
        .blocks
        .iter()
        .enumerate()
        .map(|(id, block)| match block.kind {
            BlockKind::Subset(_) | BlockKind::SingletonSubset(_) => writer.subset(id),
            BlockKind::OwnedSet(_) | BlockKind::ParameterSet(_) | BlockKind::Singleton(_) => {
                writer.row(id, &mut rows);
                None
            }
            _ => None,
        })
        .collect();
    for (id, block) in model.blocks.iter().enumerate() {
        if state::has_key(model, id) || writer.pairs.contains(&id) {
            let set = block
                .base
                .filter(|&base| base != id)
                .map(|base| model.blocks[base].declaration.as_str());
            key(out, &block.key, &block.declaration, set);
        }
        for (unique, name) in block.uniques.iter().zip(&block.unique_keys) {
            key(out, name, &unique_description(block, unique), None);
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&rows);
    collectors
}

fn key(out: &mut String, name: &str, description: &str, base: Option<&str>) {
    let value = match base {
        Some(base) => format!("engine::Key::within({description:?}, {base:?});"),
        None => format!("engine::Key::new({description:?});"),
    };
    let separator = if name.len() + value.len() + 30 <= 100 {
        " "
    } else {
        "\n    "
    };
    let _ = writeln!(out, "const {name}: engine::Key ={separator}{value}");
}

#[derive(Default)]
struct Bindings {
    base: Option<BlockId>,
    fields: Vec<(BlockId, Vec<String>)>,
}

impl Bindings {
    fn names(&self) -> Names {
        let mut names = Names::default();
        for (_, fields) in &self.fields {
            for field in fields.iter().filter(|field| !field.starts_with('&')) {
                names.claim(field);
            }
        }
        names
    }
}

struct Writer<'a> {
    model: &'a Model<'a>,
    pairs: BTreeSet<BlockId>,
}

impl Writer<'_> {
    fn subset(&mut self, id: BlockId) -> Option<String> {
        let item = &self.model.blocks[id];
        let base = item.base?;
        let base_block = &self.model.blocks[base];
        let mut body = String::new();
        let mut bindings = Bindings::default();
        self.containment(id, None, &mut body);
        let params = if matches!(base_block.kind, BlockKind::ImplicitSet) {
            self.containment(base, None, &mut body);
            "row, _, _, facts"
        } else {
            let _ = writeln!(
                body,
                "facts.parent_member({}, {:?});",
                base_block.key, item.declaration
            );
            let inherits = self
                .model
                .sub_blocks(base)
                .filter(|&block| self.model.root(block) == id)
                .any(|block| {
                    self.model.blocks[block]
                        .uniques
                        .iter()
                        .flat_map(|unique| &unique.fields)
                        .any(|field| {
                            self.model
                                .key_field(block, field)
                                .is_some_and(|(owner, _)| owner == base)
                        })
                });
            if inherits {
                bindings.base = Some(base);
                bindings.fields.push((base, self.fields(base, "base")));
                let _ = writeln!(
                    body,
                    "let base = {}.get(flow, id);",
                    state::local(self.model, base)
                );
                "row, flow, id, facts"
            } else {
                "row, _, _, facts"
            }
        };
        self.block(id, self.fields(id, "row"), &mut bindings, &mut body);
        if body.is_empty() {
            return None;
        }
        let mut closure = format!("Some(Box::new(move |{params}| {{\n");
        indent(&mut closure, &body);
        closure.push_str("}))");
        Some(closure)
    }

    fn row(&mut self, id: BlockId, out: &mut String) {
        let ty = self.model.blocks[id].row_type();
        if ty == "()" {
            return;
        }
        let mut body = String::new();
        self.containment(id, None, &mut body);
        self.block(
            id,
            self.fields(id, "self"),
            &mut Bindings::default(),
            &mut body,
        );
        if body.is_empty() {
            let _ = writeln!(out, "impl engine::Row for {ty} {{}}");
        } else {
            let mut implementation = String::from("#[allow(unused_variables)]\n");
            function(
                &mut implementation,
                "fn facts(&self, facts: &mut engine::Facts)",
                &body,
            );
            function(out, &format!("impl engine::Row for {ty}"), &implementation);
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
                    self.block(pair, self.fields(pair, "pair"), bindings, &mut each);
                    if !each.is_empty() {
                        self.pairs.insert(pair);
                        let key = &self.model.blocks[pair].key;
                        let value = if field.ssf.optional {
                            value
                        } else {
                            expression
                        };
                        let _ = writeln!(
                            body,
                            "facts.pairs({key}, {value}, |facts, element, pair| {{"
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
            let mut names = bindings.names();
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
            let fact = match parts.as_slice() {
                [value] => format!("facts.unique({key}, {value});\n"),
                _ => format!(
                    "let parts = {};\nfacts.unique_parts({key}, parts);\n",
                    key_parts(&parts)
                ),
            };
            if uses_base {
                guards.insert(0, "let Some(base) = base".into());
            }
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
            if matches!(self.model.blocks[set].kind, BlockKind::ImplicitSet) {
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
        for ((qualifier, variant), &id) in definition.kind.variants.iter().zip(&definition.blocks) {
            let Some(id) = id else {
                unmatched = true;
                continue;
            };
            let item = &self.model.blocks[id];
            let mut names = bindings.names();
            let variables: Vec<_> = item
                .fields
                .iter()
                .map(|field| names.claim(&format!("{}_{}", snake(qualifier), bare(&field.name))))
                .collect();
            let mut arm = String::new();
            let _ = writeln!(arm, "facts.member_of({});", item.key);
            self.containment(id, None, &mut arm);
            self.block(id, variables.clone(), bindings, &mut arm);
            let fields: Vec<_> = item
                .fields
                .iter()
                .zip(&variables)
                .map(|(field, variable)| format!("{}: {variable}", field.name))
                .collect();
            let pattern = match fields.as_slice() {
                [] => String::new(),
                [field] if field.len() < 40 => format!(" {{ {field} }}"),
                _ => format!(" {{\n    {},\n}}", fields.join(",\n    ")),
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
    let parts = parts
        .iter()
        .map(|value| format!("engine::KeyPart::new({value})"))
        .collect::<Vec<_>>();
    match parts.as_slice() {
        [part] => format!("vec![{part}]"),
        _ => format!("vec![\n    {},\n]", parts.join(",\n    ")),
    }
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
