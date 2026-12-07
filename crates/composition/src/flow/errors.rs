use crate::{CheckDiagnostic, Kind, checked::*, messages};

use super::{add_once, call_name, graph::Graph, report, walk};

pub(crate) fn view_order(
    declarations: &[Declaration],
    diagnostics: &mut Vec<CheckDiagnostic>,
) -> Vec<DeclarationId> {
    let calls: Vec<_> = declarations.iter().map(walk::calls).collect();
    let mut order = Vec::new();
    let mut done = vec![false; declarations.len()];
    let mut active = vec![false; declarations.len()];
    for (root, declaration) in declarations.iter().enumerate() {
        if done[root] || !matches!(declaration.body, Body::View(_)) {
            continue;
        }
        let mut stack = vec![(root, calls[root].iter())];
        active[root] = true;
        while let Some((view, next)) = stack.last_mut() {
            if let Some(&(site, call)) = next.next() {
                if let Target::View(id) = call.target {
                    if active[id.0] {
                        report(
                            diagnostics,
                            site,
                            messages::error(Kind::RecursiveView, site.at),
                        );
                    } else if !done[id.0] {
                        active[id.0] = true;
                        stack.push((id.0, calls[id.0].iter()));
                    }
                }
            } else {
                done[*view] = true;
                active[*view] = false;
                order.push(DeclarationId(*view));
                stack.pop();
            }
        }
    }
    order
}

pub(crate) fn condition_warnings(
    declarations: &[Declaration],
    view_order: &[DeclarationId],
    written: &[Vec<ErrorSource>],
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let views = view_errors(declarations, view_order, written);
    warn(declarations, &views, diagnostics);
}

fn warn(
    declarations: &[Declaration],
    views: &[Vec<ErrorSource>],
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    for declaration in declarations {
        for (_, call) in walk::calls(declaration) {
            let Some(site) = call.condition else { continue };
            let name = match &call.target {
                Target::View(id) => declarations[id.0].name.clone(),
                Target::Query(query) => call_name(query),
                _ => continue,
            };
            for error in call_errors(call, views) {
                if matches!(error.origin, ErrorOrigin::NotFound(..)) {
                    report(
                        diagnostics,
                        site,
                        messages::condition_not_found(site.at, &name, &error.code),
                    );
                }
            }
        }
    }
}

fn call_errors<'a>(call: &'a Invocation, views: &'a [Vec<ErrorSource>]) -> &'a [ErrorSource] {
    match call.target {
        Target::View(id) => &views[id.0],
        _ => &call.errors,
    }
}

fn summarize(
    declaration: &Declaration,
    written: &[ErrorSource],
    mut collect: impl FnMut(&mut Vec<ErrorSource>, &Invocation),
) -> Vec<ErrorSource> {
    let mut errors = Vec::new();
    let mut written = written.iter().peekable();
    for (site, call) in walk::calls(declaration) {
        while let Some(error) = written.next_if(|error| error.site.at <= site.at) {
            add_once(&mut errors, error);
        }
        collect(&mut errors, call);
    }
    for error in written {
        add_once(&mut errors, error);
    }
    errors
}

fn view_errors(
    declarations: &[Declaration],
    order: &[DeclarationId],
    written: &[Vec<ErrorSource>],
) -> Vec<Vec<ErrorSource>> {
    let mut views = vec![Vec::new(); declarations.len()];
    for &id in order {
        views[id.0] = summarize(&declarations[id.0], &written[id.0], |errors, call| {
            append(errors, call_errors(call, &views));
        });
    }
    views
}

pub(super) fn summarize_flows(
    declarations: &mut [Declaration],
    graph: &Graph,
    postorder: &[DeclarationId],
    view_order: &[DeclarationId],
    written: &[Vec<ErrorSource>],
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let views = view_errors(declarations, view_order, written);
    warn(declarations, &views, diagnostics);
    let mut reactions = vec![Vec::new(); declarations.len()];
    for &id in postorder {
        reactions[id.0] = summarize(&declarations[id.0], &written[id.0], |errors, call| {
            if let Some(action) = call.action() {
                append_when(errors, action, graph, &reactions);
            }
        });
    }
    for (id, (declaration, errors)) in declarations.iter_mut().zip(views.iter()).enumerate() {
        let direct = if matches!(declaration.body, Body::Request(_)) {
            summarize(declaration, &written[id], |errors, call| {
                append(errors, call_errors(call, &views));
            })
        } else {
            Vec::new()
        };
        match &mut declaration.body {
            Body::View(view) => view.errors.clone_from(errors),
            Body::Request(request) => {
                request.errors = direct;
                for site in graph.calls(DeclarationId(id)) {
                    append_when(&mut request.errors, &site.action, graph, &reactions);
                }
            }
            _ => {}
        }
    }
}

fn append_when(
    errors: &mut Vec<ErrorSource>,
    action: &ConceptCall,
    graph: &Graph,
    reactions: &[Vec<ErrorSource>],
) {
    for next in graph.when(action) {
        append(errors, &reactions[next.0]);
    }
}

fn append(errors: &mut Vec<ErrorSource>, sources: &[ErrorSource]) {
    for error in sources {
        add_once(errors, error);
    }
}
