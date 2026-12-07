use crate::checked::*;

pub(crate) trait VisitMut {
    fn value(&mut self, _: &mut Value) {}
    fn call(&mut self, _: Site, _: &mut Invocation) {}
}

pub(crate) fn declarations_mut(declarations: &mut [Declaration], visit: &mut impl VisitMut) {
    for declaration in declarations {
        match &mut declaration.body {
            Body::Request(request) => {
                for input in &mut request.inputs {
                    visit.value(&mut input.local.value);
                    if let Some(default) = &mut input.default {
                        expr(default, visit);
                    }
                }
                if let Some(answer) = &mut request.answer {
                    visit.value(answer);
                }
                steps(&mut request.steps, visit);
            }
            Body::Reaction(reaction) => {
                locals(&mut reaction.locals, visit);
                for fact in &mut reaction.where_ {
                    fact_expr(fact, visit);
                }
                steps(&mut reaction.then, visit);
            }
            Body::View(view) => {
                signature(&mut view.signature, visit);
                locals(&mut view.inputs, visit);
                if let ViewBody::Facts(rows) = &mut view.body {
                    view_rows(rows, visit);
                }
            }
            Body::Computation(heading) => signature(heading, visit),
            Body::Constant(value) => expr(value, visit),
        }
    }
}

fn locals(locals: &mut [Local], visit: &mut impl VisitMut) {
    for local in locals {
        visit.value(&mut local.value);
    }
}

fn fields(fields: &mut [Field], visit: &mut impl VisitMut) {
    for field in fields {
        visit.value(&mut field.value);
    }
}

fn result(result: &mut ResultShape, visit: &mut impl VisitMut) {
    if let ResultShape::Row {
        fields: columns, ..
    } = result
    {
        fields(columns, visit);
    }
}

fn signature(signature: &mut Signature, visit: &mut impl VisitMut) {
    fields(&mut signature.inputs, visit);
    result(&mut signature.result, visit);
}

fn each(each: &mut Each, visit: &mut impl VisitMut) {
    visit.value(&mut each.local.value);
    expr(&mut each.list, visit);
    if let Some(filter) = &mut each.filter {
        expr(filter, visit);
    }
}

fn binding(binding: &mut Bind, visit: &mut impl VisitMut) {
    expr(&mut binding.value, visit);
    for projection in &mut binding.pattern {
        visit.value(&mut projection.local.value);
    }
}

fn fact_expr(fact: &mut Fact, visit: &mut impl VisitMut) {
    match &mut fact.form {
        FactForm::Bind(bind) => binding(bind, visit),
        FactForm::Each(items) => each(items, visit),
        FactForm::Condition(condition) => expr(condition, visit),
    }
}

fn view_rows(rows: &mut ViewRows, visit: &mut impl VisitMut) {
    result(&mut rows.result, visit);
    for line in &mut rows.lines {
        match line {
            ViewLine::Fact(fact) => fact_expr(fact, visit),
            ViewLine::Nested { local, rows } => {
                visit.value(&mut local.value);
                view_rows(rows, visit);
            }
        }
    }
    for part in rows
        .order_by
        .iter_mut()
        .map(|key| &mut key.key)
        .chain(&mut rows.limit)
        .chain(&mut rows.offset)
    {
        expr(part, visit);
    }
}

fn steps(body: &mut [Step], visit: &mut impl VisitMut) {
    for step in body {
        match &mut step.form {
            StepForm::Call(value)
            | StepForm::Answer(value)
            | StepForm::Check {
                condition: value, ..
            } => expr(value, visit),
            StepForm::Bind(bind) => binding(bind, visit),
            StepForm::If { branches, else_ } => {
                for branch in branches {
                    match &mut branch.test {
                        Test::Condition(condition) => expr(condition, visit),
                        Test::Lookup {
                            local,
                            value,
                            filter,
                        } => {
                            visit.value(&mut local.value);
                            expr(value, visit);
                            if let Some(filter) = filter {
                                expr(filter, visit);
                            }
                        }
                    }
                    steps(&mut branch.body, visit);
                }
                steps(else_, visit);
            }
            StepForm::ForEach { each: items, body } => {
                each(items, visit);
                steps(body, visit);
            }
            StepForm::Fail(_) | StepForm::CommitError(_) => {}
        }
        for handler in &mut step.handlers {
            if let HandlerAction::Bind(bind) = &mut handler.action {
                binding(bind, visit);
            }
        }
    }
}

pub(crate) fn expr_mut(expr: &mut Expr, visit: &mut impl FnMut(&mut Expr)) {
    super::children!(&mut expr.form, |child| expr_mut(child, visit), |_| {}, mut);
    visit(expr);
}

fn expr(value: &mut Expr, visit: &mut impl VisitMut) {
    visit.value(&mut value.value);
    super::children!(
        &mut value.form,
        |child| expr(child, visit),
        |each: &mut Each| visit.value(&mut each.local.value),
        mut
    );
    match &mut value.form {
        Expression::Call(call) => {
            signature(&mut call.signature, visit);
            visit.call(value.site, call);
        }
        Expression::Fields { path, .. } => fields(path, visit),
        _ => {}
    }
}
