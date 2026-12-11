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
    wire,
};

const VEC: &str = "::std::vec::Vec";

pub(crate) struct CallNames {
    pub method: String,
    pub result: String,
    pub fields: Vec<String>,
    pub refusal: Option<String>,
}

pub(crate) fn render(
    model: &mut Model<'_>,
    kinds: &[Kind<'_>],
    out: &mut String,
) -> (Vec<CallNames>, Vec<CallNames>) {
    let mut names = Names::default();
    let mut action_names = Vec::new();
    let mut actions = String::from("pub trait Actions {\n");
    for action in &model.schema.actions {
        let stem = type_stem(&action.name);
        let output = output(model, kinds, &action.outputs, &stem, "Output", out);
        let mut variant_names = Vec::new();
        let mut refusal_name = None;
        let returns = if action.refusals.is_empty() {
            output.clone()
        } else {
            let refusal = model.names.claim(&format!("{stem}Refusal"));
            let _ = writeln!(
                out,
                "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub enum {refusal} {{"
            );
            let mut variants = Names::default();
            for variant in &action.refusals {
                doc(out, variant.when.as_deref());
                let name = variants.claim(&variant.code);
                let _ = writeln!(out, "{name},");
                variant_names.push(name);
            }
            out.push_str("}\n\n");
            let _ = writeln!(
                out,
                "impl {refusal} {{\npub fn code(self) -> engine::Code {{\nmatch self {{"
            );
            for (rule, variant) in action.refusals.iter().zip(variant_names) {
                let _ = writeln!(out, "Self::{variant} => {:?},", rule.code);
            }
            out.push_str("}\n}\n}\n");
            let returns = format!("Result<{output}, {refusal}>");
            refusal_name = Some(refusal);
            returns
        };
        let name = names.claim(&snake(&action.name));
        let params = parameters(&action.inputs, "&mut Tx<'_>", |part| {
            part_type(model, kinds, part)
        });
        action_names.push(CallNames {
            method: name.clone(),
            result: output,
            fields: field_names(&action.outputs),
            refusal: refusal_name,
        });
        doc(&mut actions, action.prose.first().map(String::as_str));
        let _ = writeln!(actions, "fn {name}(&self, {params}) -> {returns};");
    }
    actions.push_str("}\n\n");
    out.push_str(&actions);

    let mut names = Names::default();
    let mut query_names = Vec::new();
    let mut queries = String::from("pub trait Queries {\n");
    for query in &model.schema.queries {
        let stem = type_stem(&query.name);
        let row = output(model, kinds, &query.outputs, &stem, "Row", out);
        let returns = match query.shape {
            QueryShape::One => row.clone(),
            QueryShape::Optional => format!("{OPTION}<{row}>"),
            QueryShape::Many => format!("{VEC}<{row}>"),
        };
        let name = names.claim(&snake(&query.name));
        let params = parameters(&query.inputs, "&ReadTx<'_>", |part| {
            match model.query_input_view(part) {
                Some(view) => counted_type(part.count, format!("{view}<'_>")),
                None => part_type(model, kinds, part),
            }
        });
        query_names.push(CallNames {
            method: name.clone(),
            result: row,
            fields: field_names(&query.outputs),
            refusal: None,
        });
        doc(&mut queries, query.prose.first().map(String::as_str));
        let _ = writeln!(queries, "fn {name}(&self, {params}) -> {returns};");
    }
    queries.push_str("}\n");
    out.push_str(&queries);
    (action_names, query_names)
}

fn field_names(parts: &[Part]) -> Vec<String> {
    let mut names = Names::default();
    parts
        .iter()
        .map(|part| names.claim(&snake(&part.name)))
        .collect()
}

fn type_stem(name: &str) -> String {
    name.split('_').map(title).collect()
}

fn doc(out: &mut String, text: Option<&str>) {
    if let Some(line) = text.and_then(|text| text.lines().next()) {
        let _ = writeln!(out, "/// {line}");
    }
}

fn parameters(parts: &[Part], tx: &str, ty: impl Fn(&Part) -> String) -> String {
    let mut names = Names::default();
    let part_names: Vec<_> = parts
        .iter()
        .map(|part| names.claim(&snake(&part.name)))
        .collect();
    let tx_name = names.claim("tx");
    let mut params = format!("{tx_name}: {tx}");
    for (name, part) in part_names.into_iter().zip(parts) {
        let _ = write!(params, ", {name}: {}", ty(part));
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
            let fields = fields(model, kinds, parts, &mut Names::default());
            let fields: Vec<_> = parts
                .iter()
                .zip(fields)
                .map(|(part, (name, ty))| wire::Field {
                    key: part.name.clone(),
                    name,
                    ty,
                    optional: part.count == Count::Optional,
                    set: part.count == Count::Set,
                    default: None,
                    shape: (part.count == Count::Set).then(|| {
                        wire::wrap_shape("Set", &wire::type_shape(&model.atom(&part.ty, kinds)))
                    }),
                })
                .collect();
            wire::row(out, &name, "", &fields);
            name
        }
    }
}

fn fields(
    model: &Model<'_>,
    kinds: &[Kind<'_>],
    parts: &[Part],
    names: &mut Names,
) -> Vec<(String, String)> {
    parts
        .iter()
        .map(|part| {
            (
                names.claim(&snake(&part.name)),
                part_type(model, kinds, part),
            )
        })
        .collect()
}

fn part_type(model: &Model<'_>, kinds: &[Kind<'_>], part: &Part) -> String {
    counted_type(part.count, model.atom(&part.ty, kinds))
}

fn counted_type(count: Count, ty: String) -> String {
    match count {
        Count::One => ty,
        Count::Optional => format!("{OPTION}<{ty}>"),
        Count::Set | Count::Seq => format!("{VEC}<{ty}>"),
    }
}
