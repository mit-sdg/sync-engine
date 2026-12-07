mod calls;
mod proof;
mod reaches;
mod value;

use std::collections::HashSet;

use crate::checked as c;

use self::calls::expression_writes;
use self::proof::Proofs;
pub(super) use self::reaches::Hint;
use self::reaches::Reaches;
use self::value::{Part, Scope, Summary, Token, Value, input, leaves, project, wrap};
use super::{
    graph::{Graph, Write},
    walk,
};

pub(super) fn check<'a>(
    program: &'a c::Composition,
    graph: &Graph,
    footprints: &[Vec<Write<'_>>],
    view_order: &[c::DeclarationId],
) -> (Vec<Vec<Hint<'a>>>, HashSet<(c::Site, String)>) {
    let mut views = vec![Summary::default(); program.declarations.len()];
    let mut trusted = HashSet::new();
    for id in view_order {
        if let c::Body::View(view) = &program.declarations[id.0].body
            && let c::ViewBody::Facts(rows) = &view.body
        {
            let mut scope = Scope::default();
            for local in &view.inputs {
                scope.set(local.id, input(&program.types, &local.name, local.value.ty));
            }
            let mut check = Check::new(program, graph, footprints, &views);
            check.view(rows, &mut scope);
            trusted.extend(check.trusted.into_iter().flatten());
            views[id.0] = scope.summary();
        }
    }

    let mut hints = Vec::new();
    for (index, declaration) in program.declarations.iter().enumerate() {
        let mut check = Check::new(program, graph, footprints, &views);
        let mut scope = Scope::default();
        match &declaration.body {
            c::Body::Request(request) => {
                for part in &request.inputs {
                    scope.set(
                        part.local.id,
                        input(&program.types, &part.part, part.local.value.ty),
                    );
                }
                check.reaches = Some(Reaches::default());
                check.steps(&request.steps, scope);
                trusted.extend(check.trusted.take().into_iter().flatten());
                hints.push(check.after());
            }
            c::Body::Reaction(reaction) => {
                check.reaction(c::DeclarationId(index), reaction, scope, None);
                trusted.extend(check.trusted.into_iter().flatten());
                hints.push(Vec::new());
            }
            _ => hints.push(Vec::new()),
        }
    }
    (hints, trusted)
}

struct Check<'a, 'p> {
    program: &'a c::Composition,
    graph: &'p Graph,
    footprints: &'p [Vec<Write<'p>>],
    proofs: Proofs<'p, 'a>,
    reaches: Option<Reaches<'a>>,
    trusted: Option<HashSet<(c::Site, String)>>,
}

impl<'a, 'p> Check<'a, 'p> {
    fn new(
        program: &'a c::Composition,
        graph: &'p Graph,
        footprints: &'p [Vec<Write<'p>>],
        views: &'p [Summary<'a>],
    ) -> Self {
        Self {
            program,
            graph,
            footprints,
            proofs: Proofs(views),
            reaches: None,
            trusted: Some(HashSet::new()),
        }
    }

    fn view(&mut self, rows: &'a c::ViewRows, scope: &mut Scope<'a>) {
        for line in &rows.lines {
            match line {
                c::ViewLine::Fact(fact) => self.fact(fact, scope),
                c::ViewLine::Nested { rows, .. } => self.view(rows, &mut scope.clone()),
            }
        }
    }

    fn reaction(
        &mut self,
        id: c::DeclarationId,
        reaction: &'a c::Reaction,
        mut scope: Scope<'a>,
        trigger: Option<&c::ConceptCall>,
    ) {
        for fact in &reaction.where_ {
            self.fact(fact, &mut scope);
        }
        match &reaction.trigger {
            c::Trigger::When(triggers) => {
                for case in triggers
                    .iter()
                    .filter(|case| trigger.is_none_or(|action| action == &case.action))
                {
                    self.before_siblings(self.graph.when(&case.action), id, &mut scope);
                }
            }
            c::Trigger::Started => self.before_siblings(&self.graph.model.started, id, &mut scope),
            c::Trigger::After(_) => {}
        }
        if reaction
            .where_
            .iter()
            .any(|fact| matches!(fact.form, c::FactForm::Each(_)))
        {
            for write in &self.footprints[id.0] {
                scope.write(&write.site.action.instance);
            }
        }
        self.steps(&reaction.then, scope);
    }

    fn after(&mut self) -> Vec<Hint<'a>> {
        while let Some((id, scope, following)) = self
            .reaches
            .as_mut()
            .and_then(|trace| trace.after.pop_front())
        {
            if let Some(trace) = &mut self.reaches {
                trace.following = following;
            }
            if let c::Body::Reaction(reaction) = &self.program.declarations[id.0].body {
                self.reaction(id, reaction, scope, None);
            }
        }
        self.reaches
            .take()
            .map_or_else(Vec::new, |trace| trace.hints)
    }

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
                    self.proofs.assume(condition, true, &mut scope);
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
                    let mut writes = Vec::new();
                    walk::steps(body, &mut |expr| {
                        for instance in expression_writes(self.graph, self.footprints, expr) {
                            super::add_once(&mut writes, &instance);
                        }
                    });
                    self.each(each, &mut selected);
                    for instance in &writes {
                        selected.write(instance);
                    }
                    self.steps(body, selected);
                    for instance in writes {
                        scope.write(instance);
                    }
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
                self.proofs.assume(condition, true, &mut selected);
                self.proofs.assume(condition, false, remaining);
                selected
            }
            c::Test::Lookup {
                local,
                value,
                filter,
            } => {
                let result = self.expr(value, remaining);
                let mut selected = remaining.clone();
                self.proofs.present(value, &mut selected);
                selected.set(local.id, result);
                if let Some(filter) = filter {
                    self.expr(filter, &mut selected);
                    self.proofs.assume(filter, true, &mut selected);
                }
                selected
            }
        }
    }

    fn bind(&mut self, bind: &'a c::Bind, scope: &mut Scope<'a>) {
        let mut value = self.expr(&bind.value, scope);
        if bind.missing != c::Missing::Keep
            || bind
                .pattern
                .iter()
                .any(|part| part.missing != c::Missing::Keep)
        {
            self.proofs.present(&bind.value, scope);
        } else if bind.value.value.presence == c::Presence::MaybeMissing {
            let mut selected = scope.clone();
            self.proofs.present(&bind.value, &mut selected);
            scope.remember_presence(selected, &mut value);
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
                self.proofs.assume(condition, true, scope);
            }
        }
    }

    fn each(&mut self, each: &'a c::Each, scope: &mut Scope<'a>) {
        let mut list = project(self.expr(&each.list, scope), &Part::Item);
        self.proofs.present(&each.list, scope);
        for trace in &mut list.traces {
            let tested = scope.tested(trace);
            trace.token = Token::Each(each.local.id, trace.path.clone());
            if tested {
                scope.mark(trace);
            }
        }
        scope.set(each.local.id, list);
        if let Some(filter) = &each.filter {
            self.expr(filter, scope);
            self.proofs.assume(filter, true, scope);
        }
    }

    fn expr(&mut self, expr: &'a c::Expr, scope: &mut Scope<'a>) -> Value<'a> {
        use c::Expression::*;
        match &expr.form {
            Binding(id) => self.narrow(scope.get(*id), expr.value.ty, scope),
            Fields { row, path } => {
                let value = path.iter().fold(self.expr(row, scope), |value, field| {
                    project(value, &Part::Field(&field.name))
                });
                self.narrow(value, expr.value.ty, scope)
            }
            List(items) => {
                let mut list = None::<Value<'a>>;
                for item in items {
                    let value = self.expr(item, scope);
                    if let Some(earlier) = &mut list {
                        let writes = expression_writes(self.graph, self.footprints, item);
                        earlier.forget_members(&writes);
                        earlier.join(value);
                    } else {
                        list = Some(value);
                    }
                }
                wrap(list.unwrap_or_default(), Part::Item)
            }
            Record(fields) => {
                let mut row = Value::default();
                for field in fields {
                    row.extend(wrap(
                        self.expr(&field.value, scope),
                        Part::Field(&field.part),
                    ));
                }
                row
            }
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
                    self.proofs.assume(item, holds, &mut path);
                }
                if let Some(joined) = joined {
                    *scope = joined;
                }
                Value::default()
            }
            Compare(_, left, right) => {
                self.expr(left, scope);
                self.expr(right, scope);
                Value::default()
            }
            Member(expr, _) | IsKind(expr, _) | Not { operand: expr, .. } | Presence(_, expr) => {
                self.expr(expr, scope);
                Value::default()
            }
            Constant(_) | Literal(_) | Now => Value::default(),
        }
    }

    fn narrow(&self, mut value: Value<'a>, ty: c::TypeId, scope: &Scope<'a>) -> Value<'a> {
        if !value.traces.is_empty() {
            let allowed = leaves(&self.program.types, ty);
            value.traces.retain(|trace| {
                allowed.contains(&(trace.origin.kind, trace.path.clone())) && !scope.excluded(trace)
            });
        }
        value
    }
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
