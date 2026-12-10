use std::fmt::Write;

use composition::checked as c;

use super::{App, expressions::Body, reactions::TriggerCall};
use crate::{model::bare, names::identifier};

impl App<'_> {
    pub(super) fn enqueue_after(
        &self,
        ids: &[c::DeclarationId],
        trigger: &TriggerCall<'_>,
        when: &[c::DeclarationId],
        out: &mut String,
    ) {
        for (index, id) in ids.iter().enumerate() {
            let declaration = &self.program.declarations[id.0];
            let c::Body::Reaction(reaction) = &declaration.body else {
                continue;
            };
            let variant = identifier(&declaration.name);
            let mut body = Body::new(self);
            for local in &reaction.locals {
                body.used.keep(local.id);
            }

            let _ = writeln!(out, "if !cx.after.enqueue(flow, AfterRun::{variant} {{");
            for (local, value) in
                reaction
                    .locals
                    .iter()
                    .zip(self.trigger_args(*id, trigger, &ids[index + 1..], when))
            {
                let field = body.local(local);
                let _ = writeln!(out, "{},", super::types::initialize(&field, &value));
            }
            out.push_str("}) { return Call::Faulted; }\n");
        }
    }

    pub(super) fn render_after(&self, out: &mut String) {
        let mut shape = String::from(
            "fn shape() -> ::engine::wire::Shape { ::engine::wire::Shape::OneOf(vec![\n",
        );
        let mut describe =
            String::from("fn describe() -> Vec<::engine::persistence::AfterPayload> { vec![\n");
        let mut reload = String::from(
            "fn changed_on_reload(&self, _reloaded: &Self, _cx: &WireCx) -> Option<BadInput> { match (self, _reloaded) {\n",
        );
        let mut variants = 0;
        let mut names = String::from("pub fn reaction(&self) -> &'static str { match *self {\n");
        let mut encode = String::from("fn encode(&self, cx: &WireCx) -> Value { match self {\n");
        let mut decode = String::from(
            "fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
            let (reaction, payload) = ::engine::wire::read_after_envelope(value, cx, Self::PAYLOAD_VERSION)?;
            match reaction {\n",
        );
        let mut run = String::from("fn run_after_payload(cx: &Cx<'_>, flow: &mut Flow<'static>, run: &AfterRun) -> Result<(), Exit> {
            match run {\n");
        let _ = writeln!(
            out,
            "#[derive(Clone, Debug, PartialEq, Eq)]\npub enum AfterRun {{"
        );
        for (index, d) in self.program.declarations.iter().enumerate() {
            let c::Body::Reaction(reaction) = &d.body else {
                continue;
            };
            if !matches!(reaction.trigger, c::Trigger::After(_)) {
                continue;
            }
            variants += 1;
            let variant = identifier(&d.name);
            let method = bare(&self.names[index]);
            let mut body = Body::new(self);
            for local in &reaction.locals {
                body.used.keep(local.id);
            }
            let fields: Vec<_> = reaction
                .locals
                .iter()
                .map(|local| body.local(local))
                .collect();
            let pattern = fields.join(", ");
            let _ = writeln!(out, "{variant} {{");
            let _ = writeln!(names, "Self::{variant} {{ .. }} => {:?},", d.name);
            let _ = writeln!(
                encode,
                "Self::{variant} {{ {pattern} }} => ::engine::wire::after_envelope({:?}, Self::PAYLOAD_VERSION, [",
                d.name
            );
            let _ = writeln!(decode, "{:?} => Ok(Self::{variant} {{", d.name);
            let payload: Vec<_> = reaction
                .locals
                .iter()
                .zip(&fields)
                .map(|(local, field)| {
                    self.types
                        .wire_field(&local.name, field.clone(), local.value, None)
                })
                .collect();
            let _ = writeln!(
                shape,
                "::engine::wire::Shape::Row(vec![
                (\"reaction\", ::engine::wire::Shape::Classification(&[{:?}])),
                (\"version\", ::engine::wire::Shape::Integer),
                (\"payload\", ::engine::wire::Shape::Row(vec![",
                d.name
            );
            crate::wire::shape_fields(&mut shape, &payload);
            shape.push_str("])),]),\n");
            let _ = writeln!(
                describe,
                "::engine::persistence::AfterPayload {{
                reaction: {:?}.into(), version: Self::PAYLOAD_VERSION, fields: vec![",
                d.name
            );
            for local in &reaction.locals {
                let ty = self.payload_type(local.value);
                let _ = writeln!(describe, "({:?}.into(), {ty}),", local.name);
            }
            describe.push_str("], },\n");
            crate::wire::reload_arm(&mut reload, &variant, &payload);
            for field in &payload {
                let key = &field.key;
                let name = &field.name;
                let _ = writeln!(out, "{name}: {},", field.ty);
                let _ = writeln!(encode, "({key:?}, {name}.encode(cx)),");
                let _ = writeln!(
                    decode,
                    "{name}: ::engine::wire::stored_field(::engine::wire::{}(&payload, cx, {key:?}), cx, {key:?})?,",
                    field.policy()
                );
            }
            out.push_str("},\n");
            encode.push_str("]),\n");
            decode.push_str("}),\n");
            let args: String = fields
                .iter()
                .zip(&reaction.locals)
                .map(|(field, local)| {
                    if body.copy(local.value) {
                        format!(", *{field}")
                    } else {
                        format!(", runtime::owned({field})")
                    }
                })
                .collect();
            let dispatch = super::reactions::execute_cases(method, "cases", reaction);
            let _ = writeln!(run, "AfterRun::{variant} {{ {pattern} }} => flow.in_reaction({:?}, |flow| {{
                let cases = select_{method}(cx, flow{args}).map_err(|error| runtime::selection_fault(flow, error))?;
                {dispatch}
            }}),", d.name);
        }
        if !self.has_after {
            run.clear();
            reload =
                "fn changed_on_reload(&self, _: &Self, _: &WireCx) -> Option<BadInput> { match *self {".into();
            encode = "fn encode(&self, _: &WireCx) -> Value { match *self {".into();
            decode = "fn decode(_: &Value, _: &WireCx) -> Result<Self, BadInput> {
                Err(BadInput::Expected(\"known after reaction\"))
            }"
            .into();
        }
        if self.has_after {
            decode.push_str("_ => Err(BadInput::Expected(\"known after reaction\")),\n}\n}\n");
        }
        if variants > 1 {
            reload
                .push_str("_ => Some(BadInput::ChangedValue(::std::any::type_name::<Self>())),\n");
        }
        let _ = writeln!(
            out,
            "}}
            impl AfterRun {{
                pub const PAYLOAD_VERSION: u64 = 1;
                {names}}}}}
                {describe}] }}
            }}
            impl Wire for AfterRun {{
                {shape}]) }}
                {encode}}}}}
                {decode}
                {reload}}}}}
            }}
        "
        );
        out.push_str("pub use runtime::AfterOutcome;\npub use runtime::FailedAfter;\ntype AfterQueue = runtime::AfterQueue<AfterRun>;\n");
        if self.has_after {
            let _ = writeln!(out, "{run}}}}}");
            out.push_str(include_str!("after_queue.rs.txt"));
        } else {
            out.push_str("impl App {
                pub fn pending_after(&mut self) -> Result<Vec<AfterRun>, Fault> { self.stopped().cloned().map_or_else(|| Ok(Vec::new()), Err) }
                pub fn failed_after(&self) -> Result<Vec<FailedAfter>, Fault> { self.after.failed(&self.store) }
                pub fn run_after(&mut self, _now: u64, _seed: u64) -> Vec<AfterOutcome> { Vec::new() }
            }");
        }
    }
}

impl App<'_> {
    fn payload_type(&self, value: c::Value) -> String {
        let text = |name: &str| format!("Value::String({name:?}.into())");
        let list = |parts: &[String]| format!("Value::List(vec![{}])", parts.join(", "));
        let shape = match &self.program.types[value.ty.0] {
            c::Type::Unit => text("unit"),
            c::Type::Scalar(scalar) => text(match scalar {
                c::Scalar::Flag => "flag",
                c::Scalar::Instant => "instant",
                c::Scalar::Number => "number",
                c::Scalar::Text => "text",
            }),
            c::Type::Value(name) => list(&[
                text("value"),
                text(name),
                format!(
                    "Value::Integer(<{} as Wire>::NORMALIZATION_VERSION.into())",
                    self.value_type(name)
                ),
            ]),
            c::Type::Classification { concept, name } => {
                let (_, variants) = self.classification(concept, name);
                list(&[
                    text("classification"),
                    text(concept),
                    text(name),
                    list(
                        &variants
                            .iter()
                            .map(|(name, _)| text(name))
                            .collect::<Vec<_>>(),
                    ),
                ])
            }
            c::Type::Identity(identities) => {
                let mut origins: Vec<_> = identities.iter().map(super::types::origin).collect();
                origins.sort();
                list(&[
                    text("identity"),
                    list(&origins.iter().map(|name| text(name)).collect::<Vec<_>>()),
                ])
            }
            c::Type::List { element, order } => list(&[
                text(match order {
                    c::ListOrder::Set => "set",
                    c::ListOrder::Sequence | c::ListOrder::Rows => "seq",
                }),
                self.payload_type(*element),
            ]),
            c::Type::Row { fields, .. } => list(&[
                text("row"),
                list(
                    &fields
                        .iter()
                        .map(|field| list(&[text(&field.name), self.payload_type(field.value)]))
                        .collect::<Vec<_>>(),
                ),
            ]),
        };
        match value.presence {
            c::Presence::Present => shape,
            c::Presence::MaybeMissing => list(&[text("optional"), shape]),
        }
    }
}
