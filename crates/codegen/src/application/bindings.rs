//! Binding uses in checked bodies.

use composition::checked as c;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Reads(HashMap<c::BindingId, usize>);

impl Reads {
    pub fn keep(&mut self, id: c::BindingId) {
        *self.0.entry(id).or_default() += 1;
    }

    pub fn contains(&self, binding: &c::BindingId) -> bool {
        self.0.contains_key(binding)
    }

    pub fn once(&self, id: c::BindingId) -> bool {
        self.0.get(&id) == Some(&1)
    }

    fn expressions<'a>(&mut self, expressions: impl IntoIterator<Item = &'a c::Expr>) {
        for expression in expressions {
            self.expression(expression);
        }
    }

    fn expression(&mut self, expr: &c::Expr) {
        use c::Expression::*;
        match &expr.form {
            Binding(id) => {
                self.keep(*id);
            }
            Call(call) => self.expressions(call.arguments.iter().map(|arg| &arg.value)),
            Record(fields) => self.expressions(fields.iter().map(|arg| &arg.value)),
            List(items) | And(items) | Or(items) => self.expressions(items),
            Aggregate(_, row)
            | Fields { row, .. }
            | Not { operand: row, .. }
            | Presence(_, row)
            | Member(row, _)
            | IsKind(row, _) => self.expression(row),
            Compare(_, left, right) => self.expressions([left.as_ref(), right.as_ref()]),
            Comprehension(each, select) => {
                self.each(each);
                self.expression(select);
            }
            Constant(_) | Literal(_) | Now => {}
        }
    }

    fn each(&mut self, each: &c::Each) {
        self.expression(&each.list);
        self.expressions(&each.filter);
    }

    pub fn fact(&mut self, fact: &c::Fact) {
        match &fact.form {
            c::FactForm::Bind(bind) => self.expression(&bind.value),
            c::FactForm::Condition(condition) => self.expression(condition),
            c::FactForm::Each(each) => self.each(each),
        }
    }

    pub fn steps(&mut self, steps: &[c::Step]) {
        use c::StepForm::*;
        for step in steps {
            match &step.form {
                Bind(bind) => self.expression(&bind.value),
                Call(expr)
                | Check {
                    condition: expr, ..
                }
                | Answer(expr) => self.expression(expr),
                If { branches, else_ } => {
                    for branch in branches {
                        match &branch.test {
                            c::Test::Condition(expr) => self.expression(expr),
                            c::Test::Lookup { value, filter, .. } => {
                                self.expression(value);
                                self.expressions(filter);
                            }
                        }
                        self.steps(&branch.body);
                    }
                    self.steps(else_);
                }
                ForEach { each, body } => {
                    self.each(each);
                    self.steps(body);
                }
                Fail(_) | CommitError(_) => {}
            }
            for handler in &step.handlers {
                if let c::HandlerAction::Bind(bind) = &handler.action {
                    self.expression(&bind.value);
                }
            }
        }
    }

    pub fn view(&mut self, rows: &c::ViewRows) {
        for &id in &rows.fields {
            self.keep(id);
        }
        for line in &rows.lines {
            match line {
                c::ViewLine::Fact(fact) => self.fact(fact),
                c::ViewLine::Nested { rows, .. } => self.view(rows),
            }
        }
        self.expressions(
            rows.order_by
                .iter()
                .map(|key| &key.key)
                .chain(&rows.limit)
                .chain(&rows.offset),
        );
    }
}
