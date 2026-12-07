use crate::checked::*;

use super::value::{Part, Scope, Value, project};

pub(super) fn assume<'a>(condition: &'a Expr, holds: bool, scope: &mut Scope<'a>) {
    use Expression::*;
    match &condition.form {
        And(parts) if holds => {
            for part in parts {
                assume(part, true, scope);
            }
        }
        Or(parts) if !holds => {
            for part in parts {
                assume(part, false, scope);
            }
        }
        And(parts) | Or(parts) => {
            let mut remaining = scope.clone();
            let mut joined: Option<Scope<'a>> = None;
            for part in parts {
                let mut path = remaining.clone();
                assume(part, holds, &mut path);
                if let Some(joined) = &mut joined {
                    joined.join(path);
                } else {
                    joined = Some(path);
                }
                assume(part, !holds, &mut remaining);
            }
            if let Some(joined) = joined {
                *scope = joined;
            }
        }
        Not { count, operand } => assume(operand, holds == count.is_multiple_of(2), scope),
        Member(value, kind) if holds => scope.record_test(&place(value, scope), kind),
        Presence(test, value) if holds == (*test == PresenceTest::Exists) => present(value, scope),
        Compare(_, left, right) => {
            evaluated(left, scope);
            evaluated(right, scope);
        }
        _ => evaluated(condition, scope),
    }
}

fn evaluated<'a>(value: &'a Expr, scope: &mut Scope<'a>) {
    match &value.form {
        Expression::Fields { row, .. } => evaluated(row, scope),
        Expression::Call(call)
            if call.skip_on_missing.is_empty()
                && matches!(
                    call.signature.result,
                    ResultShape::Row {
                        count: RowCount::One,
                        ..
                    }
                ) =>
        {
            present(value, scope)
        }
        _ => {}
    }
}

pub(super) fn present<'a>(value: &'a Expr, scope: &mut Scope<'a>) {
    match &value.form {
        Expression::Fields { row, .. } => present(row, scope),
        Expression::Call(call) if matches!(call.target, Target::Query(_)) => {
            for check in &call.membership_checks {
                if let Some(arg) = call.arguments.iter().find(|arg| arg.part == check.part) {
                    scope.record_test(&place(&arg.value, scope), &check.identity);
                }
            }
        }
        _ => {}
    }
}

fn place<'a>(value: &'a Expr, scope: &Scope<'a>) -> Value<'a> {
    match &value.form {
        Expression::Binding(id) => scope.get(*id),
        Expression::Fields { row, path } => path.iter().fold(place(row, scope), |value, field| {
            project(value, &Part::Field(&field.name))
        }),
        _ => Vec::new(),
    }
}
