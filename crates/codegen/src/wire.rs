//! Generates the codecs for concept types.

use std::fmt::Write;

use crate::{
    classifications::{Kind, Stages},
    model::{MemberField, Model},
};

pub(crate) fn render(out: &mut String, model: &Model<'_>, kinds: &[Kind<'_>], module: &str) {
    let mut codecs = String::new();
    for kind in kinds {
        classification(&mut codecs, kind);
    }
    for stage in &model.stages {
        stage_codec(&mut codecs, model, stage);
    }
    if !codecs.is_empty() {
        let _ = writeln!(
            out,
            "mod {module} {{\nuse ::engine::wire::{{BadInput, Value, Wire, WireCx}};\n{codecs}}}\n"
        );
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Field {
    pub key: String,
    pub name: String,
    pub ty: String,
    pub optional: bool,
    pub set: bool,
    pub default: Option<String>,
    pub shape: Option<String>,
}

impl Field {
    pub(crate) fn shape(&self) -> String {
        self.shape.clone().unwrap_or_else(|| type_shape(&self.ty))
    }

    pub(crate) fn policy(&self) -> &'static str {
        match (self.default.is_some(), self.optional, self.set) {
            (false, false, false) => "required",
            (false, true, false) => "optional",
            (false, false, true) => "required_set",
            (false, true, true) => "optional_set",
            (true, _, false) => "defaulted",
            (true, false, true) => "defaulted_set",
            (true, true, true) => "defaulted_optional_set",
        }
    }
}

pub(crate) fn member_fields(fields: &[MemberField<'_>]) -> Vec<Field> {
    fields
        .iter()
        .map(|field| Field {
            key: field.ssf.name.clone(),
            name: field.name.clone(),
            ty: field.ty.clone(),
            optional: field.ssf.optional,
            set: false,
            default: None,
            shape: None,
        })
        .collect()
}

pub(crate) fn type_shape(ty: &str) -> String {
    format!("<{ty} as ::engine::wire::Wire>::shape()")
}

pub(crate) fn wrap_shape(wrapper: &str, shape: &str) -> String {
    format!("::engine::wire::Shape::{wrapper}(::std::boxed::Box::new({shape}))")
}

pub(crate) fn shape_fields(out: &mut String, fields: &[Field]) {
    for field in fields {
        let _ = writeln!(out, "({:?}, {}),", field.key, field.shape());
    }
}

pub(crate) fn row(out: &mut String, name: &str, derives: &str, fields: &[Field]) {
    out.push_str("::engine::wire_fields! {\n");
    row_fields(out, name, derives, fields);
}

pub(crate) fn stored_row(out: &mut String, name: &str, derives: &str, fields: &[Field]) {
    out.push_str("::engine::wire_fields! {\n        @stored;\n");
    row_fields(out, name, derives, fields);
}

fn row_fields(out: &mut String, name: &str, derives: &str, fields: &[Field]) {
    if !derives.is_empty() {
        let _ = writeln!(out, "        #[derive({derives})]");
    }
    let _ = writeln!(out, "        pub struct {name} {{");
    for field in fields {
        let default = field
            .default
            .as_ref()
            .map_or_else(String::new, |value| format!(", {value}"));
        let shape = field
            .shape
            .as_ref()
            .map_or_else(String::new, |value| format!(" => {value}"));
        let _ = writeln!(
            out,
            "            {}: {} => {}({:?}{default}){shape},",
            field.name,
            field.ty,
            field.policy(),
            field.key
        );
    }
    out.push_str("        }\n    }\n");
}

fn classification(out: &mut String, kind: &Kind<'_>) {
    let values: Vec<_> = kind.variants.iter().map(|(name, _)| *name).collect();
    let _ = writeln!(
        out,
        "impl Wire for super::{} {{\nfn shape() -> ::engine::wire::Shape {{ ::engine::wire::Shape::Classification(&{values:?}) }}\nfn encode(&self, _: &WireCx) -> Value {{\nlet name = match self {{",
        kind.name
    );
    for (name, variant) in &kind.variants {
        let _ = writeln!(out, "Self::{variant} => {name:?},");
    }
    out.push_str("};\nValue::String(name.into())\n}\nfn decode(value: &Value, _: &WireCx) -> Result<Self, BadInput> {\nmatch value {\nValue::String(name) => match name.as_str() {\n");
    for (name, variant) in &kind.variants {
        let _ = writeln!(out, "{name:?} => Ok(Self::{variant}),");
    }
    let expected = format!("{} classification", kind.ssf_name);
    let _ = writeln!(
        out,
        "_ => Err(BadInput::Expected({expected:?})),\n}},\n_ => Err(BadInput::Expected({expected:?})),\n}}\n}}\n}}"
    );
}

fn stage_codec(out: &mut String, model: &Model<'_>, stage: &Stages<'_>) {
    let variants: Vec<_> = stage
        .kind
        .variants
        .iter()
        .zip(&stage.blocks)
        .map(|((name, variant), block)| (name, variant, stage_fields(model, *block)))
        .collect();
    let _ = writeln!(
        out,
        "impl Wire for super::{} {{\nfn shape() -> ::engine::wire::Shape {{",
        stage.name
    );
    if variants.iter().any(|(_, _, fields)| !fields.is_empty()) {
        out.push_str("use super::*;\n");
    }
    out.push_str("::engine::wire::Shape::OneOf(vec![\n");
    for (name, _, fields) in &variants {
        let _ = writeln!(
            out,
            "::engine::wire::Shape::Row(vec![
            (\"kind\", ::engine::wire::Shape::Classification(&[{name:?}])),
            (\"fields\", ::engine::wire::Shape::Row(vec!["
        );
        shape_fields(out, fields);
        out.push_str("])),]),\n");
    }
    out.push_str("]) }\n");
    out.push_str("fn encode(&self, cx: &WireCx) -> Value {\nlet fields = match self {\n");
    for (_, variant, fields) in &variants {
        if fields.is_empty() {
            let _ = writeln!(out, "Self::{variant} => Value::Object(vec![]),");
        } else {
            let _ = writeln!(out, "Self::{variant} {{");
            for (i, field) in fields.iter().enumerate() {
                let _ = writeln!(out, "{}: member_{i},", field.name);
            }
            out.push_str("} => ");
            encode_object(out, fields, |i, _| format!("member_{i}"));
            out.push_str(",\n");
        }
    }
    out.push_str("};\nValue::Object(vec![(\"kind\".into(), Wire::encode(&self.kind(), cx)), (\"fields\".into(), fields)])\n}\n");
    let kind = &stage.kind.name;
    let _ = writeln!(
        out,
        "fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {{\nlet fields = value.required_field(\"fields\")?;\nfields.as_object()?;\nmatch super::{kind}::decode(value.required_field(\"kind\")?, cx)? {{"
    );
    for (_, variant, fields) in &variants {
        if fields.is_empty() {
            let _ = writeln!(out, "super::{kind}::{variant} => Ok(Self::{variant}),");
        } else {
            let _ = writeln!(out, "super::{kind}::{variant} => Ok(Self::{variant} {{");
            decode_fields(out, fields, "fields");
            out.push_str("}),\n");
        }
    }
    out.push_str("}\n}\nfn changed_on_reload(&self, reloaded: &Self, _cx: &WireCx) -> ::core::option::Option<BadInput> { match (self, reloaded) {\n");
    for (_, variant, fields) in &variants {
        reload_arm(out, variant, fields);
    }
    if variants.len() != 1 {
        out.push_str("_ => ::core::option::Option::Some(BadInput::ChangedValue(::std::any::type_name::<Self>())),\n");
    }
    out.push_str("} }\n}\n");
}

fn stage_fields(model: &Model<'_>, block: Option<usize>) -> Vec<Field> {
    block.map_or_else(Vec::new, |id| member_fields(&model.blocks[id].fields))
}

fn encode_object(out: &mut String, fields: &[Field], value: impl Fn(usize, &str) -> String) {
    out.push_str("Value::Object(vec![\n");
    for (i, field) in fields.iter().enumerate() {
        let expression = value(i, &field.name);
        let _ = writeln!(
            out,
            "({:?}.into(), Wire::encode({expression}, cx)),",
            field.key
        );
    }
    out.push_str("])\n");
}

fn decode_fields(out: &mut String, fields: &[Field], object: &str) {
    for field in fields {
        let value = if field.optional {
            format!("{object}.field({:?})?.unwrap_or(&Value::Null)", field.key)
        } else {
            format!("{object}.required_field({:?})?", field.key)
        };
        let _ = writeln!(
            out,
            "{}: ::engine::wire::stored_field(Wire::decode({value}, cx), cx, {:?})?,",
            field.name, field.key
        );
    }
}

pub(crate) fn reload_arm(out: &mut String, variant: &str, fields: &[Field]) {
    if fields.is_empty() {
        let _ = writeln!(
            out,
            "(Self::{variant}, Self::{variant}) => ::core::option::Option::None,"
        );
        return;
    }
    let pattern = |prefix: &str| {
        fields
            .iter()
            .enumerate()
            .map(|(index, field)| format!("{}: {prefix}_{index},", field.name))
            .collect::<String>()
    };
    let _ = writeln!(
        out,
        "(Self::{variant} {{ {} }}, Self::{variant} {{ {} }}) => {{",
        pattern("live"),
        pattern("reloaded")
    );
    for (index, field) in fields.iter().enumerate() {
        let _ = writeln!(out,
            "if let ::core::option::Option::Some(error) = live_{index}.changed_on_reload(reloaded_{index}, _cx) {{
                return ::core::option::Option::Some(BadInput::StoredField({:?}, ::std::boxed::Box::new(error)));
            }}", field.key
        );
    }
    out.push_str("::core::option::Option::None },\n");
}
