use composition::checked::{Expr, Expression, Target};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FlowUse {
    None,
    Read,
    Write,
}

pub(super) fn flow_use(expr: &Expr) -> FlowUse {
    use Expression::*;
    use FlowUse::{None, Read, Write};
    match &expr.form {
        Now => Read,
        Member(value, _) => Read.max(flow_use(value)),
        Call(call) => {
            let access = match call.target {
                Target::Action(_) => Write,
                Target::Query(_) | Target::View(_) => Read,
                Target::Computation(_) => None,
            };
            call.arguments
                .iter()
                .map(|arg| flow_use(&arg.value))
                .fold(access, FlowUse::max)
        }
        Aggregate(_, row)
        | Fields { row, .. }
        | Not { operand: row, .. }
        | Presence(_, row)
        | IsKind(row, _) => flow_use(row),
        List(items) | And(items) | Or(items) => items.iter().map(flow_use).max().unwrap_or(None),
        Record(fields) => fields
            .iter()
            .map(|field| flow_use(&field.value))
            .max()
            .unwrap_or(None),
        Compare(_, left, right) => flow_use(left).max(flow_use(right)),
        Comprehension(each, select) => each
            .filter
            .as_ref()
            .map_or(None, flow_use)
            .max(flow_use(&each.list))
            .max(flow_use(select)),
        Binding(_) | Constant(_) | Literal(_) => None,
    }
}
