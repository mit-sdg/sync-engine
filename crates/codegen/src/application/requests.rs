use std::fmt::Write;

use composition::checked as c;

use super::{App, expressions::Body, stem, types::field_names};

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
        if !self
            .program
            .declarations
            .iter()
            .any(|d| matches!(d.body, c::Body::Request(_)))
        {
            out.push_str("pub static REQUESTS: &[Request] = &[];\n");
            return;
        }
        out.push_str(
            "impl Request {
            const fn new(name: &'static str, address: &'static str, errors: &'static [Code],
                         invoke: fn(&mut App, u64, u64, &Value) -> Reply<Value, Code>) -> Self {
                Self { name, address, errors, invoke }
            }
        }",
        );
        let mut registry = String::from("request_runtime::declare! {\n");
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
            let fields = self.input_fields(request);
            crate::wire::row(out, &input, "Clone, Debug, PartialEq, Eq", &fields);

            let mut body = Body::new(self);
            body.request = true;
            body.used.steps(&request.steps);
            body.answer = request.answer;
            let locals = request
                .inputs
                .iter()
                .map(|input| body.local(&input.local))
                .collect::<Vec<_>>();
            let mut steps = String::new();
            body.steps(&request.steps, true, &mut steps);
            let (cx, flow) = body.context_parameters();
            let destructure = fields
                .iter()
                .zip(&locals)
                .map(|(part, local)| super::types::initialize(&part.name, local))
                .collect::<Vec<_>>()
                .join(", ");
            let normalize = fields
                .iter()
                .filter(|field| field.set)
                .map(|field| {
                    let helper = if field.optional {
                        "normalize_optional_set"
                    } else {
                        "normalize_set"
                    };
                    format!("{}: runtime::{helper}", field.name)
                })
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                out,
                "fn request_{function}({cx}: &Cx<'_>, {flow}: &mut Flow, {input} {{ {destructure} }}: {input}) -> Result<RequestEnd<{answer}, Code>, Exit> {{"
            );
            out.push_str(&steps);
            out.push_str("}\n");
            let mut errors = Vec::new();
            for source in &request.errors {
                if !errors.contains(&source.code.as_str()) {
                    errors.push(source.code.as_str());
                }
            }
            let address = &request.address;
            let _ = writeln!(
                registry,
                "    {name}({input}, {answer}, {error}) => request_{function} {{\n        name: {:?},\n        address: {address:?},\n        errors: {errors:?},\n        normalize: [{normalize}],\n    }},",
                d.name
            );
        }
        registry.push_str("}\n");
        out.push_str(&registry);
    }

    fn input_fields(&self, request: &c::Request) -> Vec<crate::wire::Field> {
        let fields = field_names(request.inputs.iter().map(|input| input.part.as_str()));
        request
            .inputs
            .iter()
            .zip(fields)
            .map(|(input, name)| {
                let default = input.default.as_ref().map(|default| {
                    let mut body = Body::new(self);
                    body.wire = "_wire";
                    let expr = body.as_value(default, input.local.value);
                    format!("|_wire| Ok::<_, NotFound>({expr})")
                });
                self.types
                    .wire_field(&input.part, name, input.local.value, default)
            })
            .collect()
    }
}
