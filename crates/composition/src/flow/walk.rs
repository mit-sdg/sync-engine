use crate::checked::*;

mod mutable;

pub(crate) use mutable::{VisitMut, declarations_mut, expr_mut};

macro_rules! children {
    ($form:expr, $walk:expr, $each:expr $(, $mutability:tt)?) => {
        match $form {
            Expression::Call(call) => {
                for arg in & $($mutability)? call.arguments {
                    ($walk)(& $($mutability)? arg.value);
                }
            }
            Expression::Record(fields) => {
                for field in fields {
                    ($walk)(& $($mutability)? field.value);
                }
            }
            Expression::List(items) | Expression::And(items) | Expression::Or(items) => {
                for item in items {
                    ($walk)(item);
                }
            }
            Expression::Aggregate(_, row)
            | Expression::Fields { row, .. }
            | Expression::Not { operand: row, .. }
            | Expression::Presence(_, row)
            | Expression::Member(row, _)
            | Expression::IsKind(row, _) => ($walk)(row),
            Expression::Comprehension(each, select) => {
                ($each)(& $($mutability)? **each);
                ($walk)(& $($mutability)? each.list);
                if let Some(filter) = & $($mutability)? each.filter {
                    ($walk)(filter);
                }
                ($walk)(select);
            }
            Expression::Compare(_, left, right) => {
                ($walk)(left);
                ($walk)(right);
            }
            Expression::Binding(_) | Expression::Constant(_) | Expression::Literal(_) | Expression::Now => {}
        }
    };
}

use children;

pub(crate) fn expr<'a>(value: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    children!(&value.form, |child| expr(child, visit), |_| {});
    visit(value);
}

pub(super) fn calls<'a>(declaration: &'a Declaration) -> Vec<(Site, &'a Invocation)> {
    let mut calls = Vec::new();
    let mut visit = |expr: &'a Expr| {
        if let Expression::Call(call) = &expr.form {
            calls.push((expr.site, call.as_ref()));
        }
    };
    match &declaration.body {
        Body::Request(request) => steps(&request.steps, &mut |root| expr(root, &mut visit)),
        Body::Reaction(reaction) => {
            for root in reaction.where_.iter().flat_map(fact) {
                expr(root, &mut visit);
            }
            steps(&reaction.then, &mut |root| expr(root, &mut visit));
        }
        Body::View(view_body) => {
            if let ViewBody::Facts(rows) = &view_body.body {
                view(rows, &mut visit);
            }
        }
        Body::Computation(_) | Body::Constant(_) => {}
    }
    calls
}

pub(super) fn each(items: &Each) -> impl Iterator<Item = &Expr> {
    std::iter::once(&items.list).chain(&items.filter)
}

pub(super) fn fact(fact: &Fact) -> impl Iterator<Item = &Expr> {
    let (first, filter) = match &fact.form {
        FactForm::Bind(bind) => (&bind.value, None),
        FactForm::Condition(condition) => (condition, None),
        FactForm::Each(items) => (&items.list, items.filter.as_ref()),
    };
    std::iter::once(first).chain(filter)
}

pub(super) fn test(test: &Test) -> impl Iterator<Item = &Expr> {
    let (first, filter) = match test {
        Test::Condition(expr) => (expr, None),
        Test::Lookup { value, filter, .. } => (value, filter.as_ref()),
    };
    std::iter::once(first).chain(filter)
}

pub(super) fn simple(form: &StepForm) -> Option<&Expr> {
    match form {
        StepForm::Call(expr)
        | StepForm::Check {
            condition: expr, ..
        }
        | StepForm::Answer(expr) => Some(expr),
        StepForm::Bind(bind) => Some(&bind.value),
        StepForm::If { .. }
        | StepForm::ForEach { .. }
        | StepForm::Fail(_)
        | StepForm::CommitError(_) => None,
    }
}

pub(super) fn view<'a>(rows: &'a ViewRows, visit: &mut impl FnMut(&'a Expr)) {
    for line in &rows.lines {
        match line {
            ViewLine::Fact(line) => {
                for part in fact(line) {
                    expr(part, visit);
                }
            }
            ViewLine::Nested { rows, .. } => view(rows, visit),
        }
    }
    for part in rows
        .order_by
        .iter()
        .map(|key| &key.key)
        .chain(&rows.limit)
        .chain(&rows.offset)
    {
        expr(part, visit);
    }
}

pub(super) fn steps<'a>(body: &'a [Step], visit: &mut impl FnMut(&'a Expr)) {
    for step in body {
        match &step.form {
            StepForm::If { branches, else_ } => {
                for branch in branches {
                    for value in test(&branch.test) {
                        visit(value);
                    }
                    steps(&branch.body, visit);
                }
                steps(else_, visit);
            }
            StepForm::ForEach { each: items, body } => {
                for value in each(items) {
                    visit(value);
                }
                steps(body, visit);
            }
            form => {
                if let Some(value) = simple(form) {
                    visit(value);
                }
            }
        }
        for handler in &step.handlers {
            if let HandlerAction::Bind(binding) = &handler.action {
                visit(&binding.value);
            }
        }
    }
}

pub(super) fn continuing_steps<'a>(steps: &'a [Step], roots: &mut Vec<&'a Expr>) -> bool {
    let start = roots.len();
    for step in steps {
        match &step.form {
            StepForm::If { branches, else_ } => {
                let mut continues = false;
                for branch in branches {
                    let start = roots.len();
                    roots.extend(test(&branch.test));
                    if continuing_steps(&branch.body, roots) {
                        continues = true;
                    } else {
                        roots.truncate(start);
                    }
                }
                if !continuing_steps(else_, roots) && !continues {
                    roots.truncate(start);
                    return false;
                }
            }
            StepForm::ForEach { each: items, body } => {
                roots.extend(each(items));
                continuing_steps(body, roots);
            }
            StepForm::Answer(_) | StepForm::Fail(_) | StepForm::CommitError(_) => {
                roots.truncate(start);
                return false;
            }
            form => roots.extend(simple(form)),
        }
        for handler in &step.handlers {
            if let HandlerAction::Bind(bind) = &handler.action {
                roots.push(&bind.value);
            }
        }
    }
    true
}
