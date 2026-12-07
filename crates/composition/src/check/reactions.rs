use super::{Checker, Env, Match, Types, steps::Flow};
use crate::{Kind, checked as c, written as w};

impl Checker<'_> {
    pub(super) fn reaction(&mut self, reaction: &w::Reaction) -> c::Reaction {
        let mut env = Env::default();
        let trigger = match reaction.trigger.as_ref().map(|trigger| &trigger.value) {
            Some(w::Trigger::When(actions)) => c::Trigger::When(self.triggers(actions, &mut env)),
            Some(w::Trigger::After(actions)) => c::Trigger::After(self.triggers(actions, &mut env)),
            _ => c::Trigger::Started,
        };
        let locals = env.locals.clone();
        let where_ = reaction
            .where_
            .iter()
            .map(|fact| self.fact(&fact.value, fact.at, &mut env, &[], false))
            .collect();
        let (then, _) = self.steps(&reaction.then, &mut env, Flow::Reaction);
        c::Reaction {
            trigger,
            locals,
            where_,
            then,
        }
    }

    fn triggers(&mut self, actions: &[w::ActionTrigger], env: &mut Env) -> Vec<c::ActionTrigger> {
        let mut triggers = Vec::new();
        let mut unresolved = Vec::new();
        for trigger in actions {
            let Some(callable) = self.concept_call(&trigger.action) else {
                unresolved.push(trigger);
                continue;
            };
            let c::Target::Action(action) = callable.target else {
                self.error(Kind::TriggerAction, trigger.action.item.at);
                unresolved.push(trigger);
                continue;
            };
            let c::ResultShape::Row {
                fields: outputs, ..
            } = &callable.signature.result
            else {
                continue;
            };
            let mut scope = Env::default();
            let mut inputs =
                self.trigger_parts(&trigger.inputs, &callable.signature.inputs, &mut scope);
            let mut outputs = self.trigger_parts(
                trigger.outputs.as_ref().map_or(&[], |output| &output.value),
                outputs,
                &mut scope,
            );
            if triggers.is_empty() {
                env.locals = scope.locals;
            } else {
                let mut matched = scope.locals.len() == env.locals.len();
                for local in &scope.locals {
                    if let Some(canonical) = env.find(&local.name) {
                        matched &= local.value.presence == canonical.value.presence
                            && self.types.match_types(
                                local.value.ty,
                                canonical.value.ty,
                                Match::Same,
                            );
                        for part in inputs.iter_mut().chain(&mut outputs) {
                            if part.local == local.id {
                                part.local = canonical.id;
                            }
                        }
                    } else {
                        matched = false;
                    }
                }
                if !matched {
                    self.error(Kind::TriggerBindings, trigger.action.item.at);
                }
            }
            triggers.push(c::ActionTrigger {
                action,
                inputs,
                outputs,
            });
        }
        for trigger in unresolved {
            let outputs = trigger
                .outputs
                .as_ref()
                .map_or(&[][..], |output| &output.value);
            for part in trigger.inputs.iter().chain(outputs) {
                let name = part.local.as_ref().unwrap_or(&part.part);
                if env.find(&name.value).is_none() {
                    self.local(env, name, c::Value::present(Types::INVALID));
                }
            }
        }
        triggers
    }

    fn trigger_parts(
        &mut self,
        bindings: &[w::PartBinding],
        fields: &[c::Field],
        env: &mut Env,
    ) -> Vec<c::TriggerPart> {
        let mut result: Vec<c::TriggerPart> = Vec::new();
        for binding in bindings {
            let name = &binding.part;
            if result.iter().any(|part| part.part == name.value) {
                self.error(Kind::DuplicatePart, name.at);
            } else if let Some(part) = fields.iter().find(|part| part.name == name.value) {
                let local = self.local(env, binding.local.as_ref().unwrap_or(name), part.value);
                result.push(c::TriggerPart {
                    part: part.name.clone(),
                    local: local.id,
                });
            } else {
                self.error(Kind::UnknownPart, name.at);
                self.local(
                    env,
                    binding.local.as_ref().unwrap_or(name),
                    c::Value::present(Types::INVALID),
                );
            }
        }
        result
    }
}
