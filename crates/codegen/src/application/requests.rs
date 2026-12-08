use std::fmt::Write;

use composition::checked as c;

use super::{App, expressions::Body, stem, types::field_names};

impl App<'_> {
    pub(super) fn render_requests(&self, out: &mut String) {
        let after = if self.has_after {
            "self.run_after_with(next)"
        } else {
            "let _ = next; Vec::new()"
        };
        out.push_str("impl ::engine::Served for App {");
        let _ = writeln!(
            out,
            "fn run_after_with(&mut self, next: impl FnMut(&mut Store) -> Option<(u64, u64)>) -> Vec<AfterOutcome> {{ {after} }}"
        );
        out.push_str("
            fn sequences(&self) -> ::engine::CommitSequences { self.store.sequences() }
            fn set_commit_mode(&mut self, mode: ::engine::CommitMode) { self.store.set_commit_mode(mode); }
            fn sync(&mut self) -> Result<u64, Fault> { self.store.sync() }
            fn requests() -> &'static [::engine::Request<Self>] { &REQUESTS }
            fn stopped(&self) -> Option<&Fault> { self.stopped() }
            fn trace(&self, id: TraceId) -> Option<&Fault> { self.trace(id) }
        }
        impl App {
            pub fn dispatch(&mut self, address: &str, now: u64, seed: u64, input: &Value) -> Option<Reply<Value, Code>> {
                <Self as ::engine::Served>::requests().iter().find(|request| request.address == address).map(|request| request.run(self, now, seed, input))
            }
        }
        ");
        if !self
            .program
            .declarations
            .iter()
            .any(|d| matches!(d.body, c::Body::Request(_)))
        {
            out.push_str("pub static REQUESTS: ::std::sync::LazyLock<::std::boxed::Box<[::engine::Request<App>]>> =
                ::std::sync::LazyLock::new(|| ::std::boxed::Box::new([]));\n");
            return;
        }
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
            let mut committed_errors = Vec::new();
            for source in &request.errors {
                let code = source.code.as_str();
                if !errors.contains(&code) {
                    errors.push(code);
                }
                if source.origin == c::ErrorOrigin::CommitError && !committed_errors.contains(&code)
                {
                    committed_errors.push(code);
                }
            }
            let address = &request.address;
            let answer_shape = request
                .answer
                .and_then(|value| self.types.shape(value))
                .unwrap_or_else(|| format!("<{answer} as Wire>::shape()"));
            let writes = request.writes;
            let _ = writeln!(
                registry,
                "    {name}({input}, {answer}, {error}) => request_{function} {{\n        name: {:?},\n        address: {address:?},\n        errors: {errors:?},\n        committed_errors: {committed_errors:?},\n        answer: {answer_shape},\n        writes: {writes},\n        normalize: [{normalize}],\n    }},",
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
                let mut field =
                    self.types
                        .wire_field(&input.part, name, input.local.value, default);
                if field.optional || field.default.is_some() {
                    field.shape = Some(crate::wire::wrap_shape("Optional", &field.shape()));
                }
                field
            })
            .collect()
    }
}
