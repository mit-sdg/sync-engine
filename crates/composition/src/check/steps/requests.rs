use std::collections::HashSet;

use super::{Checker, Context, Env, Exit, Flow, Types};
use crate::check::{
    Match,
    calls::{CallUse, argument_name},
};
use crate::{Kind, Position, checked as c, written as w};

impl Checker<'_> {
    pub(in crate::check) fn request(
        &mut self,
        request: &w::Request,
        fields: &[c::Field],
    ) -> c::Request {
        let mut env = Env::default();
        let inputs: Vec<_> = request
            .inputs
            .iter()
            .zip(fields)
            .map(|(input, field)| {
                let default = input.default.as_ref().map(|default| {
                    if !fixed_default(default) {
                        self.error(Kind::InvalidDefault, default.at);
                        return self.invalid(default.at);
                    }
                    let expr = self.expression(default, &Env::default(), Context::Literal);
                    self.compatible(
                        expr.value.ty,
                        field.value.ty,
                        Match::Pass,
                        Kind::TypeMismatch,
                        default.at,
                    );
                    if expr.value.missing() && !field.value.missing() {
                        self.error(Kind::MissingArgument, default.at);
                    }
                    expr
                });
                let local = self.local(
                    &mut env,
                    input.local.as_ref().unwrap_or(&input.parameter.name),
                    field.value,
                );
                c::Input {
                    part: field.name.clone(),
                    local,
                    default,
                }
            })
            .collect();
        self.written_errors.push(c::ErrorSource {
            code: "BadInput".into(),
            site: self.site(request.name.at),
            origin: c::ErrorOrigin::BadInput,
        });
        let (steps, exit) = self.steps(&request.steps, &mut env, Flow::Request);
        if exit == Exit::FallsThrough {
            self.error(Kind::MissingExit, request.name.at);
        }
        for (input, field) in request.inputs.iter().zip(fields) {
            self.inferred(field.value.ty, input.parameter.name.at);
        }
        if let Some(answer) = self.answer {
            self.inferred(answer.ty, request.name.at);
        }
        c::Request {
            address: request.address.as_ref().map_or_else(
                || request.name.value.clone(),
                |address| crate::decode_text(&address.value),
            ),
            inputs,
            steps,
            answer: self.answer,
            errors: Vec::new(),
            writes: false,
        }
    }

    pub(super) fn answer(&mut self, answer: &w::Answer, env: &Env, at: Position) -> c::Expr {
        match answer {
            w::Answer::Call(call) => self.call_expr(call, at, env, Context::Read, CallUse::Answer),
            w::Answer::Fields(fields) => {
                let mut seen = HashSet::new();
                let arguments: Vec<_> = fields
                    .iter()
                    .filter_map(|field| {
                        let Some(name) = argument_name(field) else {
                            self.error(Kind::UnnamedAnswerField, field.at);
                            return None;
                        };
                        if !seen.insert(&name.value) {
                            self.error(Kind::DuplicatePart, name.at);
                        }
                        let mut value = match &field.value {
                            w::ArgumentForm::Labelled { value, .. } => {
                                self.answer_field(value, env)
                            }
                            _ => self.argument_expr(field, env, Context::Read),
                        };
                        if self.action_row(value.value.ty) {
                            self.error(Kind::ActionRow, value.site.at);
                            value.value.ty = Types::INVALID;
                        }
                        Some(c::Argument {
                            part: name.value.clone(),
                            value,
                        })
                    })
                    .collect();
                let fields = arguments
                    .iter()
                    .map(|arg| c::Field {
                        name: arg.part.clone(),
                        value: arg.value.value,
                    })
                    .collect();
                let ty = self.types.known(c::Type::Row {
                    fields,
                    source: c::RowSource::Fields,
                });
                self.expr(at, c::Value::present(ty), c::Expression::Record(arguments))
            }
        }
    }

    fn answer_field(&mut self, value: &w::Expr, env: &Env) -> c::Expr {
        match &value.value {
            w::Expression::Call(call) => {
                self.call_expr(call, value.at, env, Context::Read, CallUse::AnswerField)
            }
            w::Expression::Parenthesized(inner) => self.answer_field(inner, env),
            _ => self.expression(value, env, Context::Read),
        }
    }

    pub(super) fn add_answer(&mut self, value: c::Value, at: Position) {
        self.answer = Some(if let Some(previous) = self.answer {
            if self.compatible(value.ty, previous.ty, Match::Same, Kind::AnswerShape, at) {
                self.join_answer(previous, value)
            } else {
                previous
            }
        } else {
            value
        });
    }

    fn join_answer(&mut self, first: c::Value, second: c::Value) -> c::Value {
        let ty = match (
            self.types.get(first.ty).cloned(),
            self.types.get(second.ty).cloned(),
        ) {
            (
                Some(c::Type::Row { mut fields, source }),
                Some(c::Type::Row { fields: others, .. }),
            ) => {
                for field in &mut fields {
                    if let Some(other) = others.iter().find(|other| other.name == field.name) {
                        field.value = self.join_answer(field.value, other.value);
                    }
                }
                self.types.known(c::Type::Row { fields, source })
            }
            (
                Some(c::Type::List { element, order }),
                Some(c::Type::List { element: other, .. }),
            ) => {
                let element = self.join_answer(element, other);
                self.types.known(c::Type::List { element, order })
            }
            _ if self.types.invalid(first.ty) => second.ty,
            _ => first.ty,
        };
        c::Value::present(ty).maybe(first.missing() || second.missing())
    }
}

fn fixed_default(expr: &w::Expr) -> bool {
    match &expr.value {
        w::Expression::Literal(_) | w::Expression::Name(_) => true,
        w::Expression::List(list) => list.iter().all(fixed_default),
        w::Expression::Parenthesized(expr) => fixed_default(expr),
        _ => false,
    }
}
