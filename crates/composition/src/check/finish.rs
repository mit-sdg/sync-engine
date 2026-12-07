use std::collections::HashMap;

use super::Types;
use crate::checked::*;

pub(super) fn composition(
    types: &Types,
    mut declarations: Vec<Declaration>,
    mut ordering: Vec<Ordering>,
) -> Composition {
    let mut table = Table {
        types,
        known: HashMap::new(),
        mapped: HashMap::new(),
        rows: Vec::new(),
    };
    for declaration in &mut declarations {
        match &mut declaration.body {
            Body::Request(request) => {
                for input in &mut request.inputs {
                    table.value(&mut input.local.value);
                    if let Some(default) = &mut input.default {
                        table.expr(default);
                    }
                }
                if let Some(answer) = &mut request.answer {
                    table.value(answer);
                }
                table.steps(&mut request.steps);
            }
            Body::Reaction(reaction) => {
                table.locals(&mut reaction.locals);
                for fact in &mut reaction.where_ {
                    table.fact(fact);
                }
                table.steps(&mut reaction.then);
            }
            Body::View(view) => {
                table.signature(&mut view.signature);
                table.locals(&mut view.inputs);
                if let ViewBody::Facts(rows) = &mut view.body {
                    table.view_rows(rows);
                }
            }
            Body::Computation(signature) => table.signature(signature),
            Body::Constant(expr) => table.expr(expr),
        }
    }
    for requirement in &mut ordering {
        table.ty(&mut requirement.ty);
    }
    Composition {
        declarations,
        types: table.rows,
        ordering,
        graph: TriggerGraph::default(),
        flow_tree: String::new(),
    }
}

struct Table<'a> {
    types: &'a Types,
    known: HashMap<Type, TypeId>,
    mapped: HashMap<TypeId, TypeId>,
    rows: Vec<Type>,
}

impl Table<'_> {
    fn ty(&mut self, id: &mut TypeId) {
        let source = self.types.root(*id);
        if let Some(&mapped) = self.mapped.get(&source) {
            *id = mapped;
            return;
        }
        let mut ty = self.types.get(source).cloned().unwrap_or(Type::Unit);
        match &mut ty {
            Type::List { element, .. } => self.value(element),
            Type::Row { fields, .. } => self.fields(fields),
            _ => {}
        }
        let mapped = *self.known.entry(ty.clone()).or_insert_with(|| {
            let id = TypeId(self.rows.len());
            self.rows.push(ty);
            id
        });
        self.mapped.insert(source, mapped);
        *id = mapped;
    }

    fn value(&mut self, value: &mut Value) {
        self.ty(&mut value.ty);
    }

    fn fields(&mut self, fields: &mut [Field]) {
        for field in fields {
            self.value(&mut field.value);
        }
    }

    fn locals(&mut self, locals: &mut [Local]) {
        for local in locals {
            self.value(&mut local.value);
        }
    }

    fn signature(&mut self, signature: &mut Signature) {
        self.fields(&mut signature.inputs);
        self.result(&mut signature.result);
    }

    fn result(&mut self, result: &mut ResultShape) {
        if let ResultShape::Row { fields, .. } = result {
            self.fields(fields);
        }
    }

    fn each(&mut self, each: &mut Each) {
        self.value(&mut each.local.value);
        self.expr(&mut each.list);
        if let Some(filter) = &mut each.filter {
            self.expr(filter);
        }
    }

    fn binding(&mut self, binding: &mut Bind) {
        self.expr(&mut binding.value);
        for projection in &mut binding.pattern {
            self.value(&mut projection.local.value);
        }
    }

    fn fact(&mut self, fact: &mut Fact) {
        match &mut fact.form {
            FactForm::Bind(binding) => self.binding(binding),
            FactForm::Each(each) => self.each(each),
            FactForm::Condition(condition) => self.expr(condition),
        }
    }

    fn view_rows(&mut self, rows: &mut ViewRows) {
        self.result(&mut rows.result);
        for line in &mut rows.lines {
            match line {
                ViewLine::Fact(fact) => self.fact(fact),
                ViewLine::Nested { local, rows } => {
                    self.value(&mut local.value);
                    self.view_rows(rows);
                }
            }
        }
        for sort in &mut rows.order_by {
            self.expr(&mut sort.key);
        }
        for bound in rows.limit.iter_mut().chain(rows.offset.iter_mut()) {
            self.expr(bound);
        }
    }

    fn steps(&mut self, steps: &mut [Step]) {
        for step in steps {
            match &mut step.form {
                StepForm::Call(expr)
                | StepForm::Check {
                    condition: expr, ..
                }
                | StepForm::Answer(expr) => self.expr(expr),
                StepForm::Bind(binding) => self.binding(binding),
                StepForm::If { branches, else_ } => {
                    for branch in branches {
                        match &mut branch.test {
                            Test::Condition(condition) => self.expr(condition),
                            Test::Lookup {
                                local,
                                value,
                                filter,
                            } => {
                                self.value(&mut local.value);
                                self.expr(value);
                                if let Some(filter) = filter {
                                    self.expr(filter);
                                }
                            }
                        }
                        self.steps(&mut branch.body);
                    }
                    self.steps(else_);
                }
                StepForm::ForEach { each, body } => {
                    self.each(each);
                    self.steps(body);
                }
                StepForm::Fail(_) | StepForm::CommitError(_) => {}
            }
            for handler in &mut step.handlers {
                if let HandlerAction::Bind(binding) = &mut handler.action {
                    self.binding(binding);
                }
            }
        }
    }

    fn expr(&mut self, expr: &mut Expr) {
        self.value(&mut expr.value);
        match &mut expr.form {
            Expression::Call(call) => {
                self.signature(&mut call.signature);
                for arg in &mut call.arguments {
                    self.expr(&mut arg.value);
                }
            }
            Expression::Record(fields) => {
                for field in fields {
                    self.expr(&mut field.value);
                }
            }
            Expression::List(items) | Expression::And(items) | Expression::Or(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            Expression::Fields { row, path } => {
                self.expr(row);
                self.fields(path);
            }
            Expression::Not { operand: row, .. }
            | Expression::Presence(_, row)
            | Expression::Member(row, _)
            | Expression::IsKind(row, _) => self.expr(row),
            Expression::Comprehension(each, select) => {
                self.each(each);
                self.expr(select);
            }
            Expression::Compare(_, left, right) => {
                self.expr(left);
                self.expr(right);
            }
            Expression::Binding(_)
            | Expression::Constant(_)
            | Expression::Literal(_)
            | Expression::Now => {}
        }
    }
}
