mod errors;
mod graph;
mod identity;
mod order;
mod reads;
mod tree;
pub(crate) mod walk;

use std::collections::{HashMap, HashSet};

use crate::{CheckDiagnostic, Diagnostic, checked::*};

pub(crate) use errors::{condition_warnings, view_order};

pub(super) fn analyze(
    program: &mut Composition,
    app: &app::App,
    concepts: &HashMap<String, concept::schema::Schema>,
    written: &[Vec<ErrorSource>],
    view_order: &[DeclarationId],
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let graph = graph::Graph::new(&program.declarations, app, concepts);
    let Some(postorder) = graph.postorder(&program.declarations, diagnostics) else {
        condition_warnings(&program.declarations, view_order, written, diagnostics);
        return;
    };
    let footprints = graph.footprints(program.declarations.len(), &postorder);
    let (hints, trusted) = identity::check(program, &graph, &footprints, view_order);
    walk::declarations_mut(&mut program.declarations, &mut Trusted(&trusted));
    errors::summarize_flows(
        &mut program.declarations,
        &graph,
        &postorder,
        view_order,
        written,
        diagnostics,
    );
    let reads = reads::Reads::new(&program.declarations);
    order::check(
        &program.declarations,
        &graph,
        &reads,
        &footprints,
        diagnostics,
    );
    program.flow_tree = tree::render(&program.declarations, &graph, &reads, &hints);
    mark_request_writes(&mut program.declarations, view_order);
    program.graph = graph.model;
}

fn mark_request_writes(declarations: &mut [Declaration], view_order: &[DeclarationId]) {
    let mut views = vec![false; declarations.len()];
    let writes = |declaration: &Declaration, views: &[bool]| {
        walk::calls(declaration)
            .iter()
            .any(|(_, call)| match call.target {
                // An action can write, trigger other actions, or record an after run.
                Target::Action(_) => true,
                Target::View(id) => views[id.0],
                _ => false,
            })
    };
    for id in view_order {
        views[id.0] = writes(&declarations[id.0], &views);
    }
    for declaration in declarations {
        if matches!(declaration.body, Body::Request(_)) {
            let writes = writes(declaration, &views);
            if let Body::Request(request) = &mut declaration.body {
                request.writes = writes;
            }
        }
    }
}

struct Trusted<'a>(&'a HashSet<(Site, String)>);

impl walk::VisitMut for Trusted<'_> {
    fn call(&mut self, _: Site, call: &mut Invocation) {
        call.errors.retain(|error| {
            !matches!(&error.origin, ErrorOrigin::NotFound(_, part, _) if self.0.contains(&(error.site, part.clone())))
        });
    }
}

fn add_once<T: Clone + PartialEq>(values: &mut Vec<T>, value: &T) {
    if !values.contains(value) {
        values.push(value.clone());
    }
}

fn report(diagnostics: &mut Vec<CheckDiagnostic>, site: Site, diagnostic: Diagnostic) {
    diagnostics.push(CheckDiagnostic {
        file: site.file,
        diagnostic,
    });
}

fn location(site: Site) -> String {
    format!("{}:{}:{}", site.file + 1, site.at.line, site.at.column)
}

fn call_name(call: &ConceptCall) -> String {
    format!("{}.{}", call.instance, call.name)
}
