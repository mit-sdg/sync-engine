use std::collections::HashSet;

use super::{Checker, Context, Env, Flow};
use crate::{Kind, checked as c, written as w};

impl Checker<'_> {
    pub(super) fn handlers(
        &mut self,
        handlers: &[w::Handler],
        form: &mut c::StepForm,
        unresolved: bool,
        before: &Env,
        env: &mut Env,
        flow: Flow,
    ) -> Vec<c::Handler> {
        let (expr, outputs) = match form {
            c::StepForm::Call(expr) => (Some(expr), &[][..]),
            c::StepForm::Bind(binding) => (Some(&mut binding.value), binding.pattern.as_slice()),
            _ => (None, &[][..]),
        };
        let mut sites = Vec::new();
        if let Some(expr) = &expr {
            crate::flow::walk::expr(expr, &mut |expr| {
                if let c::Expression::Call(call) = &expr.form
                    && call.action().is_some()
                {
                    sites.push((expr.site, call));
                }
            });
        }
        if unresolved && expr.is_some() && sites.len() < 2 {
            for handler in handlers {
                match &handler.value.action.value {
                    w::HandlerAction::Name(binding) => {
                        self.step_bind(binding, &mut before.clone(), flow, Context::Step);
                    }
                    w::HandlerAction::CommitError(_) => self.request_only(flow, handler.at),
                    _ => {}
                }
            }
            return Vec::new();
        }
        let [(call_site, call)] = sites.as_slice() else {
            for handler in handlers {
                self.error(Kind::HandlerCall, handler.at);
            }
            return Vec::new();
        };
        let call_site = *call_site;
        let catches: HashSet<_> = call
            .errors
            .iter()
            .map(|error| error.code.clone())
            .chain(
                call.membership_checks
                    .iter()
                    .map(|check| check.code.clone()),
            )
            .collect();
        let mut handled = HashSet::new();
        let checked = handlers
            .iter()
            .map(|handler| {
                let code = &handler.value.code;
                if !handled.insert(&code.value) {
                    self.error(Kind::RepeatedHandler, code.at);
                } else if !catches.contains(&code.value) {
                    self.error(Kind::UnknownRefusal, code.at);
                }
                let site = self.site(handler.at);
                let action = match &handler.value.action.value {
                    w::HandlerAction::Ignore => {
                        for output in outputs {
                            env.unbound.push((output.local.id, site));
                        }
                        c::HandlerAction::Ignore
                    }
                    w::HandlerAction::Fail(code) => {
                        c::HandlerAction::Fail(self.written_error(code))
                    }
                    w::HandlerAction::CommitError(code) => {
                        self.request_only(flow, handler.at);
                        c::HandlerAction::CommitError(
                            self.error_source(code, c::ErrorOrigin::CommitError),
                        )
                    }
                    w::HandlerAction::Name(binding) => {
                        let mut alternative = before.clone();
                        let mut binding =
                            self.step_bind(binding, &mut alternative, flow, Context::Step);
                        let mut matches = binding.pattern.len() == outputs.len();
                        for projection in &mut binding.pattern {
                            if let Some(output) = outputs
                                .iter()
                                .find(|output| output.local.name == projection.local.name)
                            {
                                matches &= self.types.match_types(
                                    projection.local.value.ty,
                                    output.local.value.ty,
                                    super::super::Match::Same,
                                );
                                projection.local.id = output.local.id;
                                if projection.local.value.missing()
                                    && let Some(local) = env
                                        .locals
                                        .iter_mut()
                                        .find(|local| local.id == output.local.id)
                                {
                                    local.value = local.value.maybe(true);
                                }
                            } else {
                                matches = false;
                            }
                        }
                        if !matches {
                            self.error(Kind::HandlerBinding, handler.at);
                        }
                        c::HandlerAction::Bind(binding)
                    }
                };
                c::Handler {
                    site,
                    call: call_site,
                    code: code.value.clone(),
                    action,
                }
            })
            .collect();
        if let Some(expr) = expr {
            crate::flow::walk::expr_mut(expr, &mut |expr| {
                if expr.site == call_site
                    && let c::Expression::Call(call) = &mut expr.form
                {
                    call.errors.retain(|error| !handled.contains(&error.code));
                }
            });
        }
        checked
    }
}
