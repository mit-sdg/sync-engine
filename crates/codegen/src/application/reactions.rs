use std::fmt::Write;

use composition::checked as c;

use super::{
    App, Instance,
    calls::{Call, map_part},
    expressions::{Body, present},
};
use crate::model::bare;

pub(super) struct TriggerCall<'a> {
    pub instance: &'a Instance<'a>,
    pub call: &'a Call<'a>,
    pub params: &'a [(String, String)],
    pub action: &'a c::ConceptCall,
}

impl App<'_> {
    pub(super) fn render_reactions(&self, out: &mut String) {
        for (index, d) in self.program.declarations.iter().enumerate() {
            let c::Body::Reaction(reaction) = &d.body else {
                continue;
            };
            if let c::Trigger::When(triggers) = &reaction.trigger
                && !triggers
                    .iter()
                    .any(|trigger| self.language_calls(&trigger.action))
            {
                continue;
            }
            let name = bare(&self.names[index]);
            let mut body = Body::new(self);
            let params: Vec<_> = reaction
                .locals
                .iter()
                .map(|local| (body.local(local), self.types.value(local.value)))
                .collect();

            let many = has_each(reaction);
            let mut captured = if many {
                Vec::new()
            } else {
                reaction.locals.clone()
            };
            let mut facts = String::new();
            let mut selection =
                super::selection::Selection::new(body.temp("case"), reaction.where_.iter());
            selection.open(&mut facts);
            for fact in &reaction.where_ {
                selection.emit(&mut body, fact, &mut facts);
                match &fact.form {
                    c::FactForm::Bind(bind) => {
                        captured.extend(bind.pattern.iter().map(|p| p.local.clone()))
                    }
                    c::FactForm::Each(each) => captured.push(each.local.clone()),
                    c::FactForm::Condition(_) => (),
                }
            }
            if many {
                body.borrowed.extend(
                    reaction
                        .locals
                        .iter()
                        .filter(|local| !body.copy(local.value))
                        .map(|local| local.id)
                        .collect::<Vec<_>>(),
                );
            }
            let cached = cached_computations(reaction);
            let cache = format!("{}Computations", crate::names::identifier(&d.name));
            if !cached.is_empty() {
                let _ = writeln!(out, "#[derive(Default)]\nstruct {cache} {{");
                for (i, expr) in cached.iter().enumerate() {
                    body.cached.insert(expr.site, i);
                    let _ = writeln!(
                        out,
                        "result_{i}: ::std::cell::OnceCell<{}>,",
                        self.types.value(expr.value)
                    );
                }
                out.push_str("}\n");
            }
            body.reads.clear();
            let mut then = String::new();
            let exits = always_exits(&reaction.then);
            body.steps(&reaction.then, exits, &mut then);
            body.mark_unused(&mut then);
            captured.retain(|local| body.reads.contains(&local.id));
            let case = format!("{}Case", crate::names::identifier(&d.name));
            let invariants = format!("{}Inputs", crate::names::identifier(&d.name));
            let shared: Vec<_> = reaction
                .locals
                .iter()
                .filter(|local| many && body.reads.contains(&local.id))
                .collect();
            let invariant_fields = shared
                .iter()
                .map(|local| body.var(local.id))
                .collect::<Vec<_>>()
                .join(", ");
            if many {
                let _ = writeln!(out, "struct {invariants} {{");
                for local in &shared {
                    let _ = writeln!(
                        out,
                        "{}: {},",
                        body.var(local.id),
                        self.types.value(local.value)
                    );
                }
                out.push_str("}\n");
            }
            let shape = if many {
                format!("(Vec<{case}>, {invariants})")
            } else {
                format!("Option<{case}>")
            };
            let _ = writeln!(out, "struct {case} {{");
            for local in &captured {
                let _ = writeln!(
                    out,
                    "{}: {},",
                    body.var(local.id),
                    self.types.value(local.value)
                );
            }
            let mut selected = String::new();
            if many {
                selected.push_str("let mut cases = Vec::new();\n");
            } else if selection.can_skip {
                selected.push_str("let mut cases = None;\n");
            }
            selected.push_str(&facts);
            let prefix = if many {
                "cases.push("
            } else if selection.can_skip {
                "cases = Some("
            } else {
                "Ok(Some("
            };
            let suffix = if many || selection.can_skip {
                ");"
            } else {
                "))"
            };
            let _ = writeln!(selected, "{prefix}{case} {{");
            for local in &captured {
                let name = body.var(local.id);
                let value = body.use_value(name, local.value, !many);
                let _ = writeln!(selected, "{},", super::types::initialize(name, &value));
            }
            let _ = writeln!(selected, "}}{suffix}");
            selection.close(&mut selected);
            if many {
                let _ = writeln!(
                    selected,
                    "Ok((cases, {invariants} {{ {invariant_fields} }}))"
                );
            } else if selection.can_skip {
                selected.push_str("Ok(cases)\n");
            }
            body.mark_unused(&mut selected);
            let cx = super::source::parameter("cx", &selected);
            let flow = super::source::parameter("flow", &selected);
            let params: Vec<_> = params
                .iter()
                .map(|(name, ty)| (super::source::parameter(name, &selected), ty.clone()))
                .collect();
            let input = super::calls::parameters(&params);
            let _ = writeln!(
                out,
                "}}\nfn select_{name}({cx}: &Cx<'_>, {flow}: &Flow{input}) -> Result<{shape}, NotFound> {{"
            );
            out.push_str(&selected);
            out.push_str("}\n");
            let fields = captured
                .iter()
                .map(|local| body.var(local.id))
                .collect::<Vec<_>>()
                .join(", ");
            let shared_param = if many {
                format!(", {invariants} {{ {invariant_fields} }}: &{invariants}")
            } else {
                String::new()
            };
            let cache_param = if cached.is_empty() {
                String::new()
            } else {
                format!(", computation_cache: &{cache}")
            };
            let cx = super::source::parameter("cx", &then);
            let flow = super::source::parameter("flow", &then);
            let _ = writeln!(
                out,
                "fn then_{name}({cx}: &Cx<'_>, {flow}: &mut Flow, {case} {{ {fields} }}: {case}{shared_param}{cache_param}) -> Result<(), Exit> {{"
            );
            for local in shared {
                let name = body.var(local.id);
                if body.copy(local.value) {
                    let _ = writeln!(out, "let {name} = *{name};");
                }
            }
            out.push_str(&then);
            if !exits {
                out.push_str("Ok(())\n");
            }
            out.push_str("}\n");
        }
    }

    pub(super) fn dispatch_reactions(
        &self,
        context: &str,
        ids: &[c::DeclarationId],
        trigger: Option<&TriggerCall<'_>>,
        out: &mut String,
    ) {
        for id in ids {
            let name = bare(self.name(*id));
            let d = &self.program.declarations[id.0];
            let arguments = trigger.map_or_else(String::new, |trigger| {
                self.trigger_args(*id, trigger)
                    .into_iter()
                    .map(|arg| format!(", {arg}"))
                    .collect()
            });
            let _ = writeln!(
                out,
                "let _reaction_{name}_cases = flow.in_reaction({:?}, |flow| {{
                let selected = select_{name}(cx, flow{arguments});
                selected.map_err(|error| selection_fault(flow, error))
            }}){};",
                d.name,
                if context == "startup" {
                    ".map_err(|_| \"InternalError\")?"
                } else {
                    "?"
                }
            );
        }
        if ids.len() > 1 {
            out.push_str("#[cfg(debug_assertions)]\nlet mut siblings = ::engine::SiblingWrites::default();\n#[cfg(debug_assertions)]\nflow.watch_siblings();\n");
        }
        for id in ids {
            let name = bare(self.name(*id));
            let d = &self.program.declarations[id.0];
            if ids.len() > 1 {
                out.push_str("#[cfg(debug_assertions)]\nlet before = flow.savepoint();\n");
            }
            let c::Body::Reaction(reaction) = &d.body else {
                continue;
            };
            let selected = format!("_reaction_{name}_cases");
            let run = execute_cases(name, &selected, reaction);
            let _ = writeln!(
                out,
                "flow.in_reaction({:?}, |flow| {{ {run} }}){};",
                d.name,
                if context == "startup" {
                    ".map_err(|exit| match exit { Exit::Aborted(code) => code, _ => \"InternalError\" })?"
                } else {
                    "?"
                }
            );
            if ids.len() > 1 {
                let failure = if context == "startup" {
                    "\"InternalError\""
                } else {
                    "Exit::Faulted"
                };
                let _ = writeln!(
                    out,
                    "#[cfg(debug_assertions)]\nif !flow.check_siblings(&mut siblings, before, {:?}) {{ return Err({failure}); }}",
                    d.name
                );
            }
        }
    }

    pub(super) fn trigger_args(&self, id: c::DeclarationId, call: &TriggerCall<'_>) -> Vec<String> {
        let c::Body::Reaction(reaction) = &self.program.declarations[id.0].body else {
            return Vec::new();
        };
        let (c::Trigger::When(triggers) | c::Trigger::After(triggers)) = &reaction.trigger else {
            return Vec::new();
        };
        let Some(trigger) = triggers.iter().find(|t| t.action == *call.action) else {
            return Vec::new();
        };
        reaction
            .locals
            .iter()
            .filter_map(|local| {
                let (part, value) =
                    if let Some(input) = trigger.inputs.iter().find(|p| p.local == local.id) {
                        let (index, part) = call
                            .call
                            .inputs
                            .iter()
                            .enumerate()
                            .find(|(_, part)| part.name == input.part)?;
                        let name = &call.params[index].0;
                        (
                            part,
                            if super::calls::copy_part(part) {
                                name.clone()
                            } else {
                                format!("owned(&{name})")
                            },
                        )
                    } else {
                        let output = trigger.outputs.iter().find(|p| p.local == local.id)?;
                        let (index, part) = call
                            .call
                            .outputs
                            .iter()
                            .enumerate()
                            .find(|(_, part)| part.name == output.part)?;
                        let access = if call.call.outputs.len() == 1 {
                            "output".into()
                        } else {
                            format!("output.{}", call.call.names.fields[index])
                        };
                        let value = if super::calls::copy_part(part) {
                            access
                        } else {
                            format!("owned(&{access})")
                        };
                        (part, value)
                    };
                if call.instance.identity_part(part).is_some() {
                    let value_type = match &self.program.types[local.value.ty.0] {
                        c::Type::List { element, .. } => *element,
                        _ => local.value,
                    };
                    let ty = self.types.value(present(value_type));
                    Some(map_part(part, &value, |id| format!("{ty}({id}.into())")))
                } else {
                    Some(value)
                }
            })
            .collect()
    }
}

fn has_each(reaction: &c::Reaction) -> bool {
    reaction
        .where_
        .iter()
        .any(|fact| matches!(fact.form, c::FactForm::Each(_)))
}

pub(super) fn execute_cases(method: &str, selected: &str, reaction: &c::Reaction) -> String {
    let (cache_decl, cache_arg) = cache_arguments(reaction);
    let (dispatch, shared) = if has_each(reaction) {
        (
            format!("for case in {selected}.0"),
            format!(", &{selected}.1"),
        )
    } else {
        (format!("if let Some(case) = {selected}"), String::new())
    };
    format!(
        "{cache_decl}
        {dispatch} {{
            let result = then_{method}(cx, flow, case{shared}{cache_arg});
            reaction_end(flow, result)?;
        }}
        Ok::<(), Exit>(())"
    )
}

fn cached_computations(reaction: &c::Reaction) -> Vec<&c::Expr> {
    if !reaction
        .where_
        .iter()
        .any(|fact| matches!(fact.form, c::FactForm::Each(_)))
    {
        return Vec::new();
    }
    reaction
        .then
        .iter()
        .filter_map(|step| {
            let c::StepForm::Bind(bind) = &step.form else {
                return None;
            };
            let c::Expression::Call(call) = &bind.value.form else {
                return None;
            };
            if !matches!(call.target, c::Target::Computation(_)) {
                return None;
            }
            // A trigger binding or the flow's time has the same value for every case.
            call.arguments
                .iter()
                .all(|arg| match arg.value.form {
                    c::Expression::Binding(id) => reaction
                        .locals
                        .iter()
                        .any(|local| local.id == id && local.value == arg.value.value),
                    c::Expression::Now => true,
                    _ => false,
                })
                .then_some(&bind.value)
        })
        .collect()
}

pub(super) fn cache_arguments(reaction: &c::Reaction) -> (&'static str, &'static str) {
    if cached_computations(reaction).is_empty() {
        ("", "")
    } else {
        (
            "let computation_cache = Default::default();",
            ", &computation_cache",
        )
    }
}

pub(super) fn always_exits(steps: &[c::Step]) -> bool {
    steps.iter().any(|step| match &step.form {
        c::StepForm::Fail(_) | c::StepForm::CommitError(_) | c::StepForm::Answer(_) => true,
        c::StepForm::If { branches, else_ } => {
            always_exits(else_) && branches.iter().all(|b| always_exits(&b.body))
        }
        _ => false,
    })
}
