use std::collections::HashSet;

use super::{Checker, Context, Env, Event, Flow};
use crate::{Kind, checked as c, written as w};

impl Checker<'_> {
    pub(in crate::check::steps) fn handlers(
        &mut self,
        handlers: &[w::Handler],
        form: &c::StepForm,
        start: usize,
        before: &Env,
        env: &mut Env,
        flow: Flow,
    ) -> Vec<c::Handler> {
        let mut actions = self.events[start..]
            .iter()
            .enumerate()
            .filter(|(_, event)| event.action());
        let Some((index, Event::Call(call))) = actions.next() else {
            for handler in handlers {
                self.error(Kind::HandlerCall, handler.at);
            }
            return Vec::new();
        };
        if actions.next().is_some() || !matches!(form, c::StepForm::Call(_) | c::StepForm::Bind(_))
        {
            for handler in handlers {
                self.error(Kind::HandlerCall, handler.at);
            }
            return Vec::new();
        }
        let call_site = call.site;
        let catches = call.catches.clone();
        let mut handled = HashSet::new();
        let outputs = if let c::StepForm::Bind(binding) = form {
            binding.pattern.as_slice()
        } else {
            &[]
        };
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
                        c::HandlerAction::CommitError(self.written_error(code))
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
        if let Event::Call(call) = &mut self.events[start + index] {
            call.errors.retain(|error| !handled.contains(&error.code));
        }
        checked
    }
}
