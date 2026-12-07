use super::{Checker, Context, Env, Match, effects::Event, headers::RowValue};
use crate::{Kind, checked as c, written as w};

impl Checker<'_> {
    pub(super) fn view(&mut self, view: &w::View, signature: c::Signature) -> c::View {
        let mut env = Env::default();
        let inputs = view
            .inputs
            .iter()
            .zip(&signature.inputs)
            .map(|(input, field)| self.local(&mut env, &input.name, field.value))
            .collect();
        let body = match &view.body {
            w::ViewBody::Facts(lines) => c::ViewBody::Facts(Box::new(self.view_rows(
                view.output.as_ref(),
                lines,
                signature.result.clone(),
                &mut env,
            ))),
            w::ViewBody::Reads(reads) => {
                let mut instances = Vec::new();
                for name in &reads.value {
                    if !self.catalog.has_instance(&name.value) {
                        self.error(Kind::UnknownInstance, name.at);
                    } else if instances.contains(&name.value) {
                        self.error(Kind::DuplicateRead, name.at);
                    } else {
                        instances.push(name.value.clone());
                        let site = self.site(name.at);
                        let errors = self
                            .catalog
                            .reads_errors(&name.value, &mut self.types, site);
                        self.events.extend(errors.into_iter().map(Event::Error));
                    }
                }
                c::ViewBody::Code { reads: instances }
            }
        };
        for (part, field) in view.inputs.iter().zip(&signature.inputs) {
            self.inferred(field.value.ty, part.name.at);
        }
        c::View {
            signature,
            inputs,
            body,
            errors: Vec::new(),
        }
    }

    fn view_rows(
        &mut self,
        row: Option<&w::Row>,
        lines: &[w::ViewLine],
        result: c::ResultShape,
        env: &mut Env,
    ) -> c::ViewRows {
        let (total, declared) = match &result {
            c::ResultShape::Predicate => (false, &[][..]),
            c::ResultShape::Row { count, fields } => {
                (*count == c::RowCount::One, fields.as_slice())
            }
        };
        let mut checked = Vec::new();
        let mut order_by = Vec::new();
        let mut limit = None;
        let mut offset = None;
        for line in lines {
            match &line.value {
                w::ViewLineForm::Fact(fact) => checked.push(c::ViewLine::Fact(
                    self.fact(fact, line.at, env, declared, total),
                )),
                w::ViewLineForm::Nested { name, output, body } => {
                    if !declared.iter().any(|field| field.name == name.value) {
                        self.error(Kind::NestedViewField, name.at);
                    }
                    let shape = self.result(Some(output));
                    let rows = self.view_rows(Some(output), body, shape, &mut env.clone());
                    let value = self.row_value(&rows.result, RowValue::Named);
                    let local = self.local(env, name, value);
                    checked.push(c::ViewLine::Nested {
                        local,
                        rows: Box::new(rows),
                    });
                }
                w::ViewLineForm::OrderBy(keys) => {
                    order_by.extend(keys.iter().map(|key| {
                        let expr = self.expression(&key.key, env, Context::Fact);
                        if expr.value.missing() {
                            self.error(Kind::MissingComparison, expr.site.at);
                        } else {
                            self.order(expr.value, expr.site.at);
                        }
                        let direction = if key.descending.is_some() {
                            c::Direction::Descending
                        } else {
                            c::Direction::Ascending
                        };
                        c::SortKey {
                            key: expr,
                            direction,
                        }
                    }));
                }
                w::ViewLineForm::Limit(bound) | w::ViewLineForm::Offset(bound) => {
                    if total {
                        self.error(Kind::TotalView, line.at);
                    }
                    let bound = self.expression(bound, env, Context::Fact);
                    let count = self.types.builtin("Count");
                    self.compatible(
                        bound.value.ty,
                        count,
                        Match::Same,
                        Kind::TypeMismatch,
                        bound.site.at,
                    );
                    if bound.value.missing() {
                        self.error(Kind::MissingArgument, bound.site.at);
                    }
                    if matches!(line.value, w::ViewLineForm::Limit(_)) {
                        limit = Some(bound);
                    } else {
                        offset = Some(bound);
                    }
                }
            }
        }
        let fields = row
            .into_iter()
            .flat_map(|row| &row.fields)
            .zip(declared)
            .filter_map(|(written, field)| {
                let name = &written.name;
                let Some(_) = env.find(&name.value) else {
                    self.error(Kind::MissingViewField, name.at);
                    self.types.reject_if_unknown(field.value.ty);
                    return None;
                };
                let expr = self.name(name, env);
                if let c::Expression::Binding(id) = expr.form {
                    if self.types.invalid(expr.value.ty) {
                        self.types.reject_if_unknown(field.value.ty);
                    }
                    if expr.value.missing() && !field.value.missing() {
                        self.error(Kind::OptionalViewField, name.at);
                    }
                    self.compatible(
                        expr.value.ty,
                        field.value.ty,
                        Match::Pass,
                        Kind::TypeMismatch,
                        name.at,
                    );
                    self.inferred(field.value.ty, name.at);
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        c::ViewRows {
            result,
            fields,
            lines: checked,
            order_by,
            limit,
            offset,
        }
    }
}
