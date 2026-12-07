use std::fmt::Write;

use composition::checked as c;

use super::{
    App,
    expressions::{Body, missing, unescape},
    stem,
    types::field_names,
};

impl App<'_> {
    pub(super) fn render_requests(&self, out: &mut String) {
        out.push_str("pub struct Request {
            pub name: &'static str,
            pub address: &'static str,
            pub errors: &'static [Code],
            invoke: fn(&mut App, u64, u64, &Value) -> Reply<Value, Code>,
        }
        impl Request {
            pub fn run(&self, app: &mut App, now: u64, seed: u64, input: &Value) -> Reply<Value, Code> {
                (self.invoke)(app, now, seed, input)
            }
        }
        impl App {
            pub fn dispatch(&mut self, address: &str, now: u64, seed: u64, input: &Value) -> Option<Reply<Value, Code>> {
                REQUESTS.iter().find(|request| request.address == address).map(|request| request.run(self, now, seed, input))
            }
        }
        ");
        let mut registry = String::from("pub static REQUESTS: &[Request] = &[\n");
        for (index, d) in self.program.declarations.iter().enumerate() {
            let c::Body::Request(request) = &d.body else {
                continue;
            };
            let name = &self.names[index];
            let function = super::fragment(name);
            let stem = stem(function);
            let input = format!("{stem}Input");
            let answer = format!("{stem}Answer");
            let error = format!("{stem}Error");
            let ty = request
                .answer
                .map_or_else(|| "()".into(), |value| self.types.value(value));
            let _ = writeln!(out, "pub type {answer} = {ty};\npub type {error} = Code;");
            self.input_codec(request, &input, out);

            let mut body = Body::new(self);
            body.request = true;
            body.answer = request.answer;
            let locals = request
                .inputs
                .iter()
                .map(|input| body.local(&input.local))
                .collect::<Vec<_>>();
            let fields = field_names(request.inputs.iter().map(|input| input.part.as_str()));
            let destructure = fields
                .iter()
                .zip(&locals)
                .map(|(part, local)| {
                    if part == local {
                        local.clone()
                    } else {
                        format!("{part}: {local}")
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "impl App {{
                pub fn {name}(&mut self, now: u64, seed: u64, input: {input}) -> Reply<{answer}, {error}> {{
                    let cx = Cx {{ states: &self.states, concepts: &self.concepts, wire: &self.wire, after: &self.after }};
                    let result = self.store.flow(now, seed, |flow| {{
                        let result = request_{function}(&cx, flow, input);
                        request_end(flow, result)
                    }});
                    Reply::from_flow(result, |fault| record_trace(&mut self.traces, fault))
                }}
            }}
            fn request_{function}(cx: &Cx<'_>, flow: &mut Flow, {input} {{ {destructure} }}: {input}) -> Result<RequestEnd<{answer}, Code>, Exit> {{");
            body.steps(&request.steps, true, out);
            out.push_str("}\n");
            let _ = writeln!(out, "fn dispatch_{function}(app: &mut App, now: u64, seed: u64, input: &Value) -> Reply<Value, Code> {{
                let Ok(input) = {input}::decode(input, app.wire()) else {{ return Reply::Failed(\"BadInput\"); }};
                match app.{name}(now, seed, input) {{
                    Reply::Answered(answer) => Reply::Answered(answer.encode(app.wire())),
                    Reply::Failed(code) => Reply::Failed(code),
                    Reply::CommittedError(code) => Reply::CommittedError(code),
                    Reply::Faulted(trace) => Reply::Faulted(trace),
                }}
            }}");
            let mut errors = Vec::new();
            for source in &request.errors {
                if !errors.contains(&source.code.as_str()) {
                    errors.push(source.code.as_str());
                }
            }
            let address = unescape(&request.address);
            let _ = writeln!(
                registry,
                "Request {{ name: {:?}, address: {address:?}, errors: &{errors:?}, invoke: dispatch_{function} }},",
                d.name
            );
        }
        registry.push_str("];\n");
        out.push_str(&registry);
    }

    fn input_codec(&self, request: &c::Request, name: &str, out: &mut String) {
        let fields = field_names(request.inputs.iter().map(|input| input.part.as_str()));
        let _ = writeln!(
            out,
            "#[derive(Clone, Debug, PartialEq, Eq)]\npub struct {name} {{"
        );
        for (input, field) in request.inputs.iter().zip(&fields) {
            let _ = writeln!(out, "pub {field}: {},", self.types.value(input.local.value));
        }
        let _ = writeln!(
            out,
            "}}\nimpl Wire for {name} {{
            fn encode(&self, cx: &WireCx) -> Value {{
                Value::Object(vec!["
        );
        for (input, field) in request.inputs.iter().zip(&fields) {
            let _ = writeln!(out, "({:?}.into(), self.{field}.encode(cx)),", input.part);
        }
        out.push_str("])\n}\nfn decode(value: &Value, wire: &WireCx) -> Result<Self, BadInput> {\nvalue.as_object()?;\nOk(Self {\n");
        for (input, field) in request.inputs.iter().zip(&fields) {
            let part = &input.part;
            let value = if let Some(default) = &input.default {
                let mut body = Body::new(self);
                body.wire = "wire";
                let expr = body.as_value(default, input.local.value);
                let fallback = if expr.contains('?') {
                    format!("decode_default(|| Ok({expr}))?")
                } else {
                    expr
                };
                format!(
                    "match value.field({part:?})? {{
                    Some(value) => Wire::decode(value, wire)?,
                    None => {fallback},
                }}"
                )
            } else if missing(input.local.value) {
                format!("Wire::decode(value.field({part:?})?.unwrap_or(&Value::Null), wire)?")
            } else {
                format!("Wire::decode(value.required_field({part:?})?, wire)?")
            };
            let _ = writeln!(out, "{field}: {value},");
        }
        out.push_str("})\n}\n}\n");
    }
}
