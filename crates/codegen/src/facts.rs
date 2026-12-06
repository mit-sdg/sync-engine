//! Generates the promises a stored member contributes to the concept's indexes.

use std::fmt::Write;

use spec::schema::{Owner, Type};

use crate::model::{BlockId, Location, Model};

pub(crate) fn render(model: &Model<'_>, out: &mut String) {
    let _ = writeln!(out, "impl State {{");
    for set in 0..model.schema.sets.len() {
        if model.implicit(set) && !model.sub_blocks(set).any(|i| model.stored(i)) {
            continue;
        }
        let _ = writeln!(
            out,
            "    fn refresh_{set}(&self, flow: &mut ::engine::Flow<'_>, id: ::engine::Ref) {{\n        let _subject = ::engine::Subject::row({set}, id);\n        let mut facts = ::engine::Facts::default();"
        );
        let mut code = Facts { model, out };
        let mut inherited = Vec::new();
        if !model.implicit(set) {
            let _ = writeln!(
                code.out,
                "        let base = self.data_{set}.get(flow, id).and_then(|row| row.as_ref());"
            );
            if model.schema.sets[set].owner == Owner::Concept {
                let declaration = &model.blocks[set].declaration;
                let _ = writeln!(
                    code.out,
                    "        if matches!(self.data_{set}.get(flow, id), __Some(__None)) {{ facts.missing({declaration:?}, &_subject); }}"
                );
            }
            let _ = writeln!(code.out, "        if let __Some(_row) = base {{");
            code.present(set, "id", "_subject", "            ");
            let row = row_fields(model, set, "_row");
            code.block(set, &row, &[], None, "_subject", "            ");
            let _ = writeln!(code.out, "        }}");
            inherited.push((set, row_fields(model, set, "base?")));
        }
        for block in model.sub_blocks(set).filter(|&block| model.stored(block)) {
            let data = if model.singleton_subset(block) {
                format!(
                    "self.data_{block}.get(flow).filter(|(member, _)| *member == id).map(|(_, row)| row)"
                )
            } else {
                format!("self.data_{block}.get(flow, id)")
            };
            let _ = writeln!(code.out, "        if let __Some(_row) = {data} {{");
            code.present(block, "id", "_subject", "            ");
            code.reference(
                set,
                None,
                "id",
                &model.blocks[block].declaration,
                "_subject",
                "            ",
            );
            code.block(
                block,
                &row_fields(model, block, "_row"),
                &inherited,
                None,
                "_subject",
                "            ",
            );
            let _ = writeln!(code.out, "        }}");
        }
        let _ = writeln!(
            code.out,
            "        self.relations.replace(flow, _subject, facts);\n    }}"
        );
    }
    for (block, item) in model.blocks.iter().enumerate() {
        if !matches!(item.at, Location::Singleton(_))
            && !(model.singleton_subset(block) && model.exactly(block))
        {
            continue;
        }
        let previous = if model.singleton_subset(block) {
            ", previous: ::std::option::Option<::engine::Ref>"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "    fn refresh_{block}(&self, flow: &mut ::engine::Flow<'_>{previous}) {{\n        let _subject = ::engine::Subject::singleton({block});\n        let mut facts = ::engine::Facts::default();"
        );
        let mut code = Facts { model, out };
        if model.singleton_subset(block) {
            let declaration = &item.declaration;
            let _ = writeln!(
                code.out,
                "        if self.data_{block}.get(flow).is_none() {{\n            let member = previous.map_or_else(|| _subject.clone(), ::engine::Subject::member);\n            facts.missing({declaration:?}, &member);\n        }}"
            );
        } else {
            let _ = writeln!(
                code.out,
                "        if let __Some(_row) = self.data_{block}.get(flow) {{"
            );
            code.block(
                block,
                &row_fields(model, block, "_row"),
                &[],
                None,
                "_subject",
                "            ",
            );
            if model.exactly(block) {
                let declaration = &item.declaration;
                let _ = writeln!(
                    code.out,
                    "        }} else {{ facts.missing({declaration:?}, &_subject); }}"
                );
            } else {
                let _ = writeln!(code.out, "        }}");
            }
        }
        let _ = writeln!(
            code.out,
            "        self.relations.replace(flow, _subject, facts);\n    }}"
        );
    }
    let _ = writeln!(out, "}}\n");
}

fn row_fields(model: &Model<'_>, block: BlockId, row: &str) -> Vec<String> {
    model.blocks[block]
        .fields
        .iter()
        .map(|field| format!("&{row}.{}", field.name))
        .collect()
}

fn auto_borrow(expression: &str) -> &str {
    expression.strip_prefix('&').unwrap_or(expression)
}

type Bindings = [(BlockId, Vec<String>)];

struct Facts<'a, 'b> {
    model: &'a Model<'a>,
    out: &'b mut String,
}

impl Facts<'_, '_> {
    fn present(&mut self, block: BlockId, id: &str, subject: &str, indent: &str) {
        let _ = writeln!(self.out, "{indent}facts.present({block}, {id});");
        if let Some(scope) = self.model.scope(block) {
            self.containment(scope.set, scope.within, id, subject, indent);
        }
    }

    fn containment(
        &mut self,
        set: &str,
        qualifier: Option<&str>,
        id: &str,
        subject: &str,
        indent: &str,
    ) {
        for rule in &self.model.schema.containments {
            if rule.set == set
                && rule.subject.as_deref() == qualifier
                && let Some(target) = self.model.subset(set, &rule.target)
            {
                let member = self.model.member_name(set);
                let description = match qualifier {
                    Some(qualifier) => format!("a {qualifier} {member} is {}", rule.target),
                    None => format!("a {member} is {}", rule.target),
                };
                let _ = writeln!(
                    self.out,
                    "{indent}facts.containment({target}, {id}, {description:?}, &{subject});"
                );
            }
        }
    }

    fn reference(
        &mut self,
        set: BlockId,
        subset: Option<&str>,
        id: &str,
        declaration: &str,
        subject: &str,
        indent: &str,
    ) {
        let name = &self.model.schema.sets[set].name;
        if self.model.implicit(set) {
            self.containment(name, None, id, subject, indent);
        } else {
            let _ = writeln!(
                self.out,
                "{indent}facts.set_member({set}, {id}, {declaration:?}, &{subject});"
            );
        }
        if let Some(subset) = subset.and_then(|qualifier| self.model.subset(name, qualifier)) {
            let _ = writeln!(
                self.out,
                "{indent}facts.subset_member({subset}, {id}, {declaration:?}, &{subject});"
            );
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "a nested block has both storage and unique-key owners"
    )]
    fn block(
        &mut self,
        block: BlockId,
        fields: &[String],
        inherited: &Bindings,
        owner: Option<&str>,
        subject: &str,
        indent: &str,
    ) {
        let item = &self.model.blocks[block];
        let mut bindings = inherited.to_vec();
        bindings.push((block, fields.to_vec()));
        for (field, expression) in item.fields.iter().zip(fields) {
            let declaration = format!("{}.{}", item.declaration, field.ssf.name);
            let (guard, value, inner) = if field.ssf.optional {
                (true, String::from("_value"), format!("{indent}    "))
            } else {
                (false, expression.clone(), indent.into())
            };
            let references = matches!(
                &field.ssf.ty,
                Type::Member { .. } | Type::SubsetMember { .. }
            );
            if !references
                && field.stage.is_none()
                && !matches!(field.ssf.ty, Type::Collection { .. })
            {
                continue;
            }
            if guard {
                let _ = writeln!(
                    self.out,
                    "{indent}if let __Some(_value) = {}.as_ref() {{",
                    auto_borrow(expression)
                );
            }
            if let Some(stage) = field.stage {
                self.stages(stage, &value, &bindings, subject, &inner);
            } else if let Type::Collection { element, .. } = &field.ssf.ty {
                if let Some(pair) = field.pair {
                    let _ = writeln!(
                        self.out,
                        "{inner}for (_position, _element, _pair) in {}.indexed() {{\n{inner}    let _pair_subject_{pair} = {subject}.pair({pair}, _position, _element);",
                        auto_borrow(&value)
                    );
                    let pair_subject = format!("_pair_subject_{pair}");
                    let nested = format!("{inner}    ");
                    self.field_reference(element, "_element", &declaration, &pair_subject, &nested);
                    self.block(
                        pair,
                        &row_fields(self.model, pair, "_pair"),
                        &[],
                        Some(subject),
                        &pair_subject,
                        &nested,
                    );
                    let _ = writeln!(self.out, "{inner}}}");
                } else if matches!(&**element, Type::Member { .. } | Type::SubsetMember { .. }) {
                    let _ = writeln!(
                        self.out,
                        "{inner}for _element in {}.iter() {{",
                        auto_borrow(&value)
                    );
                    self.field_reference(
                        element,
                        "_element",
                        &declaration,
                        subject,
                        &format!("{inner}    "),
                    );
                    let _ = writeln!(self.out, "{inner}}}");
                }
            } else {
                self.field_reference(
                    &field.ssf.ty,
                    auto_borrow(&value),
                    &declaration,
                    subject,
                    &inner,
                );
            }
            if guard {
                let _ = writeln!(self.out, "{indent}}}");
            }
        }

        for (unique, index) in item.uniques.iter().zip(&item.lookup_ids) {
            let Some(parts) = unique
                .fields
                .iter()
                .map(|name| {
                    let (block, index) = self.model.key_field(block, name)?;
                    let expression =
                        &bindings.iter().rev().find(|(owner, _)| *owner == block)?.1[index];
                    let field = &self.model.blocks[block].fields[index];
                    let value = if field.ssf.optional {
                        format!("{}.as_ref()?", auto_borrow(expression))
                    } else {
                        expression.clone()
                    };
                    Some(if field.stage.is_some() {
                        format!("::engine::KeyPart::new(&{}.kind())", auto_borrow(&value))
                    } else {
                        format!("::engine::KeyPart::new({value})")
                    })
                })
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let description = format!(
                "{}: unique {}",
                item.declaration,
                unique.fields.join(" and ")
            );
            let owner = owner.map_or_else(
                || "__None".into(),
                |owner| format!("__Some({owner}.clone())"),
            );
            let key = format!("vec![{}]", parts.join(", "));
            if key.contains('?') {
                let _ = writeln!(
                    self.out,
                    "{indent}if let __Some(key) = (|| __Some({key}))() {{\n{indent}    facts.unique({index}, {owner}, key, {description:?}, &{subject});\n{indent}}}"
                );
            } else {
                let _ = writeln!(
                    self.out,
                    "{indent}facts.unique({index}, {owner}, {key}, {description:?}, &{subject});"
                );
            }
        }
    }

    fn field_reference(
        &mut self,
        ty: &Type,
        value: &str,
        declaration: &str,
        subject: &str,
        indent: &str,
    ) {
        let (set, qualifier) = match ty {
            Type::Member { set } => (set, None),
            Type::SubsetMember { set, qualifier } => (set, Some(qualifier.as_str())),
            _ => return,
        };
        if let Some(set) = self.model.set(set) {
            self.reference(
                set,
                qualifier,
                &format!("{value}.0"),
                declaration,
                subject,
                indent,
            );
        }
    }

    fn stages(
        &mut self,
        stage: usize,
        value: &str,
        bindings: &Bindings,
        subject: &str,
        indent: &str,
    ) {
        let stage = &self.model.stages[stage];
        let _ = writeln!(self.out, "{indent}match {value} {{");
        for (qualifier, variant) in &stage.kind.variants {
            let ty = &stage.name;
            let Some(block) = self
                .model
                .subset(stage.scope.set, qualifier)
                .filter(|&block| {
                    self.model.variant(block).is_some_and(|(parent, field, _)| {
                        self.model.blocks[parent].fields[field]
                            .stage
                            .is_some_and(|i| self.model.stages[i].name == *ty)
                    })
                })
            else {
                let _ = writeln!(self.out, "{indent}    {ty}::{variant} => {{}},");
                continue;
            };
            let fields = &self.model.blocks[block].fields;
            let variables: Vec<_> = (0..fields.len())
                .map(|i| format!("_field_{block}_{i}"))
                .collect();
            let pattern = fields
                .iter()
                .zip(&variables)
                .map(|(field, value)| format!("{}: {value}", field.name))
                .collect::<Vec<_>>()
                .join(", ");
            let pattern = if fields.is_empty() {
                String::new()
            } else {
                format!(" {{ {pattern} }}")
            };
            let _ = writeln!(self.out, "{indent}    {ty}::{variant}{pattern} => {{");
            let inner = format!("{indent}        ");
            self.present(block, "id", subject, &inner);
            self.block(block, &variables, bindings, None, subject, &inner);
            let _ = writeln!(self.out, "{indent}    }},");
        }
        let _ = writeln!(self.out, "{indent}}}");
    }
}
