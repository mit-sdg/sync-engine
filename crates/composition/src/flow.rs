mod graph;
mod identity;
mod order;
mod reads;
mod tree;
mod walk;

use std::collections::HashMap;

use crate::{
    CheckDiagnostic, Diagnostic,
    check::effects::{Event, TrustedChecks, warn_conditions},
    checked::*,
};

pub(super) fn analyze(
    program: &mut Composition,
    app: &app::App,
    concepts: &HashMap<String, concept::schema::Schema>,
    effects: &[Vec<Event>],
    view_order: &[DeclarationId],
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let graph = graph::Graph::new(&program.declarations, app, concepts, effects);
    let Some(postorder) = graph.postorder(&program.declarations, diagnostics) else {
        warn_conditions(
            &program.declarations,
            effects,
            &TrustedChecks::new(),
            diagnostics,
        );
        return;
    };
    add_reaction_errors(&mut program.declarations, &graph, effects, &postorder);
    let reads = reads::Reads::new(&program.declarations);
    let footprints = graph.footprints(program.declarations.len(), &postorder);
    let (hints, trusted) = identity::check(program, &graph, &footprints, view_order);
    warn_conditions(&program.declarations, effects, &trusted, diagnostics);
    order::check(
        &program.declarations,
        &graph,
        &reads,
        &footprints,
        diagnostics,
    );
    program.flow_tree = tree::render(&program.declarations, &graph, &reads, &hints);
    program.graph = graph.model;
}

fn add_reaction_errors(
    declarations: &mut [Declaration],
    graph: &graph::Graph,
    effects: &[Vec<Event>],
    postorder: &[DeclarationId],
) {
    let mut errors = vec![Vec::new(); declarations.len()];
    for id in postorder.iter().copied() {
        let mut found = Vec::new();
        for event in &effects[id.0] {
            match event {
                Event::Error(error) => add_once(&mut found, error),
                Event::Call(call) => {
                    if let Target::Action(action) = &call.target {
                        for next in graph.when(action) {
                            for error in &errors[next.0] {
                                add_once(&mut found, error);
                            }
                        }
                    }
                }
            }
        }
        errors[id.0] = found;
    }
    for (index, declaration) in declarations.iter_mut().enumerate() {
        if let Body::Request(request) = &mut declaration.body {
            for site in graph.calls(DeclarationId(index)) {
                for next in graph.when(&site.action) {
                    for error in &errors[next.0] {
                        add_once(&mut request.errors, error);
                    }
                }
            }
        }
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
