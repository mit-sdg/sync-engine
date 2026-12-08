//! Renders static dispatch from a checked app and its compositions.

mod after;
mod bindings;
mod calls;
mod direct;
mod expressions;
mod input;
mod reactions;
mod requests;
mod selection;

mod steps;
mod types;
mod views;

use std::{collections::HashMap, fmt::Write};

use composition::checked as c;
use concept::schema::Schema;

use crate::{
    names::{Names, identifier, module, snake, title},
    render::{self, Interface},
};

pub use input::{app_file, build_app, flow_tree};

struct Instance<'a> {
    ssf: &'a app::Instance,
    schema: &'a Schema,
    interface: &'a Interface,
    action_calls: Vec<(String, String)>,
    query_calls: Vec<String>,
    name: String,
    module: String,
}

struct App<'a> {
    instances: Vec<Instance<'a>>,
    program: &'a c::Composition,
    names: Vec<String>,
    types: types::Types<'a>,
    has_after: bool,
}

fn rust(name: &str) -> String {
    identifier(&snake(name))
}

fn fragment(name: &str) -> &str {
    match name {
        "_self" | "_super" | "_crate" => &name[1..],
        _ => crate::model::bare(name),
    }
}

fn stem(name: &str) -> String {
    name.split('_').map(title).collect()
}

impl App<'_> {
    fn instance(&self, name: &str) -> &Instance<'_> {
        // Only checked instance references reach the renderer.
        &self.instances[self
            .instances
            .iter()
            .position(|i| i.ssf.name.text == name)
            .unwrap_or(self.instances.len())]
    }

    fn name(&self, id: c::DeclarationId) -> &str {
        &self.names[id.0]
    }
}

/// Generates the includable application from matching checked models.
pub fn generate_app(
    schemas: &HashMap<String, Schema>,
    app: &app::App,
    program: &c::Composition,
) -> String {
    let mut interfaces = HashMap::new();
    for instance in &app.instances {
        let name = &instance.concept.text;
        interfaces
            .entry(name.clone())
            .or_insert_with(|| render::render(&schemas[name]).1);
    }
    render_app(schemas, &interfaces, app, program)
}

fn render_app(
    schemas: &HashMap<String, Schema>,
    interfaces: &HashMap<String, Interface>,
    app: &app::App,
    program: &c::Composition,
) -> String {
    let mut names = Names::default();
    names.claim("computing");
    let mut instances: Vec<_> = app
        .instances
        .iter()
        .map(|ssf| {
            let schema = &schemas[&ssf.concept.text];
            Instance {
                ssf,
                schema,
                interface: &interfaces[&ssf.concept.text],
                name: names.claim(&snake(&ssf.name.text)),
                module: format!("crate::{}", module(&ssf.concept.text)),
                action_calls: Vec::new(),
                query_calls: Vec::new(),
            }
        })
        .collect();
    let mut names = Names::default();
    for name in [
        "start",
        "start_with_origin_aliases",
        "start_with_aliases",
        "schema_description",
        "snapshot",
        "checkpoint",
        "log_growth",
        "stopped",
        "run_after",
        "without_reactions",
        "read_view",
        "run_request",
        "wire",
        "trace",
        "dispatch",
        "pending_after",
        "failed_after",
    ] {
        names.claim(name);
    }
    let names: Vec<_> = program
        .declarations
        .iter()
        .map(|d| names.claim(&snake(&d.name)))
        .collect();
    let mut functions = Names::default();
    for (declaration, name) in program.declarations.iter().zip(&names) {
        let stem = fragment(name);
        match declaration.body {
            c::Body::Request(_) => {
                functions.claim(&format!("request_{stem}"));
            }
            c::Body::View(_) => {
                functions.claim(&format!("view_{stem}"));
            }
            c::Body::Reaction(_) => {
                functions.claim(&format!("select_{stem}"));
                functions.claim(&format!("then_{stem}"));
            }
            _ => {}
        }
    }
    for i in &mut instances {
        let instance = fragment(&i.name);
        i.action_calls = i
            .interface
            .actions
            .iter()
            .map(|action| {
                let method = fragment(&action.method);
                let call = functions.claim(&format!("{instance}_call_{method}"));
                let checked = functions.claim(&format!("{call}_checked"));
                (call, checked)
            })
            .collect();
        i.query_calls = i
            .interface
            .queries
            .iter()
            .map(|query| {
                let method = fragment(&query.method);
                functions.claim(&format!("{instance}_query_{method}"))
            })
            .collect();
    }
    let mut app = App {
        instances,
        program,
        names,
        types: types::Types::default(),
        has_after: program.declarations.iter().any(|declaration| {
            matches!(
                declaration.body,
                c::Body::Reaction(c::Reaction {
                    trigger: c::Trigger::After(_),
                    ..
                })
            )
        }),
    };
    app.types = types::Types::new(&app);
    let mut out = String::new();
    app.types.render(&app, &mut out);
    app.state(&mut out);
    app.render_calls(&mut out);
    app.render_reactions(&mut out);
    app.render_views(&mut out);
    app.render_requests(&mut out);
    app.render_entries(&mut out);
    app.render_after(&mut out);
    format!("// Generated application.\nmod generated_app {{
        #[allow(unused_imports)]
        use ::engine::{{application as runtime, Call, Code, EntropyUnavailable, Failure, Fault, Flow, Ref, Reply, RequestEnd, Store, TraceId, wire::{{BadInput, Value, Wire, WireCx}}}};
        #[allow(unused_imports)]
        use runtime::Exit;
        pub use runtime::{{Aliases, NotFound, OriginAlias}};
        use ::engine::persistence::{{Journal, LoadError, LogGrowth, SchemaDescription, Snapshot}};
        {out}
    }}\npub use generated_app::*;\n")
}

impl App<'_> {
    fn stored_kinds(&self, out: &mut String) {
        for instance in &self.instances {
            for (set, ty) in instance
                .schema
                .sets
                .iter()
                .zip(&instance.interface.identities)
            {
                let origins = if set.owner == concept::schema::Owner::Concept {
                    vec![format!("{}.{}", instance.ssf.name.text, set.name)]
                } else {
                    let Some(binding) = instance
                        .ssf
                        .bindings
                        .iter()
                        .find(|binding| binding.parameter.text == crate::model::member(set))
                    else {
                        continue;
                    };
                    binding
                        .types
                        .iter()
                        .map(|ty| format!("{}.{}", ty.instance.text, ty.set))
                        .collect()
                };
                let _ = writeln!(
                    out,
                    "wire.set_stored_kind::<{}::{ty}>({:?}, &{origins:?}).map_err(|_| Fault::execution(\"stored identity kind\"))?;",
                    instance.module, instance.ssf.name.text,
                );
            }
        }
    }

    fn context(&self) -> &'static str {
        if self.has_after {
            "Cx { states: &self.states, concepts: &self.concepts, wire: &self.wire, after: &self.after }"
        } else {
            "Cx { states: &self.states, concepts: &self.concepts, wire: &self.wire }"
        }
    }

    fn state(&self, out: &mut String) {
        out.push_str("pub struct Concepts {\npub computing: crate::Computing,\n");
        for i in &self.instances {
            let _ = writeln!(
                out,
                "pub {}: {}::{},",
                i.name,
                i.module,
                identifier(&i.schema.concept)
            );
        }
        out.push_str("}\npub struct Initial {\n");
        for i in &self.instances {
            if i.needs_initial() {
                let _ = writeln!(out, "pub {}: {}::Initial,", i.name, i.module);
            }
        }
        out.push_str("}\nstruct States {\n");
        for i in &self.instances {
            let _ = writeln!(out, "{}: {}::State,", i.name, i.module);
        }
        let cx_after = if self.has_after {
            ", after: &'a AfterQueue"
        } else {
            ""
        };
        let app_after = if self.has_after {
            ", after: AfterQueue"
        } else {
            ""
        };
        let _ = writeln!(out, "}}\nstruct Cx<'a> {{ states: &'a States, concepts: &'a Concepts, wire: &'a WireCx{cx_after} }}
            pub struct App {{ store: Store, states: States, concepts: Concepts, wire: WireCx{app_after}, traces: runtime::Traces }}");
        for i in &self.instances {
            let _ = writeln!(
                out,
                "#[doc = \"Implement {0}::Actions and {0}::Queries for {0}::{1}.\"]\nconst _: fn() = || {{ fn concept<T: {0}::Actions + {0}::Queries>() {{}} concept::<{0}::{1}>(); }};",
                i.module,
                identifier(&i.schema.concept)
            );
        }
        out.push_str("#[doc = \"Implement Computations and CodeViews for crate::Computing.\"]\nconst _: fn() = || { fn computing<T: Computations + CodeViews>() {} computing::<crate::Computing>(); };\n");
        let initial_arg = if self.instances.iter().any(Instance::needs_initial) {
            "initial"
        } else {
            "_initial"
        };
        let _ = writeln!(out, "impl App {{
            pub fn start(initial: Initial, concepts: Concepts, now: u64, seed: u64, entropy: impl FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + 'static, journal: Option<Box<dyn Journal>>) -> Result<Self, Fault> {{
                Self::start_with_aliases(initial, concepts, now, seed, entropy, journal, Aliases::default())
            }}
            pub fn start_with_origin_aliases(initial: Initial, concepts: Concepts, now: u64, seed: u64, entropy: impl FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + 'static, origins: &[OriginAlias<'_>]) -> Result<Self, Fault> {{
                Self::start_with_aliases(initial, concepts, now, seed, entropy, None, Aliases {{ origins, stored: &[] }})
            }}
            pub fn start_with_aliases({initial_arg}: Initial, concepts: Concepts, now: u64, seed: u64, entropy: impl FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + 'static, journal: Option<Box<dyn Journal>>, aliases: Aliases<'_>) -> Result<Self, Fault> {{
                let mut store = Store::with_entropy(entropy)?;
                let states = States {{");
        for i in &self.instances {
            let initial = if i.needs_initial() {
                format!(", initial.{}", i.name)
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                "{}: {}::State::new(&mut store{initial})?,",
                i.name, i.module
            );
        }
        out.push_str("};\n");
        out.push_str("let after = runtime::AfterQueue::<AfterRun>::new(&mut store)?;\n");
        out.push_str("let mut wire = WireCx::default();\n");
        for i in &self.instances {
            let _ = writeln!(
                out,
                "states.{0}.persist(&mut store, {1:?});
                for (set, origin) in states.{0}.wire_origins() {{ runtime::register_origin(&mut wire, &format!(\"{{}}.{{set}}\", {1:?}), origin, &aliases)?; }}",
                i.name, i.ssf.name.text
            );
        }
        out.push_str("after.persist(&mut store, &mut wire)?;\n");
        self.types.kinds(out);
        out.push_str("if let Some(journal) = journal {\n");
        self.stored_kinds(out);
        out.push_str("store = store.open_journal(journal, &wire, Self::schema_description(), &aliases.stored_names())?;
        }\n");
        if !self.program.graph.started.is_empty() {
            let after = if self.has_after {
                ", after: &after"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "let cx = &Cx {{ states: &states, concepts: &concepts, wire: &wire{after} }};"
            );
        }
        out.push_str("store.startup(now, seed, |");
        out.push_str(if self.program.graph.started.is_empty() {
            "_flow"
        } else {
            "flow"
        });
        out.push_str("| {\n");
        self.dispatch_reactions("startup", &self.program.graph.started, None, out);
        out.push_str("Ok(())\n}).map_err(|error| match error { Failure::Fault(fault) => fault, Failure::Refused(code) => Fault::execution(code) })?;\n");
        let after = if self.has_after { ", after" } else { "" };
        let _ = writeln!(out, "Ok(Self {{ store, states, concepts, wire{after}, traces: runtime::Traces::default() }})\n}}
            pub fn wire(&self) -> &WireCx {{ &self.wire }}
            pub fn trace(&self, id: TraceId) -> Option<&Fault> {{ self.traces.get(id) }}
            pub fn snapshot(&self) -> Result<Snapshot, LoadError> {{ self.store.snapshot(&self.wire) }}
            pub fn log_growth(&self) -> Option<LogGrowth> {{ self.store.log_growth() }}
            pub fn checkpoint(&mut self) -> Result<(), Fault> {{ self.store.checkpoint() }}
            pub fn stopped(&self) -> Option<&Fault> {{ self.store.stopped() }}
            pub fn schema_description() -> SchemaDescription {{
                let mut schema = SchemaDescription::default();");
        for i in &self.instances {
            let _ = writeln!(
                out,
                "{}::State::describe(&mut schema, {:?});",
                i.module, i.ssf.name.text
            );
        }
        for i in &self.instances {
            for binding in &i.ssf.bindings {
                let name = format!("{}.{}", i.ssf.name.text, binding.parameter.text);
                let _ = writeln!(out, "schema.parameters.push(({name:?}.into(), vec![");
                for ty in &binding.types {
                    let origin = format!("{}.{}", ty.instance.text, ty.set);
                    let _ = writeln!(out, "{origin:?}.into(),");
                }
                out.push_str("]));\n");
            }
        }
        out.push_str("runtime::AfterQueue::<AfterRun>::describe(&mut schema);\n");
        out.push_str("schema\n}\n}");
    }
}

impl Instance<'_> {
    fn needs_initial(&self) -> bool {
        self.schema
            .singletons
            .iter()
            .any(|row| crate::state::needs_initial(&row.count, row.fields.iter()))
    }
}

impl App<'_> {
    fn render_entries(&self, out: &mut String) {
        let context = self.context();
        if self
            .program
            .declarations
            .iter()
            .any(|d| matches!(d.body, c::Body::Request(_)))
        {
            let _ = writeln!(out, "type RunRequest<I, A> = fn(&Cx<'_>, &mut Flow, I) -> Result<RequestEnd<A, Code>, Exit>;
            impl App {{
                fn run_request<I, A, B>(&mut self, name: &str, now: u64, seed: u64, input: I, run: RunRequest<I, A>, answer: impl FnOnce(A, &WireCx, &Flow) -> B) -> Reply<B, Code> {{
                    let cx = {context};
                    let result = self.store.named_flow(name, now, seed, |flow| {{
                        let result = run(&cx, flow, input);
                        match runtime::request_end(flow, result)? {{
                            RequestEnd::Answer(value) => Ok(RequestEnd::Answer(answer(value, cx.wire, flow))),
                            RequestEnd::CommitError(code) => Ok(RequestEnd::CommitError(code)),
                        }}
                    }});
                    Reply::from_flow(result, |fault| self.traces.record(fault, now, seed))
                }}
            }}
            mod request_runtime {{ use super::*; pub(super) fn dispatch<I: Wire, A: Wire>(app: &mut App, name: &str, now: u64, seed: u64, input: &Value, run: RunRequest<I, A>) -> Reply<Value, Code> {{
                if let Some(fault) = app.stopped().cloned() {{
                    return Reply::Faulted(app.traces.record(fault, now, seed));
                }}
                let Ok(input) = I::decode(input, app.wire()) else {{ return Reply::Failed(\"BadInput\") }};
                app.run_request(name, now, seed, input, run, runtime::encode_answer)
            }}");
            out.push_str(include_str!("application/request_methods.rs.txt"));
            out.push_str("}\n");
        }
        if self
            .program
            .declarations
            .iter()
            .any(|d| matches!(d.body, c::Body::View(_)))
        {
            let _ = writeln!(out, "impl App {{
                fn read_view<T>(&mut self, now: u64, read: impl FnOnce(&Cx<'_>, &Flow) -> Result<T, NotFound>) -> Result<T, NotFound> {{
                    let cx = {context};
                    self.store.read(now, |flow| read(&cx, flow)).map_err(|error| match error {{
                        Failure::Refused(error) => error,
                        Failure::Fault(fault) => fault.into(),
                    }})
                }}
            }}");
        }
    }
}
