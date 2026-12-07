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
                    self.run_request(now, seed, input, request_{function})
                }}
            }}
            fn request_{function}(cx: &Cx<'_>, flow: &mut Flow, {input} {{ {destructure} }}: {input}) -> Result<RequestEnd<{answer}, Code>, Exit> {{");
            for (input, local) in request.inputs.iter().zip(&locals) {
                if body.is_set(input.local.value) {
                    let value = if missing(input.local.value) {
                        format!("{local}.map(normalize_set)")
                    } else {
                        format!("normalize_set({local})")
                    };
                    let _ = writeln!(out, "let {local} = {value};");
                }
            }
            body.steps(&request.steps, true, out);
            out.push_str("}\n");
            let mut errors = Vec::new();
            for source in &request.errors {
                if !errors.contains(&source.code.as_str()) {
                    errors.push(source.code.as_str());
                }
            }
            let address = unescape(&request.address);
            let _ = writeln!(
                registry,
                "Request {{ name: {:?}, address: {address:?}, errors: &{errors:?}, invoke: |app, now, seed, input| dispatch_request(app, now, seed, input, App::{name}) }},",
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
            let body = Body::new(self);
            let decode = if body.is_set(input.local.value) {
                if missing(input.local.value) {
                    "decode_optional_set"
                } else {
                    "decode_set"
                }
            } else {
                "Wire::decode"
            };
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
                    Some(value) => {decode}(value, wire)?,
                    None => {fallback},
                }}"
                )
            } else if missing(input.local.value) {
                format!("{decode}(value.field({part:?})?.unwrap_or(&Value::Null), wire)?")
            } else {
                format!("{decode}(value.required_field({part:?})?, wire)?")
            };
            let _ = writeln!(out, "{field}: {value},");
        }
        out.push_str("})\n}\n}\n");
    }
}
