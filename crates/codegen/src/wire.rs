//! Generates the codecs for concept types.

use std::fmt::Write;

use crate::{
    classifications::{Kind, Stages},
    model::{BlockKind, MemberField, Model},
};

pub(crate) fn render(
    out: &mut String,
    model: &Model<'_>,
    kinds: &[Kind<'_>],
    module: &str,
    parameters: &[String],
    signatures: &str,
) {
    let mut codecs = String::new();
    for parameter in parameters {
        identity(&mut codecs, parameter);
    }
    for (id, block) in model.blocks.iter().enumerate() {
        if matches!(block.kind, BlockKind::OwnedSet(_)) {
            identity(&mut codecs, &model.identities[id]);
        }
        if let Some(row) = &block.row {
            row_codec(&mut codecs, row, &member_fields(&block.fields));
        }
    }
    for kind in kinds {
        classification(&mut codecs, kind);
    }
    for stage in &model.stages {
        stage_codec(&mut codecs, model, stage);
    }
    codecs.push_str(signatures);
    if !codecs.is_empty() {
        let _ = writeln!(
            out,
            "mod {module} {{\nuse ::engine::wire::{{BadInput, Value, Wire, WireCx}};\n{codecs}}}\n"
        );
    }
}

pub(crate) type Field<'a> = (&'a str, &'a str, bool);

fn member_fields<'a>(fields: &'a [MemberField<'_>]) -> Vec<Field<'a>> {
    fields
        .iter()
        .map(|field| {
            (
                field.ssf.name.as_str(),
                field.name.as_str(),
                field.ssf.optional,
            )
        })
        .collect()
}

pub(crate) fn row_codec(out: &mut String, ty: &str, fields: &[Field<'_>]) {
    header(out, ty);
    encode_object(out, fields, |_, name| format!("&self.{name}"));
    out.push_str(
        "}\nfn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {\nOk(Self {\n",
    );
    decode_fields(out, fields, "value");
    out.push_str("})\n}\n}\n");
}

fn header(out: &mut String, ty: &str) {
    let _ = writeln!(
        out,
        "impl Wire for super::{ty} {{\nfn encode(&self, cx: &WireCx) -> Value {{"
    );
}

fn identity(out: &mut String, ty: &str) {
    header(out, ty);
    let _ = writeln!(
        out,
        "cx.encode_identity(self.0)\n}}\n\
        fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {{\n\
        cx.decode_kind::<Self>(value).map(Self)\n}}\n}}\n\
        impl From<super::{ty}> for ::engine::Ref {{\n\
        fn from(id: super::{ty}) -> Self {{ id.0 }}\n}}"
    );
}

fn classification(out: &mut String, kind: &Kind<'_>) {
    let _ = writeln!(
        out,
        "impl Wire for super::{} {{\nfn encode(&self, _: &WireCx) -> Value {{\nlet name = match self {{",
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
    let variants = stage.kind.variants.iter().zip(&stage.blocks);
    let _ = writeln!(
        out,
        "impl Wire for super::{} {{\nfn encode(&self, cx: &WireCx) -> Value {{\nlet fields = match self {{",
        stage.name
    );
    for ((_, variant), block) in variants.clone() {
        let fields = stage_fields(model, *block);
        if fields.is_empty() {
            let _ = writeln!(out, "Self::{variant} => Value::Object(vec![]),");
        } else {
            let _ = writeln!(out, "Self::{variant} {{");
            for (i, (_, field, _)) in fields.iter().enumerate() {
                let _ = writeln!(out, "{field}: member_{i},");
            }
            out.push_str("} => ");
            encode_object(out, &fields, |i, _| format!("member_{i}"));
            out.push_str(",\n");
        }
    }
    out.push_str("};\nValue::Object(vec![(\"kind\".into(), Wire::encode(&self.kind(), cx)), (\"fields\".into(), fields)])\n}\n");
    let kind = &stage.kind.name;
    let _ = writeln!(
        out,
        "fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {{\nlet fields = value.required_field(\"fields\")?;\nfields.as_object()?;\nmatch super::{kind}::decode(value.required_field(\"kind\")?, cx)? {{"
    );
    for ((_, variant), block) in variants {
        let fields = stage_fields(model, *block);
        if fields.is_empty() {
            let _ = writeln!(out, "super::{kind}::{variant} => Ok(Self::{variant}),");
        } else {
            let _ = writeln!(out, "super::{kind}::{variant} => Ok(Self::{variant} {{");
            decode_fields(out, &fields, "fields");
            out.push_str("}),\n");
        }
    }
    out.push_str("}\n}\n}\n");
}

fn stage_fields<'a>(model: &'a Model<'_>, block: Option<usize>) -> Vec<Field<'a>> {
    block.map_or_else(Vec::new, |id| member_fields(&model.blocks[id].fields))
}

fn encode_object(out: &mut String, fields: &[Field<'_>], value: impl Fn(usize, &str) -> String) {
    out.push_str("Value::Object(vec![\n");
    for (i, &(name, field, _)) in fields.iter().enumerate() {
        let expression = value(i, field);
        let _ = writeln!(out, "({name:?}.into(), Wire::encode({expression}, cx)),");
    }
    out.push_str("])\n");
}

fn decode_fields(out: &mut String, fields: &[Field<'_>], object: &str) {
    for &(name, field, optional) in fields {
        let value = if optional {
            format!("{object}.field({name:?})?.unwrap_or(&Value::Null)")
        } else {
            format!("{object}.required_field({name:?})?")
        };
        let _ = writeln!(out, "{field}: Wire::decode({value}, cx)?,");
    }
}
