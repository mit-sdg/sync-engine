mod handlers;
mod requests;

use super::{Checker, Context, Env, Types, calls::CallUse, effects::Event};
use crate::{Kind, Position, checked as c, written as w};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Flow {
    Request,
    Reaction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Exit {
    FallsThrough,
    Ends,
}

impl Checker<'_> {
    pub(super) fn steps(
        &mut self,
        steps: &[w::Step],
        env: &mut Env,
        flow: Flow,
    ) -> (Vec<c::Step>, Exit) {
        let mut checked = Vec::new();
        let mut exit = Exit::FallsThrough;
        for step in steps {
            if exit == Exit::Ends {
                self.error(Kind::AfterExit, step.at);
                break;
            }
            let before = env.clone();
            let start = self.events.len();
            let (form, outcome) = self.step_form(&step.value.action, step.at, env, flow);
            let handlers = if step.value.handlers.is_empty() {
                Vec::new()
            } else {
                self.handlers(&step.value.handlers, &form, start, &before, env, flow)
            };
            if matches!(form, c::StepForm::Call(_) | c::StepForm::Bind(_))
                && self.events[start..].iter().any(Event::action)
            {
                env.action();
            }
            checked.push(c::Step {
                site: self.site(step.at),
                form,
                handlers,
            });
            exit = outcome;
        }
        (checked, exit)
    }

    fn step_form(
        &mut self,
        form: &w::StepAction,
        at: Position,
        env: &mut Env,
        flow: Flow,
    ) -> (c::StepForm, Exit) {
        use w::StepAction::*;
        let form = match form {
            Call(call) => {
                c::StepForm::Call(self.call_expr(call, at, env, Context::Step, CallUse::Action))
            }
            Name(binding) => c::StepForm::Bind(self.step_bind(binding, env, flow, Context::Step)),
            Check {
                condition,
                otherwise,
            } => {
                self.request_only(flow, at);
                let condition = self.condition(condition, env, Context::Read);
                env.branch(&condition, true);
                c::StepForm::Check {
                    condition,
                    error: self.written_error(otherwise),
                }
            }
            If { branches, else_ } => return self.branches(branches, else_.as_ref(), env, flow),
            ForEach { each, body } => {
                let mut loop_env = env.clone();
                let each = self.each(each, &mut loop_env, Context::Read);
                // A later iteration runs after the writes of earlier iterations.
                loop_env.action();
                let start = self.events.len();
                let (body, _) = self.steps(body, &mut loop_env, flow);
                if self.events[start..].iter().any(Event::action) {
                    env.action();
                }
                c::StepForm::ForEach {
                    each: Box::new(each),
                    body,
                }
            }
            Answer(answer) => {
                self.request_only(flow, at);
                let answer = self.answer(answer, env, at);
                if flow == Flow::Request {
                    self.add_answer(answer.value, at);
                }
                return (c::StepForm::Answer(answer), Exit::Ends);
            }
            Fail(code) => return (c::StepForm::Fail(self.written_error(code)), Exit::Ends),
            CommitError(code) => {
                self.request_only(flow, at);
                return (
                    c::StepForm::CommitError(self.written_error(code)),
                    Exit::Ends,
                );
            }
        };
        (form, Exit::FallsThrough)
    }

    fn branches(
        &mut self,
        branches: &[w::Branch],
        else_: Option<&w::Located<Vec<w::Step>>>,
        env: &mut Env,
        flow: Flow,
    ) -> (c::StepForm, Exit) {
        let mut remaining = env.clone();
        let mut joined = None;
        let branches = branches
            .iter()
            .map(|branch| {
                let mut scope = remaining.clone();
                let test = match &branch.test {
                    w::Test::Condition(test) => {
                        let expr = self.condition(test, &scope, Context::Read);
                        scope.branch(&expr, true);
                        remaining.branch(&expr, false);
                        c::Test::Condition(expr)
                    }
                    w::Test::Lookup {
                        name,
                        value,
                        filter,
                    } => {
                        let value = self.expression(value, &scope, Context::Read);
                        if !value.value.missing() && !self.types.invalid(value.value.ty) {
                            self.error(Kind::ExpectedLookup, value.site.at);
                        }
                        let local = self.local(&mut scope, name, value.value.maybe(false));
                        let filter = filter.as_ref().map(|filter| {
                            let condition = self.condition(filter, &scope, Context::Filter);
                            scope.branch(&condition, true);
                            condition
                        });
                        c::Test::Lookup {
                            local,
                            value,
                            filter,
                        }
                    }
                };
                let (body, exit) = self.steps(&branch.body, &mut scope, flow);
                join(&mut joined, scope, exit);
                c::Branch { test, body }
            })
            .collect();
        let (else_, exit) = if let Some(else_) = else_ {
            self.steps(&else_.value, &mut remaining, flow)
        } else {
            (Vec::new(), Exit::FallsThrough)
        };
        join(&mut joined, remaining, exit);
        let exit = if let Some(joined) = joined {
            env.retain_proofs_from(&joined);
            Exit::FallsThrough
        } else {
            Exit::Ends
        };
        (c::StepForm::If { branches, else_ }, exit)
    }

    fn step_bind(
        &mut self,
        binding: &w::Binding,
        env: &mut Env,
        flow: Flow,
        context: Context,
    ) -> c::Bind {
        let value = self.expression(&binding.value, env, context);
        let missing = match binding.otherwise.as_ref() {
            Some(otherwise) => {
                if !value.value.missing() && !self.types.invalid(value.value.ty) {
                    self.error(Kind::UnexpectedOtherwise, otherwise.at);
                }
                match &otherwise.value {
                    w::Otherwise::Error(code) => {
                        self.request_only(flow, otherwise.at);
                        c::Missing::Fail(self.written_error(code))
                    }
                    w::Otherwise::None => c::Missing::Keep,
                }
            }
            None => {
                if value.value.missing()
                    && matches!(
                        value.form,
                        c::Expression::Call(_) | c::Expression::Fields { .. }
                    )
                {
                    self.error(Kind::MissingOtherwise, value.site.at);
                }
                c::Missing::Keep
            }
        };
        let bound = value
            .value
            .maybe(value.value.missing() && missing == c::Missing::Keep);
        let pattern = self
            .pattern(&binding.pattern, bound)
            .into_iter()
            .map(|(name, field, value)| {
                let local = self.local(env, name, value);
                c::Projection {
                    local,
                    field,
                    missing: c::Missing::Keep,
                }
            })
            .collect();
        c::Bind {
            value,
            pattern,
            missing,
        }
    }

    fn request_only(&mut self, flow: Flow, at: Position) {
        if flow != Flow::Request {
            self.error(Kind::RequestOnly, at);
        }
    }

    fn written_error(&mut self, code: &w::Name) -> String {
        self.events.push(Event::Error(c::ErrorSource {
            code: code.value.clone(),
            site: self.site(code.at),
            origin: c::ErrorOrigin::Written,
        }));
        code.value.clone()
    }
}

fn join(joined: &mut Option<Env>, env: Env, exit: Exit) {
    if exit == Exit::FallsThrough {
        if let Some(joined) = joined {
            joined.intersect(&env);
        } else {
            *joined = Some(env);
        }
    }
}
