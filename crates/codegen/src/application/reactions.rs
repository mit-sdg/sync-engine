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
            let name = bare(&self.names[index]);
            let mut body = Body::new(self);
            let params: Vec<_> = reaction
                .locals
                .iter()
                .map(|local| (body.local(local), self.types.value(local.value)))
                .collect();
            let input = super::calls::parameters(&params);
            let mut captured = reaction.locals.clone();
            let mut facts = String::new();
            let mut skip = "break 'case".to_owned();
            let mut levels = 0;
            for fact in &reaction.where_ {
                body.fact(fact, &skip, &mut facts);
                match &fact.form {
                    c::FactForm::Bind(bind) => {
                        captured.extend(bind.pattern.iter().map(|p| p.local.clone()))
                    }
                    c::FactForm::Each(each) => {
                        captured.push(each.local.clone());
                        levels += 1;
                        skip = "continue".into();
                    }
                    c::FactForm::Condition(_) => (),
                }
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
            captured.retain(|local| body.reads.contains(&local.id));
            let case = format!("{}Case", crate::names::identifier(&d.name));
            let shape = if reaction.where_.is_empty() {
                format!("[{case}; 1]")
            } else {
                format!("Vec<{case}>")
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
            let _ = writeln!(
                out,
                "}}\nfn select_{name}(cx: &Cx<'_>, flow: &Flow{input}) -> Result<{shape}, NotFound> {{"
            );
            if reaction.where_.is_empty() {
                let _ = write!(out, "Ok([{case} {{");
                for local in &captured {
                    let _ = write!(out, "{},", body.var(local.id));
                }
                out.push_str("}])\n}\n");
            } else {
                let has_skip = reaction
                    .where_
                    .iter()
                    .take_while(|fact| !matches!(fact.form, c::FactForm::Each(_)))
                    .any(|fact| match &fact.form {
                        c::FactForm::Condition(_) => true,
                        c::FactForm::Bind(bind) => {
                            bind.missing == c::Missing::SkipCase
                                || bind
                                    .pattern
                                    .iter()
                                    .any(|p| p.missing == c::Missing::SkipCase)
                        }
                        _ => false,
                    });
                out.push_str("let mut cases = Vec::new();\n");
                if has_skip {
                    out.push_str("'case: {\n");
                }
                out.push_str(&facts);
                let _ = writeln!(out, "cases.push({case} {{");
                for local in &captured {
                    let name = body.var(local.id);
                    let value = body.use_value(name, local.value, levels == 0);
                    let _ = writeln!(out, "{},", super::types::initialize(name, &value));
                }
                out.push_str("});\n");
                for _ in 0..levels + usize::from(has_skip) {
                    out.push_str("}\n");
                }
                out.push_str("Ok(cases)\n}\n");
            }
            let fields = captured
                .iter()
                .map(|local| body.var(local.id))
                .collect::<Vec<_>>()
                .join(", ");
            let cache_param = if cached.is_empty() {
                String::new()
            } else {
                format!(", computation_cache: &{cache}")
            };
            let _ = writeln!(
                out,
                "fn then_{name}(cx: &Cx<'_>, flow: &mut Flow, {case} {{ {fields} }}: {case}{cache_param}) -> Result<(), Exit> {{"
            );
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
            let cache_args = if let c::Body::Reaction(reaction) = &d.body {
                cache_arguments(reaction)
            } else {
                ("", "")
            };
            let (cache_decl, cache_arg) = cache_args;
            let _ = writeln!(
                out,
                "flow.in_reaction({:?}, |flow| {{
                {cache_decl}
                for case in _reaction_{name}_cases {{
                    let result = then_{name}(cx, flow, case{cache_arg});
                    reaction_end(flow, result)?;
                }}
                Ok::<(), Exit>(())
            }}){};",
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
