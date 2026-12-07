use crate::checked::*;

use super::value::{Part, Scope, Summary, Value, project, wrap};

pub(super) struct Proofs<'p, 'a>(pub &'p [Summary<'a>]);

impl<'a> Proofs<'_, 'a> {
    pub fn assume(&self, condition: &'a Expr, holds: bool, scope: &mut Scope<'a>) {
        use Expression::*;
        match &condition.form {
            And(parts) if holds => {
                for part in parts {
                    self.assume(part, true, scope);
                }
            }
            Or(parts) if !holds => {
                for part in parts {
                    self.assume(part, false, scope);
                }
            }
            And(parts) | Or(parts) => {
                let mut remaining = scope.clone();
                let mut joined: Option<Scope<'a>> = None;
                for part in parts {
                    let mut path = remaining.clone();
                    self.assume(part, holds, &mut path);
                    if let Some(joined) = &mut joined {
                        joined.join(path);
                    } else {
                        joined = Some(path);
                    }
                    self.assume(part, !holds, &mut remaining);
                }
                if let Some(joined) = joined {
                    *scope = joined;
                }
            }
            Not { count, operand } => {
                self.assume(operand, holds == count.is_multiple_of(2), scope);
            }
            Member(value, kind) if holds => scope.record_test(&place(value, scope).traces, kind),
            IsKind(value, kind) => scope.restrict_kind(&place(value, scope).traces, kind, holds),
            Presence(test, value) if holds == (*test == PresenceTest::Exists) => {
                self.present(value, scope);
            }
            Call(call) if holds && matches!(call.target, Target::View(_)) => {
                self.view(call, |arg, scope| place(&arg.value, scope), scope);
            }
            Compare(_, left, right) => {
                self.evaluated(left, scope);
                self.evaluated(right, scope);
            }
            _ => self.evaluated(condition, scope),
        }
    }

    fn evaluated(&self, value: &'a Expr, scope: &mut Scope<'a>) {
        match &value.form {
            Expression::Fields { row, .. } => self.evaluated(row, scope),
            Expression::Call(call) if total_row(call) => self.present(value, scope),
            _ => {}
        }
    }

    pub fn present(&self, value: &'a Expr, scope: &mut Scope<'a>) {
        match &value.form {
            Expression::Binding(id) => scope.assume_present(*id),
            Expression::Fields { row, .. } => self.present(row, scope),
            Expression::Call(call) => match call.target {
                Target::Query(_) => {
                    for check in &call.membership_checks {
                        if let Some(arg) = call.arguments.iter().find(|arg| arg.part == check.part)
                        {
                            scope.record_test(&place(&arg.value, scope).traces, &check.identity);
                        }
                    }
                }
                Target::View(_) if matches!(call.signature.result, ResultShape::Row { .. }) => {
                    self.view(call, |arg, scope| place(&arg.value, scope), scope);
                }
                _ => {}
            },
            _ => {}
        }
    }

    pub fn view(
        &self,
        call: &'a Invocation,
        argument: impl Fn(&'a Argument, &Scope<'a>) -> Value<'a>,
        scope: &mut Scope<'a>,
    ) {
        let Target::View(id) = call.target else {
            return;
        };
        let summary = &self.0[id.0];
        for test in &summary.tested {
            if let Some(arg) = call.arguments.iter().find(|arg| arg.part == test.input) {
                let value = test.path.iter().fold(argument(arg, scope), project);
                scope.record_test(&value.traces, test.kind);
            }
        }
        for test in &summary.excluded {
            if let Some(arg) = call.arguments.iter().find(|arg| arg.part == test.input) {
                let value = test.path.iter().fold(argument(arg, scope), project);
                scope.restrict_kind(&value.traces, test.kind, false);
            }
        }
    }
}

pub(super) fn total_row(call: &Invocation) -> bool {
    call.skip_on_missing.is_empty()
        && matches!(
            call.signature.result,
            ResultShape::Row {
                count: RowCount::One,
                ..
            }
        )
}

fn place<'a>(value: &'a Expr, scope: &Scope<'a>) -> Value<'a> {
    match &value.form {
        Expression::Binding(id) => scope.get(*id),
        Expression::Fields { row, path } => path.iter().fold(place(row, scope), |value, field| {
            project(value, &Part::Field(&field.name))
        }),
        Expression::Record(fields) => {
            let mut found = Value::default();
            for field in fields {
                found.extend(wrap(place(&field.value, scope), Part::Field(&field.part)));
            }
            found
        }
        _ => Value::default(),
    }
}
