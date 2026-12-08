use std::collections::VecDeque;
use std::fmt::Write as _;

use crate::checked::*;

use super::{add_once, call_name, graph::Graph, location, reads::Reads, walk};

pub(super) fn render(
    declarations: &[Declaration],
    graph: &Graph,
    reads: &Reads<'_>,
    hints: &[Vec<String>],
) -> String {
    let mut tree = Tree {
        declarations,
        graph,
        reads,
        text: String::new(),
        after: VecDeque::new(),
        calls: Vec::new(),
    };
    for (index, declaration) in declarations.iter().enumerate() {
        let Body::Request(request) = &declaration.body else {
            continue;
        };
        let id = DeclarationId(index);
        if !tree.text.is_empty() {
            tree.text.push('\n');
        }
        tree.line(
            0,
            &format!("request {} at {:?}", declaration.name, request.address),
        );
        tree.line(1, "execute");
        tree.writes(2, id);
        tree.run(tasks(&request.steps, 2), &declaration.name, false);
        tree.duplicates(2);
        tree.line(1, "answers with errors");
        for error in &request.errors {
            tree.line(2, &format!("{}: {}", error.code, origin(error)));
        }
        if !hints[index].is_empty() {
            tree.line(1, "unchecked client identities");
            for hint in &hints[index] {
                tree.line(2, hint);
            }
        }
        if !tree.after.is_empty() {
            tree.line(1, "after commit (separate flows)");
            while let Some((reaction, trigger)) = tree.after.pop_front() {
                tree.line(
                    2,
                    &format!("{} from {trigger}", declarations[reaction.0].name),
                );
                tree.run(
                    vec![Task::Select(3, reaction), Task::Then(3, reaction)],
                    &trigger,
                    true,
                );
                tree.duplicates(3);
            }
        }
    }
    tree.text
}

struct Tree<'a> {
    declarations: &'a [Declaration],
    graph: &'a Graph,
    reads: &'a Reads<'a>,
    text: String,
    after: VecDeque<(DeclarationId, String)>,
    calls: Vec<(&'a ConceptCall, String)>,
}

enum Task<'a> {
    Line(usize, String),
    Expr(usize, &'a Expr, &'a [Handler]),
    Select(usize, DeclarationId),
    Then(usize, DeclarationId),
    Action(
        usize,
        &'a ConceptCall,
        &'a [ErrorSource],
        Site,
        &'a [Handler],
    ),
}

impl<'a> Tree<'a> {
    fn run(&mut self, tasks: Vec<Task<'a>>, root: &str, reaction: bool) {
        let mut stack = vec![(tasks.into_iter(), root.to_owned(), reaction)];
        while let Some((tasks, path, reaction)) = stack.last_mut() {
            let Some(task) = tasks.next() else {
                stack.pop();
                continue;
            };
            match task {
                Task::Line(indent, line) => self.line(indent, &line),
                Task::Expr(indent, expr, handlers) => {
                    let mut next = Vec::new();
                    walk::expr(expr, &mut |expr| match &expr.form {
                        Expression::Call(call) => {
                            let name = match &call.target {
                                Target::Action(action) => {
                                    next.push(Task::Action(
                                        indent,
                                        action,
                                        &call.errors,
                                        expr.site,
                                        handlers,
                                    ));
                                    return;
                                }
                                Target::Query(query) => call_name(query),
                                Target::View(id) => self.declarations[id.0].name.clone(),
                                _ => return,
                            };
                            next.push(Task::Line(indent, format!("read {name}")));
                            let errors = match call.target {
                                Target::View(id) => {
                                    for code in self.reads.code_views(id) {
                                        if let Body::View(View {
                                            body: ViewBody::Code { reads },
                                            ..
                                        }) = &self.declarations[code.0].body
                                        {
                                            next.push(Task::Line(
                                                indent + 1,
                                                format!(
                                                    "code view {} reads {}",
                                                    self.declarations[code.0].name,
                                                    reads.join(", ")
                                                ),
                                            ));
                                        }
                                    }
                                    match &self.declarations[id.0].body {
                                        Body::View(view) => &view.errors,
                                        _ => &call.errors,
                                    }
                                }
                                _ => &call.errors,
                            };
                            if *reaction {
                                for error in errors {
                                    next.push(Task::Line(
                                        indent + 1,
                                        format!("fault {}: {}", error.code, origin(error)),
                                    ));
                                }
                            }
                        }
                        Expression::Member(_, identity) => next.push(Task::Line(
                            indent,
                            format!("test membership in {}.{}", identity.instance, identity.set),
                        )),
                        _ => {}
                    });
                    let path = path.clone();
                    let reaction = *reaction;
                    stack.push((next.into_iter(), path, reaction));
                }
                Task::Action(indent, action, errors, site, handlers) => {
                    let name = call_name(action);
                    let trigger = format!("{path} > {name} ({})", location(site));
                    self.calls.push((action, trigger.clone()));
                    self.line(
                        indent,
                        &format!("{name} writes {} [{}]", action.instance, location(site)),
                    );
                    for error in errors {
                        if *reaction {
                            self.line(
                                indent + 1,
                                &format!("fault {}: {}", error.code, origin(error)),
                            );
                        }
                    }
                    self.after.extend(
                        self.graph
                            .after(action)
                            .iter()
                            .map(|&id| (id, trigger.clone())),
                    );
                    let siblings = self.graph.when(action);
                    let reaction = *reaction;
                    let path = path.clone();
                    let caught: Vec<_> = handlers
                        .iter()
                        .filter(|handler| handler.call == site)
                        .flat_map(|handler| handler_tasks(handler, indent + 1))
                        .collect();
                    if !caught.is_empty() {
                        stack.push((caught.into_iter(), path, reaction));
                    }
                    if !siblings.is_empty() {
                        self.line(indent + 1, "when");
                        let next: Vec<_> = siblings
                            .iter()
                            .map(|&id| Task::Select(indent + 2, id))
                            .chain(siblings.iter().map(|&id| Task::Then(indent + 2, id)))
                            .collect();
                        stack.push((next.into_iter(), trigger, true));
                    }
                }
                Task::Select(indent, id) => {
                    let name = &self.declarations[id.0].name;
                    if let Body::Reaction(reaction) = &self.declarations[id.0].body {
                        self.line(
                            indent,
                            &format!(
                                "select {name}{}",
                                if reaction.where_.is_empty() {
                                    " (all cases)"
                                } else {
                                    " (where)"
                                }
                            ),
                        );
                        let next: Vec<_> = reaction
                            .where_
                            .iter()
                            .flat_map(walk::fact)
                            .map(|expr| Task::Expr(indent + 1, expr, &[]))
                            .collect();
                        let path = path.clone();
                        stack.push((next.into_iter(), path, true));
                    }
                }
                Task::Then(indent, id) => {
                    self.line(
                        indent,
                        &format!("execute {} (then)", self.declarations[id.0].name),
                    );
                    self.writes(indent + 1, id);
                    if let Body::Reaction(body) = &self.declarations[id.0].body {
                        let path = self.reaction_path(id, path);
                        stack.push((self::tasks(&body.then, indent + 1).into_iter(), path, true));
                    }
                }
            }
        }
    }

    fn writes(&mut self, indent: usize, id: DeclarationId) {
        let mut names = Vec::new();
        for call in self.graph.calls(id) {
            add_once(&mut names, &call.action.instance.as_str());
        }
        self.line(
            indent,
            &format!(
                "writes: {}",
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(", ")
                }
            ),
        );
    }

    fn reaction_path(&self, id: DeclarationId, path: &str) -> String {
        format!("{path} > {}", self.declarations[id.0].name)
    }

    fn duplicates(&mut self, indent: usize) {
        let calls = std::mem::take(&mut self.calls);
        let mut seen = Vec::new();
        for (action, _) in &calls {
            if seen.contains(action) {
                continue;
            }
            seen.push(*action);
            let paths: Vec<_> = calls
                .iter()
                .filter(|(other, _)| other == action)
                .map(|(_, path)| path)
                .collect();
            if paths.len() > 1 {
                self.line(
                    indent,
                    &format!("duplicate call paths for {}", call_name(action)),
                );
                for path in paths {
                    self.line(indent + 1, path);
                }
            }
        }
    }

    fn line(&mut self, indent: usize, content: &str) {
        let _ = writeln!(self.text, "{}{content}", "  ".repeat(indent));
    }
}

fn tasks(steps: &[Step], indent: usize) -> Vec<Task<'_>> {
    let mut parts = Vec::new();
    for step in steps {
        match &step.form {
            StepForm::If { branches, else_ } => {
                for (index, branch) in branches.iter().enumerate() {
                    parts.push(Task::Line(
                        indent,
                        if index == 0 { "if" } else { "else if" }.to_owned(),
                    ));
                    parts.extend(
                        walk::test(&branch.test).map(|expr| Task::Expr(indent + 1, expr, &[])),
                    );
                    parts.push(Task::Line(indent + 1, "then".to_owned()));
                    parts.extend(tasks(&branch.body, indent + 2));
                }
                if !else_.is_empty() {
                    parts.push(Task::Line(indent, "else".to_owned()));
                    parts.extend(tasks(else_, indent + 1));
                }
            }
            StepForm::ForEach { each, body } => {
                parts.push(Task::Line(indent, format!("for each {}", each.local.name)));
                parts.extend(walk::each(each).map(|expr| Task::Expr(indent + 1, expr, &[])));
                parts.extend(tasks(body, indent + 1));
            }
            form => {
                parts.extend(
                    walk::simple(form).map(|expr| Task::Expr(indent, expr, &step.handlers)),
                );
                match form {
                    StepForm::Answer(_) => parts.push(Task::Line(indent, "answer".to_owned())),
                    StepForm::Fail(code) => parts.push(Task::Line(indent, format!("fail {code}"))),
                    StepForm::CommitError(code) => {
                        parts.push(Task::Line(indent, format!("commit error {code}")))
                    }
                    StepForm::Check { error, .. } => {
                        parts.push(Task::Line(indent, format!("check otherwise {error}")))
                    }
                    StepForm::Bind(Bind {
                        missing: Missing::Fail(code),
                        ..
                    }) => parts.push(Task::Line(indent, format!("lookup otherwise {code}"))),
                    _ => {}
                }
            }
        }
    }
    parts
}

fn handler_tasks(handler: &Handler, indent: usize) -> Vec<Task<'_>> {
    let mut parts = Vec::new();
    let action = match &handler.action {
        HandlerAction::Ignore => "ignore".to_owned(),
        HandlerAction::Fail(code) => format!("fail {code}"),
        HandlerAction::CommitError(code) => format!("commit error {code}"),
        HandlerAction::Bind(_) => "bind instead".to_owned(),
    };
    parts.push(Task::Line(indent, format!("on {}: {action}", handler.code)));
    if let HandlerAction::Bind(bind) = &handler.action {
        parts.push(Task::Expr(indent + 1, &bind.value, &[]));
        if let Missing::Fail(code) = &bind.missing {
            parts.push(Task::Line(indent + 1, format!("lookup otherwise {code}")));
        }
    }
    parts
}

fn origin(error: &ErrorSource) -> String {
    match &error.origin {
        ErrorOrigin::BadInput => "request input decoding".to_owned(),
        ErrorOrigin::Written | ErrorOrigin::CommitError => {
            format!("written at {}", location(error.site))
        }
        ErrorOrigin::Refusal(call) => {
            format!("{} refusal at {}", call_name(call), location(error.site))
        }
        ErrorOrigin::NotFound(call, part, identity) => format!(
            "generated by {} for {part} in {}.{} at {}",
            call_name(call),
            identity.instance,
            identity.set,
            location(error.site)
        ),
    }
}
