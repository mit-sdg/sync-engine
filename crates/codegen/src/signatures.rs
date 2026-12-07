//! Generates action and query signatures from their checked parts.

use std::fmt::Write;

use concept::{
    schema::Part,
    written::{Count, QueryShape},
};

use crate::{
    classifications::Kind,
    model::{Model, OPTION},
    names::{Names, snake, title},
};

const VEC: &str = "::std::vec::Vec";

pub(crate) fn render(model: &mut Model<'_>, kinds: &[Kind<'_>], out: &mut String) {
    let mut names = Names::default();
    let mut actions = String::from("pub trait Actions {\n");
    for action in &model.schema.actions {
        let stem = type_stem(&action.name);
        let output = output(model, kinds, &action.outputs, &stem, "Output", out);
        let returns = if action.refusals.is_empty() {
            output
        } else {
            let refusal = model.names.claim(&format!("{stem}Refusal"));
            let _ = writeln!(
                out,
                "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub enum {refusal} {{"
            );
            let mut variants = Names::default();
            for variant in &action.refusals {
                doc(out, variant.when.as_deref());
                let _ = writeln!(out, "{},", variants.claim(&variant.code));
            }
            out.push_str("}\n\n");
            format!("Result<{output}, {refusal}>")
        };
        let name = names.claim(&snake(&action.name));
        let params = parameters(model, kinds, &action.inputs, "&mut Tx<'_>");
        doc(&mut actions, action.prose.first().map(String::as_str));
        let _ = writeln!(actions, "fn {name}(&self, {params}) -> {returns};");
    }
    actions.push_str("}\n\n");
    out.push_str(&actions);

    let mut names = Names::default();
    let mut queries = String::from("pub trait Queries {\n");
    for query in &model.schema.queries {
        let stem = type_stem(&query.name);
        let row = output(model, kinds, &query.outputs, &stem, "Row", out);
        let returns = match query.shape {
            QueryShape::One => row,
            QueryShape::Optional => format!("{OPTION}<{row}>"),
            QueryShape::Many => format!("{VEC}<{row}>"),
        };
        let name = names.claim(&snake(&query.name));
        let params = parameters(model, kinds, &query.inputs, "&ReadTx<'_>");
        doc(&mut queries, query.prose.first().map(String::as_str));
        let _ = writeln!(queries, "fn {name}(&self, {params}) -> {returns};");
    }
    queries.push_str("}\n");
    out.push_str(&queries);
}

fn type_stem(name: &str) -> String {
    name.split('_').map(title).collect()
}

fn doc(out: &mut String, text: Option<&str>) {
    if let Some(line) = text.and_then(|text| text.lines().next()) {
        let _ = writeln!(out, "/// {line}");
    }
}

fn parameters(model: &Model<'_>, kinds: &[Kind<'_>], parts: &[Part], tx: &str) -> String {
    let mut names = Names::default();
    let parts = fields(model, kinds, parts, &mut names);
    let tx_name = names.claim("tx");
    let mut params = format!("{tx_name}: {tx}");
    for part in parts {
        let _ = write!(params, ", {part}");
    }
    params
}

fn output(
    model: &mut Model<'_>,
    kinds: &[Kind<'_>],
    parts: &[Part],
    stem: &str,
    suffix: &str,
    out: &mut String,
) -> String {
    match parts {
        [] => "()".into(),
        [part] => part_type(model, kinds, part),
        _ => {
            let name = model.names.claim(&format!("{stem}{suffix}"));
            let _ = writeln!(out, "pub struct {name} {{");
            for field in fields(model, kinds, parts, &mut Names::default()) {
                let _ = writeln!(out, "pub {field},");
            }
            out.push_str("}\n\n");
            name
        }
    }
}

fn fields(model: &Model<'_>, kinds: &[Kind<'_>], parts: &[Part], names: &mut Names) -> Vec<String> {
    parts
        .iter()
        .map(|part| {
            let name = names.claim(&snake(&part.name));
            format!("{name}: {}", part_type(model, kinds, part))
        })
        .collect()
}

fn part_type(model: &Model<'_>, kinds: &[Kind<'_>], part: &Part) -> String {
    let ty = model.atom(&part.ty, kinds);
    match part.count {
        Count::One => ty,
        Count::Optional => format!("{OPTION}<{ty}>"),
        Count::Set | Count::Seq => format!("{VEC}<{ty}>"),
    }
}
