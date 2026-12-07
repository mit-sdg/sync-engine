use std::fmt::Write;

use composition::checked as c;

use super::{
    expressions::{Body, missing, present},
    types::field,
};

impl<'a> Body<'a, '_> {
    pub(super) fn steps(&mut self, steps: &'a [c::Step], tail: bool, out: &mut String) {
        for (index, step) in steps.iter().enumerate() {
            let previous = self.handlers;
            self.handlers = &step.handlers;
            self.step(step, tail && index + 1 == steps.len(), out);
            self.handlers = previous;
        }
    }

    fn step(&mut self, step: &'a c::Step, tail: bool, out: &mut String) {
        use c::StepForm::*;
        let ignoring = step
            .handlers
            .iter()
            .any(|handler| matches!(handler.action, c::HandlerAction::Ignore));
        let (prefix, suffix) = if tail { ("", "") } else { ("return ", ";") };
        match &step.form {
            Call(expr) => {
                self.discard_call = Some(expr.site);
                let value = self.expr(expr);
                self.discard_call = None;
                if ignoring {
                    let _ = writeln!(out, "'step: {{ {value}; }}");
                } else {
                    let suffix = if value.starts_with('{') || value.starts_with("match ") {
                        ""
                    } else {
                        ";"
                    };
                    let _ = writeln!(out, "{value}{suffix}");
                }
            }
            Bind(bind) => {
                let replacing = step
                    .handlers
                    .iter()
                    .any(|handler| matches!(handler.action, c::HandlerAction::Bind(_)));
                if replacing || ignoring {
                    self.step_outputs =
                        bind.pattern
                            .iter()
                            .map(|p| {
                                let mut local = p.local.clone();
                                let replacement_missing = step.handlers.iter().any(|handler| {
                                    if let c::HandlerAction::Bind(other) = &handler.action {
                                        other.pattern.iter().any(|p| {
                                            p.local.id == local.id && missing(p.local.value)
                                        })
                                    } else {
                                        false
                                    }
                                });
                                if ignoring || replacement_missing {
                                    local.value.presence = c::Presence::MaybeMissing;
                                }
                                local
                            })
                            .collect();
                    let names = bind
                        .pattern
                        .iter()
                        .map(|p| {
                            let name = self.local(&p.local);
                            if self.used.contains(&p.local.id) {
                                name
                            } else {
                                "_".into()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    let _ = writeln!(out, "let ({names},) = 'step: {{");
                    let value = self.expr(&bind.value);
                    self.bind(bind, &value, None, out);
                    let values = self.step_tuple(bind);
                    let _ = writeln!(out, "{values}\n}};");
                    for local in std::mem::take(&mut self.step_outputs) {
                        self.set_local_value(&local);
                    }
                } else {
                    let mut value = self.expr(&bind.value);
                    if let Some(index) = self.cached.get(&bind.value.site) {
                        let cache =
                            format!("computation_cache.result_{index}.get_or_init(|| {value})");
                        value = if self.copy(bind.value.value) {
                            format!("*{cache}")
                        } else {
                            format!("runtime::owned({cache})")
                        };
                    }
                    self.bind(bind, &value, None, out);
                }
            }
            Check { condition, error } => {
                let _ = writeln!(
                    out,
                    "if !({}) {{ return Err(Exit::Aborted({error:?})); }}",
                    self.condition(condition)
                );
            }
            If { branches, else_ } => {
                for (i, branch) in branches.iter().enumerate() {
                    if i > 0 {
                        out.push_str("else ");
                    }
                    let test = match &branch.test {
                        c::Test::Condition(condition) => self.condition(condition),
                        c::Test::Lookup {
                            local,
                            value,
                            filter,
                        } => {
                            let expr = self.expr(value);
                            let name = self.local(local);
                            let mut test = format!("let Some({name}) = {expr}");
                            if let Some(filter) = filter {
                                let _ = write!(test, " && ({})", self.condition(filter));
                            }
                            test
                        }
                    };
                    let _ = writeln!(out, "if {test} {{");
                    self.steps(&branch.body, tail && !else_.is_empty(), out);
                    out.push_str("}\n");
                }
                if !else_.is_empty() {
                    out.push_str("else {\n");
                    self.steps(else_, tail, out);
                    out.push_str("}\n");
                }
            }
            ForEach { each, body } => {
                let items = self.temp("items");
                let name = self.local(&each.local);
                if each.filter.is_some() {
                    let _ = writeln!(out, "let mut {items} = Vec::new();");
                    self.each(each, out);
                    let _ = writeln!(out, "{items}.push({name});\n}}\nfor {name} in {items} {{");
                } else {
                    self.each(each, out);
                }
                self.steps(body, false, out);
                out.push_str("}\n");
            }
            Answer(expr) => {
                let value = self.answer_value(expr, self.answer.unwrap_or(expr.value));
                let _ = writeln!(out, "{prefix}Ok(RequestEnd::Answer({value})){suffix}");
            }
            Fail(code) => {
                let _ = writeln!(out, "{prefix}Err(Exit::Aborted({code:?})){suffix}");
            }
            CommitError(code) => {
                let _ = writeln!(out, "{prefix}Ok(RequestEnd::CommitError({code:?})){suffix}");
            }
        }
    }

    pub(super) fn step_tuple(&self, bind: &c::Bind) -> String {
        let values = self
            .step_outputs
            .iter()
            .filter_map(|local| {
                let part = bind.pattern.iter().find(|part| part.local.id == local.id)?;
                Some(self.adapt(self.var(local.id).into(), part.local.value, local.value))
            })
            .collect::<Vec<_>>();
        format!("({},)", values.join(", "))
    }

    pub(super) fn bind(
        &mut self,
        bind: &c::Bind,
        value: &str,
        skip: Option<&str>,
        out: &mut String,
    ) {
        if let [projection] = &bind.pattern[..]
            && projection.field.is_none()
        {
            let local = self.local(&projection.local);
            self.bind_local(
                &local,
                value,
                bind.value.value,
                projection.local.value,
                if bind.missing == c::Missing::Keep {
                    &projection.missing
                } else {
                    &bind.missing
                },
                skip,
                out,
            );
            return;
        }
        let row = self.temp("row");
        let original = bind.value.value;
        let row_value = if missing(original) && bind.missing != c::Missing::Keep {
            self.bind_local(
                &row,
                value,
                original,
                present(original),
                &bind.missing,
                skip,
                out,
            );
            present(original)
        } else {
            let _ = writeln!(out, "let {row} = {value};");
            original
        };
        for projection in &bind.pattern {
            let Some(part) = &projection.field else {
                continue;
            };
            let c::Type::Row { fields, .. } = self.ty(row_value) else {
                continue;
            };
            let Some(input) = fields.iter().find(|f| &f.name == part) else {
                continue;
            };
            let accessor = field(fields, part);
            let input = input.value;
            let (expr, value) = if missing(row_value) {
                let map = if missing(input) { "and_then" } else { "map" };
                (
                    format!(
                        "{row}.as_ref().{map}(|row| {})",
                        self.use_value(&format!("row.{accessor}"), input, false)
                    ),
                    c::Value {
                        presence: c::Presence::MaybeMissing,
                        ..input
                    },
                )
            } else {
                (format!("{row}.{accessor}"), input)
            };
            let local = self.local(&projection.local);
            self.bind_local(
                &local,
                &expr,
                value,
                projection.local.value,
                &projection.missing,
                skip,
                out,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bind_local(
        &self,
        local: &str,
        value: &str,
        actual: c::Value,
        expected: c::Value,
        on_missing: &c::Missing,
        skip: Option<&str>,
        out: &mut String,
    ) {
        if missing(actual) && *on_missing != c::Missing::Keep {
            let exit = match on_missing {
                c::Missing::SkipCase => skip
                    .unwrap_or("return Err(NotFound::Fault(Fault::execution(\"missing case\")))")
                    .into(),
                c::Missing::Fail(code) => format!("return Err(Exit::Aborted({code:?}))"),
                c::Missing::Keep => String::new(),
            };
            let value = if value.ends_with('}') {
                format!("({value})")
            } else {
                value.into()
            };
            let _ = writeln!(out, "let Some({local}) = {value} else {{ {exit}; }};");
            let adapted = self.adapt(local.into(), present(actual), expected);
            if adapted != local {
                let _ = writeln!(out, "let {local} = {adapted};");
            }
        } else {
            let adapted = self.adapt(value.into(), actual, expected);
            let _ = writeln!(out, "let {local} = {adapted};");
        }
    }

    pub(super) fn fact(&mut self, fact: &c::Fact, skip: &str, out: &mut String) {
        match &fact.form {
            c::FactForm::Bind(bind) => {
                let value = self.expr(&bind.value);
                self.bind(bind, &value, Some(skip), out);
            }
            c::FactForm::Each(each) => self.each(each, out),
            c::FactForm::Condition(condition) => {
                let _ = writeln!(out, "if !({}) {{ {skip}; }}", self.condition(condition));
            }
        }
    }
}
