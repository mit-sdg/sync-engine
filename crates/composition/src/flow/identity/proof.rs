use crate::checked::*;

use super::value::{Part, Scope, Summary, Value, project, wrap};

pub(super) struct Proofs<'p, 'a>(pub &'p [Summary<'a>]);

impl<'a> Proofs<'_, 'a> {
    pub fn assume(&self, condition: &'a Expr, holds: bool, scope: &mut Scope<'a>) {
        use Expression::*;
        match &condition.form {
            Member(value, kind) if holds => record_member(scope, value, kind),
            IsKind(value, kind) => scope.restrict_kind(&place(value, scope).traces, kind, holds),
            Presence(test, value) if holds == (*test == PresenceTest::Exists) => {
                self.present(value, scope);
            }
            Call(call) if holds && matches!(call.target, Target::View(_)) => {
                self.view(call, |arg, scope| place(&arg.value, scope), scope);
            }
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
                            record_member(scope, &arg.value, &check.identity);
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
                if let Some((id, mut path)) = binding_path(&arg.value) {
                    path.extend(test.path.iter().cloned());
                    scope.mark_member(id, path, test.kind);
                }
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

pub(super) fn record_member<'a>(scope: &mut Scope<'a>, value: &'a Expr, kind: &'a Identity) {
    scope.record_test(&place(value, scope).traces, kind);
    if let Some((id, path)) = binding_path(value) {
        scope.mark_member(id, path, kind);
    }
}

fn binding_path(expr: &Expr) -> Option<(BindingId, Vec<Part<'_>>)> {
    match &expr.form {
        Expression::Binding(id) => Some((*id, Vec::new())),
        Expression::Fields { row, path } => {
            let (id, mut parts) = binding_path(row)?;
            parts.extend(path.iter().map(|field| Part::Field(&field.name)));
            Some((id, parts))
        }
        _ => None,
    }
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
