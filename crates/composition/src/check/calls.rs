use std::collections::HashSet;

use super::{
    Checker, Context, Env, Header, Match, Types,
    catalog::{Callable, member_errors},
    effects::{CallEvent, Event},
    headers::RowValue,
};
use crate::{Kind, Position, checked as c, written as w};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CallUse {
    Expression,
    Action,
    Answer,
    AnswerField,
    Row,
}

impl Checker<'_> {
    pub(super) fn concept_call(&mut self, name: &w::QualifiedName) -> Option<Callable> {
        let instance = &name.concept.value;
        if !self.catalog.has_instance(instance) {
            self.error(Kind::UnknownInstance, name.concept.at);
            return None;
        }
        let found = self
            .catalog
            .call(instance, &name.item.value, &mut self.types);
        if found.is_none() {
            self.error(Kind::UnknownCall, name.item.at);
        }
        found
    }

    fn callable(&mut self, target: &w::CallTarget) -> Option<Callable> {
        match target {
            w::CallTarget::Concept(name) => self.concept_call(name),
            w::CallTarget::Local(name) => {
                if let Some(&id) = self.globals.get(&name.value) {
                    let (target, signature) = match &self.headers[id.0] {
                        Header::View(signature) => (c::Target::View(id), signature),
                        Header::Computation(signature) => (c::Target::Computation(id), signature),
                        _ => {
                            self.error(Kind::UnknownCall, name.at);
                            return None;
                        }
                    };
                    Some(Callable {
                        target,
                        signature: signature.clone(),
                        checks: Vec::new(),
                        refusals: Vec::new(),
                    })
                } else {
                    self.error(Kind::UnknownCall, name.at);
                    None
                }
            }
        }
    }

    pub(super) fn call_expr(
        &mut self,
        call: &w::Call,
        at: Position,
        env: &Env,
        context: Context,
        usage: CallUse,
    ) -> c::Expr {
        if let w::CallTarget::Local(name) = &call.target
            && !self.globals.contains_key(&name.value)
            && let Some(aggregate) = aggregate(&name.value)
            && matches!(usage, CallUse::Expression | CallUse::AnswerField)
        {
            return self.aggregate(aggregate, &call.arguments, at, env, context);
        }
        let Some(callable) = self.callable(&call.target) else {
            return self.invalid(at);
        };
        let action = matches!(callable.target, c::Target::Action(_));
        if usage == CallUse::Action && !action {
            self.error(Kind::ExpectedAction, at);
        } else if usage == CallUse::Answer
            && !matches!(callable.target, c::Target::View(_) | c::Target::Query(_))
        {
            self.error(Kind::AnswerCall, at);
        } else if action && context != Context::Step {
            self.error(Kind::ActionInRead, at);
        }
        let site = self.site(at);
        let mut arguments = Vec::new();
        let mut skip_on_missing = Vec::new();
        let mut supplied = HashSet::new();
        let mut argument_error = false;
        let mut arg_env = env.clone();
        for arg in &call.arguments {
            let Some(part) = self.argument_part(arg, &callable.signature.inputs) else {
                argument_error = true;
                continue;
            };
            if !supplied.insert(&part.name) {
                self.error(Kind::DuplicatePart, arg.at);
                continue;
            }
            let start = self.events.len();
            let value = self.argument_expr(arg, &arg_env, context);
            if self.events[start..].iter().any(Event::action) {
                arg_env.action();
            }
            if self.action_row(value.value.ty) {
                self.error(Kind::ActionRow, value.site.at);
            } else {
                self.match_argument(value.value, part.value, value.site.at);
            }
            if value.value.missing() && !part.value.missing() {
                if context.skips_missing() {
                    skip_on_missing.push(part.name.clone());
                } else {
                    self.error(Kind::MissingArgument, value.site.at);
                }
            }
            arguments.push(c::Argument {
                part: part.name.clone(),
                value,
            });
        }
        if !argument_error
            && callable
                .signature
                .inputs
                .iter()
                .any(|p| !p.value.missing() && !supplied.contains(&p.name))
        {
            self.error(Kind::MissingPart, at);
        }
        let row = if action {
            RowValue::Action
        } else if usage == CallUse::Row
            || matches!(usage, CallUse::Answer | CallUse::AnswerField)
                && matches!(callable.target, c::Target::View(_))
        {
            RowValue::Named
        } else {
            RowValue::Expression
        };
        let mut value = self.row_value(&callable.signature.result, row);
        if !skip_on_missing.is_empty() {
            if matches!(
                callable.signature.result,
                c::ResultShape::Row {
                    count: c::RowCount::Many,
                    ..
                }
            ) {
                self.diagnostics.push(crate::CheckDiagnostic {
                    file: self.file,
                    diagnostic: crate::messages::skipped_many(at, &skip_on_missing),
                });
            } else {
                value = value.maybe(true);
            }
        }
        if action && usage != CallUse::Action && self.types.get(value.ty) == Some(&c::Type::Unit) {
            self.error(Kind::NoValue, at);
            value.ty = Types::INVALID;
        }
        if usage == CallUse::Answer && value.missing() {
            self.error(Kind::AnswerLookup, at);
        }
        let checks: Vec<_> = callable
            .checks
            .iter()
            .filter(|check| {
                arguments
                    .iter()
                    .find(|arg| arg.part == check.part)
                    .is_some_and(|arg| {
                        !arg_env.member(&arg.value, &check.identity) && !definitely_none(&arg.value)
                    })
            })
            .cloned()
            .collect();
        let mut errors = member_errors(&callable, site, &checks);
        let mut catches = callable.refusals.clone();
        for check in &callable.checks {
            if !catches.contains(&check.code) {
                catches.push(check.code.clone());
            }
        }
        if let c::Target::Action(action) = &callable.target {
            errors.extend(callable.refusals.iter().map(|code| c::ErrorSource {
                code: code.clone(),
                site,
                origin: c::ErrorOrigin::Refusal(action.clone()),
            }));
        }
        self.events.push(Event::Call(CallEvent {
            site,
            target: callable.target.clone(),
            errors: errors.clone(),
            catches,
            condition: None,
        }));
        self.expr(
            at,
            value,
            c::Expression::Call(Box::new(c::Invocation {
                target: callable.target,
                arguments,
                signature: callable.signature,
                membership_checks: callable.checks,
                skip_on_missing,
                errors,
            })),
        )
    }

    fn argument_part<'f>(
        &mut self,
        arg: &w::Argument,
        inputs: &'f [c::Field],
    ) -> Option<&'f c::Field> {
        if !matches!(arg.value, w::ArgumentForm::Labelled { .. })
            && let [part] = inputs
        {
            return Some(part);
        }
        let Some(name) = argument_name(arg) else {
            self.error(Kind::UnlabelledArgument, arg.at);
            return None;
        };
        let found = inputs.iter().find(|part| part.name == name.value);
        if found.is_none() {
            self.error(Kind::UnknownPart, name.at);
        }
        found
    }

    pub(super) fn argument_expr(
        &mut self,
        arg: &w::Argument,
        env: &Env,
        context: Context,
    ) -> c::Expr {
        match &arg.value {
            w::ArgumentForm::Labelled { value, .. } | w::ArgumentForm::Unlabelled(value) => {
                self.expression(value, env, context)
            }
            w::ArgumentForm::Shorthand { name, fields } => {
                let mut value = self.name(name, env);
                for field in fields {
                    value = self.project(value, field, env);
                }
                value
            }
        }
    }

    fn match_argument(&mut self, actual: c::Value, expected: c::Value, at: Position) {
        if !self.compatible(actual.ty, expected.ty, Match::Pass, Kind::TypeMismatch, at)
            && let Some(c::Type::Identity(kinds)) = self.types.get(expected.ty)
            && let Some(c::Type::Row { fields, .. }) = self.types.get(actual.ty)
            && let Some(field) = fields.iter().find(|field| {
                matches!(self.types.get(field.value.ty),
                Some(c::Type::Identity(found)) if found.iter().all(|kind| kinds.contains(kind)))
            })
            && let Some(diagnostic) = self.diagnostics.last_mut()
        {
            crate::messages::row_argument(&mut diagnostic.diagnostic, &field.name);
        }
    }

    fn aggregate(
        &mut self,
        aggregate: c::Aggregate,
        args: &[w::Argument],
        at: Position,
        env: &Env,
        context: Context,
    ) -> c::Expr {
        let [arg] = args else {
            self.error(
                if args.is_empty() {
                    Kind::MissingPart
                } else {
                    Kind::UnlabelledArgument
                },
                at,
            );
            return self.invalid(at);
        };
        let Some(part) = self
            .argument_part(
                arg,
                &[c::Field {
                    name: "list".into(),
                    value: c::Value::present(Types::INVALID),
                }],
            )
            .map(|part| part.name.clone())
        else {
            return self.invalid(at);
        };
        let list = self.argument_expr(arg, env, context);
        let element = self.element(list.value, list.site.at);
        use c::Aggregate::*;
        let value = match aggregate {
            Count => c::Value::present(self.types.builtin("Count")).maybe(list.value.missing()),
            Sum => element.maybe(list.value.missing()),
            Min | Max => {
                if element.missing() {
                    self.error(Kind::MissingComparison, at);
                } else {
                    self.order(element, at);
                }
                element.maybe(true)
            }
            First => element.maybe(true),
            Distinct => list.value,
        };
        let result = c::ResultShape::Row {
            count: if value.missing() {
                c::RowCount::Optional
            } else {
                c::RowCount::One
            },
            fields: vec![c::Field {
                name: "value".into(),
                value,
            }],
        };
        self.expr(
            at,
            value,
            c::Expression::Call(Box::new(c::Invocation {
                target: c::Target::Aggregate(aggregate),
                signature: c::Signature {
                    inputs: vec![c::Field {
                        name: part.clone(),
                        value: list.value,
                    }],
                    result,
                },
                arguments: vec![c::Argument { part, value: list }],
                membership_checks: Vec::new(),
                skip_on_missing: Vec::new(),
                errors: Vec::new(),
            })),
        )
    }
}

fn aggregate(name: &str) -> Option<c::Aggregate> {
    use c::Aggregate::*;
    Some(match name {
        "count" => Count,
        "sum" => Sum,
        "min" => Min,
        "max" => Max,
        "distinct" => Distinct,
        "first" => First,
        _ => return None,
    })
}

fn definitely_none(expr: &c::Expr) -> bool {
    matches!(expr.form, c::Expression::Literal(c::Literal::None))
}

pub(super) fn argument_name(arg: &w::Argument) -> Option<&w::Name> {
    match &arg.value {
        w::ArgumentForm::Labelled { name, .. } => Some(name),
        w::ArgumentForm::Shorthand { name, fields } => Some(fields.last().unwrap_or(name)),
        w::ArgumentForm::Unlabelled(_) => None,
    }
}
