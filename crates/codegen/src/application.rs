//! Renders static dispatch from a checked app and its compositions.

mod after;
mod calls;
mod direct;
mod expressions;
mod input;
mod reactions;
mod requests;
mod selection;
mod source;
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
    interface: Interface,
    action_calls: Vec<(String, String)>,
    query_calls: Vec<String>,
    name: String,
    module: String,
}

struct App<'a> {
    instances: Vec<Instance<'a>>,
    program: &'a c::Composition,
    names: Vec<String>,
    types: types::Types,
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
                interface: render::render(schema).1,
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
    };
    app.types = types::Types::new(&app);
    let mut out = String::new();
    app.types.render(&app, &mut out);
    app.state(&mut out);
    app.render_calls(&mut out);
    app.render_reactions(&mut out);
    app.render_views(&mut out);
    app.render_requests(&mut out);
    app.render_after(&mut out);
    let mut prelude = source::prelude(&out);
    if !program.declarations.iter().any(|declaration| {
        matches!(
            declaration.body,
            c::Body::Reaction(c::Reaction {
                trigger: c::Trigger::After(_),
                ..
            })
        )
    }) {
        prelude = prelude.replace(", after: &self.after", "");
        out = out
            .replace(", after: &self.after", "")
            .replace(", after: &'a AfterQueue", "")
            .replace(", after: AfterQueue", "")
            .replace("let after = AfterQueue::new(&mut store)?;\n", "")
            .replace(", after: &after", "")
            .replace(", after, traces:", ", traces:");
    }
    format!(
        "// Generated application.\nmod generated_app {{\n{prelude}\n{out}}}\npub use generated_app::*;\n"
    )
}

impl App<'_> {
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
        out.push_str("}\nstruct Cx<'a> { states: &'a States, concepts: &'a Concepts, wire: &'a WireCx, after: &'a AfterQueue }\n");
        out.push_str("pub struct OriginAlias<'a> { pub current: &'a str, pub original: &'a str }\npub struct App { store: Store, states: States, concepts: Concepts, wire: WireCx, after: AfterQueue, traces: Vec<Fault> }\n");
        for i in &self.instances {
            let _ = writeln!(
                out,
                "#[doc = \"Implement {0}::Actions and {0}::Queries for {0}::{1}.\"]\nconst _: fn() = || {{ fn concept<T: {0}::Actions + {0}::Queries>() {{}} concept::<{0}::{1}>(); }};",
                i.module,
                identifier(&i.schema.concept)
            );
        }
        out.push_str("#[doc = \"Implement Computations and CodeViews for crate::Computing.\"]\nconst _: fn() = || { fn computing<T: Computations + CodeViews>() {} computing::<crate::Computing>(); };\n");
        let state_start = out.len();
        out.push_str("impl App {\npub fn start(initial: Initial, concepts: Concepts, now: u64, seed: u64, entropy: impl FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + 'static) -> Result<Self, Fault> {\nSelf::start_with_origin_aliases(initial, concepts, now, seed, entropy, &[])\n}\npub fn start_with_origin_aliases(initial: Initial, concepts: Concepts, now: u64, seed: u64, entropy: impl FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + 'static, aliases: &[OriginAlias<'_>]) -> Result<Self, Fault> {\nlet mut store = Store::with_entropy(entropy)?;\nlet states = States {\n");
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
        out.push_str(
            "};\nlet after = AfterQueue::new(&mut store)?;\nlet mut wire = WireCx::default();\n",
        );
        for i in &self.instances {
            let _ = writeln!(
                out,
                "for (set, origin) in states.{}.wire_origins() {{ register_origin(&mut wire, &format!(\"{{}}.{{set}}\", {:?}), origin, aliases)?; }}",
                i.name, i.ssf.name.text
            );
        }
        self.types.kinds(out);
        out.push_str("let cx = &Cx { states: &states, concepts: &concepts, wire: &wire, after: &after };\nstore.startup(now, seed, |flow| {\n");
        if self.program.graph.started.is_empty()
            && let Some(at) = out[state_start..].rfind("let cx")
        {
            out.insert(state_start + at + 4, '_');
        }
        if !self.instances.iter().any(Instance::needs_initial)
            && let Some(at) = out[state_start..].find("start_with_origin_aliases(initial: Initial")
        {
            out.insert(state_start + at + "start_with_origin_aliases(".len(), '_');
        }
        self.dispatch_reactions("startup", &self.program.graph.started, None, out);
        out.push_str("Ok(())\n}).map_err(|error| match error { Failure::Fault(fault) => fault, Failure::Refused(code) => Fault::execution(code) })?;\nOk(Self { store, states, concepts, wire, after, traces: Vec::new() })\n}\npub fn wire(&self) -> &WireCx { &self.wire }\npub fn trace(&self, id: TraceId) -> Option<&Fault> { usize::try_from(id.0).ok().and_then(|index| self.traces.get(index)) }\n}\n");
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
