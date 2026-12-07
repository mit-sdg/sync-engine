use crate::checked::*;

pub(super) fn expr<'a>(value: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    match &value.form {
        Expression::Call(call) => args(&call.arguments, visit),
        Expression::Record(fields) => args(fields, visit),
        Expression::List(items) | Expression::And(items) | Expression::Or(items) => {
            for item in items {
                expr(item, visit);
            }
        }
        Expression::Fields { row, .. }
        | Expression::Not { operand: row, .. }
        | Expression::Presence(_, row)
        | Expression::Member(row, _)
        | Expression::IsKind(row, _) => expr(row, visit),
        Expression::Comprehension(items, select) => {
            for part in each(items) {
                expr(part, visit);
            }
            expr(select, visit);
        }
        Expression::Compare(_, left, right) => {
            expr(left, visit);
            expr(right, visit);
        }
        Expression::Binding(_)
        | Expression::Constant(_)
        | Expression::Literal(_)
        | Expression::Now => {}
    }
    visit(value);
}

fn args<'a>(arguments: &'a [Argument], visit: &mut impl FnMut(&'a Expr)) {
    for arg in arguments {
        expr(&arg.value, visit);
    }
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
