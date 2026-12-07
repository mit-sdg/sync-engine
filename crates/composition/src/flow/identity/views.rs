use super::super::add_once;
use crate::checked as c;

use super::{
    Check,
    calls::argument,
    value::{Part, Scope, Token, Value, project, wrap},
};

impl<'a> Check<'a, '_> {
    pub(super) fn view(
        &mut self,
        rows: &'a c::ViewRows,
        scope: &mut Scope<'a>,
    ) -> Vec<(&'a str, Value<'a>)> {
        for line in &rows.lines {
            match line {
                c::ViewLine::Fact(fact) => self.fact(fact, scope),
                c::ViewLine::Nested { local, rows } => {
                    let fields = self.view(rows, &mut scope.clone());
                    scope.set(local.id, row_value(&rows.result, fields, true));
                }
            }
        }
        for expr in rows
            .order_by
            .iter()
            .map(|key| &key.key)
            .chain(&rows.limit)
            .chain(&rows.offset)
        {
            self.expr(expr, scope);
        }
        let c::ResultShape::Row { fields, .. } = &rows.result else {
            return Vec::new();
        };
        fields
            .iter()
            .zip(&rows.fields)
            .map(|(field, id)| {
                (
                    field.name.as_str(),
                    self.narrow(scope.get(*id), field.value.ty, scope),
                )
            })
            .collect()
    }

    pub(super) fn view_result(
        &self,
        expr: &'a c::Expr,
        call: &'a c::Invocation,
        parts: &[(&str, Value<'a>)],
    ) -> Option<Value<'a>> {
        let c::Target::View(id) = call.target else {
            return None;
        };
        let fields = self.proofs.0[id.0].fields.as_ref()?;
        let fields = fields
            .iter()
            .map(|(name, value)| {
                let mut result = Value::default();
                result.members.clone_from(&value.members);
                for output in &value.traces {
                    let input = output
                        .origin
                        .path
                        .iter()
                        .fold(argument(parts, output.origin.input), project);
                    for source in input
                        .traces
                        .into_iter()
                        .filter(|trace| trace.origin.kind == output.origin.kind)
                    {
                        let mut trace = source;
                        trace.path = output.path.clone();
                        trace.token = Token::Call(
                            expr.site,
                            std::iter::once(Part::Field(name))
                                .chain(output.path.iter().cloned())
                                .collect(),
                        );
                        add_once(&mut result.traces, &trace);
                    }
                }
                (*name, result)
            })
            .collect();
        let mut ty = expr.value.ty;
        if let c::ResultShape::Row {
            count: c::RowCount::Many,
            ..
        } = call.signature.result
            && let c::Type::List { element, .. } = &self.program.types[ty.0]
        {
            ty = element.ty;
        }
        let named = !matches!(&call.signature.result,
                c::ResultShape::Row { fields, .. } if matches!(fields.as_slice(), [field] if field.value.ty == ty));
        Some(row_value(&call.signature.result, fields, named))
    }
}

fn row_value<'a>(
    shape: &c::ResultShape,
    fields: Vec<(&'a str, Value<'a>)>,
    named: bool,
) -> Value<'a> {
    let mut row = Value::default();
    for (name, field) in fields {
        row.extend(if named {
            wrap(field, Part::Field(name))
        } else {
            field
        });
    }
    if matches!(
        shape,
        c::ResultShape::Row {
            count: c::RowCount::Many,
            ..
        }
    ) {
        wrap(row, Part::Item)
    } else {
        row
    }
}
