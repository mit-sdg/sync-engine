mod proof;
mod value;

use std::collections::VecDeque;

use crate::{CheckDiagnostic, checked as c, messages};

use self::value::{Origin, Part, Scope, Token, Trace, Value, leaves, project, wrap};
use super::{add_once, call_name, graph::Graph, location, report};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Hint {
    site: c::Site,
    request: String,
    input: String,
    set: String,
    call: String,
    part: String,
}

impl Hint {
    pub fn description(&self) -> String {
        format!(
            "{} reaches {} ({}) without a test of {} [{}]",
            self.input,
            self.call,
            self.part,
            self.set,
            location(self.site)
        )
    }
}

pub(super) fn check(
    program: &c::Composition,
    graph: &Graph,
    diagnostics: &mut Vec<CheckDiagnostic>,
) -> Vec<Vec<Hint>> {
    let mut hints = vec![Vec::new(); program.declarations.len()];
    for (index, declaration) in program.declarations.iter().enumerate() {
        let c::Body::Request(request) = &declaration.body else {
            continue;
        };
        let mut scope = Scope::default();
        for input in &request.inputs {
            scope.set(
                input.local.id,
                leaves(&program.types, input.local.value.ty)
                    .into_iter()
                    .map(|(kind, path)| Trace {
                        origin: Origin {
                            input: &input.part,
                            kind,
                            path: path.clone(),
                        },
                        path,
                        token: Token::Input,
                    })
                    .collect(),
            );
        }
        let mut check = Check {
            program,
            graph,
            request: &declaration.name,
            hints: &mut hints[index],
            pending: VecDeque::new(),
        };
        check.steps(&request.steps, scope);
        let mut seen = Vec::new();
        while let Some((id, mut scope)) = check.pending.pop_front() {
            if seen
                .iter()
                .any(|(known, state)| *known == id && *state == scope)
            {
                continue;
            }
            seen.push((id, scope.clone()));
            if let c::Body::Reaction(reaction) = &program.declarations[id.0].body {
                for fact in &reaction.where_ {
                    check.fact(fact, &mut scope);
                }
                check.steps(&reaction.then, scope);
            }
        }
        for hint in &hints[index] {
            let diagnostic = messages::unchecked_identity(
                hint.site.at,
                &hint.request,
                &hint.input,
                &hint.set,
                &hint.call,
                &hint.part,
            );
            report(diagnostics, hint.site, diagnostic);
        }
    }
    hints
}

struct Check<'a, 'h> {
    program: &'a c::Composition,
    graph: &'a Graph,
    request: &'a str,
    hints: &'h mut Vec<Hint>,
    pending: VecDeque<(c::DeclarationId, Scope<'a>)>,
}

impl<'a> Check<'a, '_> {
    fn steps(&mut self, steps: &'a [c::Step], mut scope: Scope<'a>) -> Option<Scope<'a>> {
        use c::StepForm::*;
        for step in steps {
            let before = scope.clone();
            match &step.form {
                Call(expr) => {
                    self.expr(expr, &mut scope);
                }
                Bind(bind) => self.bind(bind, &mut scope),
                Check { condition, .. } => {
                    self.expr(condition, &mut scope);
                    proof::assume(condition, true, &mut scope);
                }
                If { branches, else_ } => {
                    let mut joined = None;
                    for branch in branches {
                        let selected = self.test(&branch.test, &mut scope);
                        join(&mut joined, self.steps(&branch.body, selected));
                    }
                    join(&mut joined, self.steps(else_, scope));
                    scope = joined?;
                }
                ForEach { each, body } => {
                    let mut selected = scope.clone();
                    self.each(each, &mut selected);
                    self.steps(body, selected);
                }
                Answer(expr) => {
                    self.expr(expr, &mut scope);
                    return None;
                }
                Fail(_) | CommitError(_) => return None,
            }
            for handler in &step.handlers {
                match &handler.action {
                    c::HandlerAction::Bind(bind) => {
                        let mut refused = before.clone();
                        self.bind(bind, &mut refused);
                        scope.join(refused);
                    }
                    c::HandlerAction::Ignore => scope.join(before.clone()),
                    _ => {}
                }
            }
        }
        Some(scope)
    }

    fn test(&mut self, test: &'a c::Test, remaining: &mut Scope<'a>) -> Scope<'a> {
        match test {
            c::Test::Condition(condition) => {
                self.expr(condition, remaining);
                let mut selected = remaining.clone();
                proof::assume(condition, true, &mut selected);
                proof::assume(condition, false, remaining);
                selected
            }
            c::Test::Lookup {
                local,
                value,
                filter,
            } => {
                let result = self.expr(value, remaining);
                let mut selected = remaining.clone();
                proof::present(value, &mut selected);
                selected.set(local.id, result);
                if let Some(filter) = filter {
                    self.expr(filter, &mut selected);
                    proof::assume(filter, true, &mut selected);
                }
                selected
            }
        }
    }

    fn bind(&mut self, bind: &'a c::Bind, scope: &mut Scope<'a>) {
        let value = self.expr(&bind.value, scope);
        if bind.missing != c::Missing::Keep
            || bind
                .pattern
                .iter()
                .any(|part| part.missing != c::Missing::Keep)
        {
            proof::present(&bind.value, scope);
        }
        for part in &bind.pattern {
            let value = part.field.as_deref().map_or_else(
                || value.clone(),
                |field| project(value.clone(), &Part::Field(field)),
            );
            scope.set(part.local.id, value);
        }
    }

    fn fact(&mut self, fact: &'a c::Fact, scope: &mut Scope<'a>) {
        match &fact.form {
            c::FactForm::Bind(bind) => self.bind(bind, scope),
            c::FactForm::Each(each) => self.each(each, scope),
            c::FactForm::Condition(condition) => {
                self.expr(condition, scope);
                proof::assume(condition, true, scope);
            }
        }
    }

    fn each(&mut self, each: &'a c::Each, scope: &mut Scope<'a>) {
        let mut list = project(self.expr(&each.list, scope), &Part::Item);
        proof::present(&each.list, scope);
        for trace in &mut list {
            let tested = scope.tested(trace);
            trace.token = Token::Each(each.local.id, trace.path.clone());
            if tested {
                scope.mark(trace);
            }
        }
        scope.set(each.local.id, list);
        if let Some(filter) = &each.filter {
            self.expr(filter, scope);
            proof::assume(filter, true, scope);
        }
    }

    fn expr(&mut self, expr: &'a c::Expr, scope: &mut Scope<'a>) -> Value<'a> {
        use c::Expression::*;
        match &expr.form {
            Binding(id) => self.narrow(scope.get(*id), expr.value.ty),
            Fields { row, path } => {
                let value = path.iter().fold(self.expr(row, scope), |value, field| {
                    project(value, &Part::Field(&field.name))
                });
                self.narrow(value, expr.value.ty)
            }
            List(items) => self.parts(items.iter().map(|item| (Part::Item, item)), scope),
            Record(fields) => self.parts(
                fields
                    .iter()
                    .map(|field| (Part::Field(&field.part), &field.value)),
                scope,
            ),
            Comprehension(each, select) => {
                let mut selected = scope.clone();
                self.each(each, &mut selected);
                wrap(self.expr(select, &mut selected), Part::Item)
            }
            Call(call) => self.call(expr, call, scope),
            And(items) | Or(items) => {
                let holds = matches!(expr.form, And(_));
                let mut path = scope.clone();
                let mut joined = None;
                for item in items {
                    self.expr(item, &mut path);
                    join(&mut joined, Some(path.clone()));
                    proof::assume(item, holds, &mut path);
                }
                if let Some(joined) = joined {
                    *scope = joined;
                }
                Vec::new()
            }
            Compare(_, left, right) => {
                self.expr(left, scope);
                self.expr(right, scope);
                Vec::new()
            }
            Member(expr, _) | IsKind(expr, _) | Not { operand: expr, .. } | Presence(_, expr) => {
                self.expr(expr, scope);
                Vec::new()
            }
            Constant(_) | Literal(_) | Now => Vec::new(),
        }
    }

    fn parts(
        &mut self,
        parts: impl Iterator<Item = (Part<'a>, &'a c::Expr)>,
        scope: &mut Scope<'a>,
    ) -> Value<'a> {
        let mut found = Vec::new();
        for (part, expr) in parts {
            for value in wrap(self.expr(expr, scope), part) {
                add_once(&mut found, &value);
            }
        }
        found
    }

    fn call(
        &mut self,
        expr: &'a c::Expr,
        call: &'a c::Invocation,
        scope: &mut Scope<'a>,
    ) -> Value<'a> {
        let parts: Vec<_> = call
            .arguments
            .iter()
            .map(|arg| (arg.part.as_str(), self.expr(&arg.value, scope)))
            .collect();
        if let c::Target::Action(action) = &call.target {
            for (part, value) in &parts {
                for trace in value.iter().filter(|trace| {
                    trace.origin.kind.instance != action.instance && !scope.tested(trace)
                }) {
                    let kind = trace.origin.kind;
                    add_once(
                        self.hints,
                        &Hint {
                            site: expr.site,
                            request: self.request.to_owned(),
                            input: trace.origin.input.to_owned(),
                            set: format!("{}.{}", kind.instance, kind.set),
                            call: call_name(action),
                            part: (*part).to_owned(),
                        },
                    );
                }
            }
        }
        if matches!(call.target, c::Target::Action(_) | c::Target::Query(_))
            && call.skip_on_missing.is_empty()
            && matches!(
                call.signature.result,
                c::ResultShape::Row {
                    count: c::RowCount::One,
                    ..
                }
            )
        {
            for check in &call.membership_checks {
                scope.record_test(&argument(&parts, &check.part), &check.identity);
            }
        }
        let result = self.result(expr.site, expr.value.ty, None, &parts);
        if let c::Target::Action(action) = &call.target {
            for &id in self
                .graph
                .when(action)
                .iter()
                .chain(self.graph.after(action))
            {
                if let c::Body::Reaction(reaction) = &self.program.declarations[id.0].body {
                    let (c::Trigger::When(triggers) | c::Trigger::After(triggers)) =
                        &reaction.trigger
                    else {
                        continue;
                    };
                    for trigger in triggers.iter().filter(|trigger| &trigger.action == action) {
                        let mut selected = scope.with_tests();
                        for part in &trigger.inputs {
                            selected.set(part.local, argument(&parts, &part.part));
                        }
                        if let c::ResultShape::Row { fields, .. } = &call.signature.result {
                            for part in &trigger.outputs {
                                if let Some(field) =
                                    fields.iter().find(|field| field.name == part.part)
                                {
                                    selected.set(
                                        part.local,
                                        self.result(
                                            expr.site,
                                            field.value.ty,
                                            (fields.len() > 1).then_some(field.name.as_str()),
                                            &parts,
                                        ),
                                    );
                                }
                            }
                        }
                        self.pending.push_back((id, selected));
                    }
                }
            }
        }
        result
    }

    fn narrow(&self, mut value: Value<'a>, ty: c::TypeId) -> Value<'a> {
        if !value.is_empty() {
            let allowed = leaves(&self.program.types, ty);
            value.retain(|trace| allowed.contains(&(trace.origin.kind, trace.path.clone())));
        }
        value
    }

    fn result(
        &self,
        site: c::Site,
        ty: c::TypeId,
        field: Option<&'a str>,
        parts: &[(&str, Value<'a>)],
    ) -> Value<'a> {
        let mut result = Vec::new();
        for (kind, path) in leaves(&self.program.types, ty) {
            for trace in parts
                .iter()
                .flat_map(|(_, value)| value)
                .filter(|trace| trace.origin.kind == kind)
            {
                let mut trace = trace.clone();
                trace.path = path.clone();
                let slot = field
                    .into_iter()
                    .map(Part::Field)
                    .chain(path.iter().cloned())
                    .collect();
                trace.token = Token::Call(site, slot);
                add_once(&mut result, &trace);
            }
        }
        result
    }
}

fn argument<'a>(parts: &[(&str, Value<'a>)], part: &str) -> Value<'a> {
    parts
        .iter()
        .find(|(name, _)| *name == part)
        .map_or_else(Vec::new, |(_, value)| value.clone())
}

fn join<'a>(joined: &mut Option<Scope<'a>>, path: Option<Scope<'a>>) {
    if let Some(path) = path {
        if let Some(joined) = joined {
            joined.join(path);
        } else {
            *joined = Some(path);
        }
    }
}
