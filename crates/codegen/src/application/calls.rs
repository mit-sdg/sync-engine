use std::fmt::Write;

use composition::checked as c;
use concept::{
    schema::{self, Owner},
    written::{Count, QueryShape},
};

use super::{App, Instance, types};
use crate::{
    model::bare,
    names::{Names, title},
    signatures::CallNames,
};

pub(super) struct Call<'a> {
    pub index: usize,
    pub inputs: &'a [schema::Part],
    pub outputs: &'a [schema::Part],
    pub names: &'a CallNames,
    pub shape: c::RowCount,
}

impl Instance<'_> {
    pub(super) fn call(&self, name: &str, action: bool) -> Option<Call<'_>> {
        if action {
            let (index, action) = self
                .schema
                .actions
                .iter()
                .enumerate()
                .find(|(_, a)| a.name == name)?;
            Some(Call {
                index,
                inputs: &action.inputs,
                outputs: &action.outputs,
                names: &self.interface.actions[index],
                shape: c::RowCount::One,
            })
        } else {
            let (index, query) = self
                .schema
                .queries
                .iter()
                .enumerate()
                .find(|(_, q)| q.name == name)?;
            Some(Call {
                index,
                inputs: &query.inputs,
                outputs: &query.outputs,
                names: &self.interface.queries[index],
                shape: match query.shape {
                    QueryShape::One => c::RowCount::One,
                    QueryShape::Optional => c::RowCount::Optional,
                    QueryShape::Many => c::RowCount::Many,
                },
            })
        }
    }

    pub(super) fn function(&self, call: &Call<'_>, action: bool) -> String {
        if action {
            self.action_calls[call.index].0.clone()
        } else {
            self.query_calls[call.index].clone()
        }
    }

    pub(super) fn to_concept(&self, part: &schema::Part, value: &str) -> String {
        let Some((index, set, _)) = self.identity_part(part) else {
            return value.into();
        };
        let ty = &self.interface.identities[index];
        let constructor = if set.owner == Owner::Concept {
            "from_ref"
        } else {
            "bind"
        };
        let convert = |value: &str| format!("{}::{ty}::{constructor}({value}.into())", self.module);
        map_part(part, value, convert)
    }

    pub(super) fn identity_part(&self, part: &schema::Part) -> Option<(usize, &schema::Set, &str)> {
        match &part.ty {
            schema::Type::Member { set } | schema::Type::SubsetMember { set, .. } => self.set(set),
            _ => None,
        }
    }
}

pub(super) fn copy_part(part: &schema::Part) -> bool {
    !matches!(
        &part.ty,
        schema::Type::Value(_) | schema::Type::Collection { .. }
    ) && matches!(part.count, Count::One | Count::Optional)
}

pub(super) fn map_part(
    part: &schema::Part,
    value: &str,
    transform: impl Fn(&str) -> String,
) -> String {
    match part.count {
        Count::One => transform(value),
        Count::Optional => format!("({value}).map(|id| {})", transform("id")),
        Count::Set | Count::Seq => format!(
            "({value}).into_iter().map(|id| {}).collect::<Vec<_>>()",
            transform("id")
        ),
    }
}

impl App<'_> {
    pub(super) fn render_calls(&self, out: &mut String) {
        self.render_direct(out);
        for instance in &self.instances {
            for action in &instance.schema.actions {
                if let Some(call) = instance.call(&action.name, true) {
                    self.action(instance, &call, action, out);
                }
            }
            for query in &instance.schema.queries {
                if let Some(call) = instance.call(&query.name, false) {
                    self.query(instance, &call, &query.name, out);
                }
            }
        }
    }

    pub(super) fn checked_action(&self, i: &Instance<'_>, call: &Call<'_>, name: &str) -> String {
        let function = i.function(call, true);
        if self.triggers(i, name).is_some() {
            i.action_calls[call.index].1.clone()
        } else {
            function
        }
    }

    pub(super) fn language_calls(&self, action: &c::ConceptCall) -> bool {
        self.program
            .graph
            .bodies
            .iter()
            .any(|body| body.calls.iter().any(|site| &site.action == action))
    }

    fn triggers(&self, i: &Instance<'_>, name: &str) -> Option<&c::ActionTriggers> {
        self.program.graph.actions.iter().find(|t| {
            t.action.instance == i.ssf.name.text
                && t.action.name == name
                && (!t.when.is_empty() || !t.after.is_empty())
                && self.language_calls(&t.action)
        })
    }

    fn action(&self, i: &Instance<'_>, call: &Call<'_>, schema: &schema::Action, out: &mut String) {
        let params = call_parameters(i, call);
        let returns = i.raw_result(call.names, call.outputs);
        let name = i.function(call, true);
        let checked = self.checked_action(i, call, &schema.name);
        let state = &i.name;
        let module = &i.module;
        let method = &call.names.method;
        let args = args(&params);
        let parts = parameters(&params);
        let label = format!("{}.{}", i.ssf.name.text, schema.name);
        allow_arity(out, call.inputs.len() + 2);
        let _ = writeln!(
            out,
            "fn {checked}(cx: &Cx<'_>, flow: &mut Flow<'static>{parts}) -> Call<{returns}, Code> {{"
        );
        out.push_str("if flow.faulted() { return Call::Faulted; }\n");
        if checked == name {
            normalize_sets(call, &params, out);
        }
        member_checks(i, call, &params, true, &label, out);
        let output = if call.outputs.is_empty() {
            "()"
        } else {
            "output"
        };
        let result = match (&call.names.refusal, call.outputs.is_empty()) {
            (Some(_), _) => "let result = ",
            (None, false) => "let output = ",
            (None, true) => "",
        };
        if call.names.refusal.is_some() {
            out.push_str("let mark = flow.savepoint();\n");
        }
        let _ = writeln!(
            out,
            "let Ok(mut tx) = cx.states.{state}.tx(flow) else {{ return Call::Faulted; }};
            {result}{module}::Actions::{method}(&cx.concepts.{state}, &mut tx{args});"
        );
        let checks_output = has_owned_output(i, call);
        let (finish, end) = if checks_output {
            ("let finished = ", ";")
        } else {
            ("", "")
        };
        if let Some(refusal) = &call.names.refusal {
            let _ = writeln!(
                out,
                "{finish}runtime::finish_action(flow, mark, result, {module}::{refusal}::code){end}"
            );
        } else {
            let _ = writeln!(
                out,
                "{finish}runtime::finish_infallible(flow, {output}){end}"
            );
        }
        if checks_output {
            out.push_str("let Call::Done(output) = finished else { return finished; };\n");
            let _ = writeln!(
                out,
                "let Ok(read) = runtime::checked_read(flow, || cx.states.{state}.read_tx(flow)) else {{ return Call::Faulted; }};"
            );
            output_checks(i, call, "output", "return Call::Faulted", &label, out);
            out.push_str("Call::Done(output)\n}\n");
        } else {
            out.push_str("}\n");
        }
        let Some(triggers) = self.triggers(i, &schema.name) else {
            return;
        };
        allow_arity(out, call.inputs.len() + 2);
        let _ = writeln!(
            out,
            "fn {name}(cx: &Cx<'_>, flow: &mut Flow<'static>{parts}) -> Call<{returns}, Code> {{"
        );
        normalize_sets(call, &params, out);
        let kept = params
            .iter()
            .zip(call.inputs)
            .map(|((name, _), part)| {
                let used = self.program.declarations.iter().any(|d| {
                    let c::Body::Reaction(r) = &d.body else {
                        return false;
                    };
                    let (c::Trigger::When(ts) | c::Trigger::After(ts)) = &r.trigger else {
                        return false;
                    };
                    ts.iter().any(|t| {
                        t.action.instance == i.ssf.name.text
                            && t.action.name == schema.name
                            && t.inputs.iter().any(|input| input.part == part.name)
                    })
                });
                if used && !copy_part(part) {
                    format!(", runtime::owned(&{name})")
                } else {
                    format!(", {name}")
                }
            })
            .collect::<String>();
        let _ = writeln!(
            out,
            "let {output} = match {checked}(cx, flow{kept}) {{ Call::Done(output) => output, other => return other }};"
        );
        let invocation = super::reactions::TriggerCall {
            instance: i,
            call,
            params: &params,
            action: &triggers.action,
        };
        self.enqueue_after(&triggers.after, &invocation, &triggers.when, out);
        if !triggers.when.is_empty() {
            out.push_str("let reactions = (|| {\n");
            self.dispatch_reactions("action", &triggers.when, Some(&invocation), out);
            let _ = writeln!(
                out,
                "Ok(())\n}})();\nruntime::call_end(reactions, {output})\n}}"
            );
            return;
        }
        let _ = writeln!(out, "Call::Done({output})\n}}");
    }

    fn query(&self, i: &Instance<'_>, call: &Call<'_>, ssf: &str, out: &mut String) {
        let params = call_parameters(i, call);
        let parts = parameters(&params);
        let args = args(&params);
        let name = i.function(call, false);
        let row = i.raw_result(call.names, call.outputs);
        let result = format!("Result<{}, NotFound>", types::counted(call.shape, &row));
        let state = &i.name;
        let module = &i.module;
        let method = &call.names.method;
        let label = format!("{}.{}", i.ssf.name.text, ssf);
        allow_arity(out, call.inputs.len() + 2);
        let _ = writeln!(
            out,
            "fn {name}(cx: &Cx<'_>, flow: &Flow{parts}) -> {result} {{"
        );
        let _ = writeln!(
            out,
            "let read = runtime::checked_read(flow, || cx.states.{state}.read_tx(flow))?;"
        );
        member_checks(i, call, &params, false, &label, out);
        normalize_sets(call, &params, out);
        let invoke = format!("{module}::Queries::{method}(&cx.concepts.{state}, &read{args})");
        if has_owned_output(i, call) {
            let _ = writeln!(out, "let output = runtime::read_result(flow, {invoke})?;");
            match call.shape {
                c::RowCount::One => output_checks(i, call, "output", "?", &label, out),
                count => {
                    let rows = if count == c::RowCount::Optional {
                        "output.as_slice()"
                    } else {
                        "&output"
                    };
                    let _ = writeln!(out, "for row in {rows} {{");
                    output_checks(i, call, "(*row)", "?", &label, out);
                    out.push_str("}\n");
                }
            }
            out.push_str("Ok(output)\n}\n");
        } else {
            let _ = writeln!(out, "runtime::read_result(flow, {invoke})\n}}");
        }
    }
}

fn normalize_sets(call: &Call<'_>, params: &[(String, String)], out: &mut String) {
    for (part, (name, _)) in call.inputs.iter().zip(params) {
        if part.count == Count::Set {
            let _ = writeln!(out, "let {name} = runtime::normalize_set({name});");
        }
    }
}

fn has_owned_output(i: &Instance<'_>, call: &Call<'_>) -> bool {
    call.outputs.iter().any(|part| {
        i.identity_part(part)
            .is_some_and(|(_, set, _)| set.owner == Owner::Concept)
    })
}

fn output_checks(
    i: &Instance<'_>,
    call: &Call<'_>,
    row: &str,
    failure: &str,
    label: &str,
    out: &mut String,
) {
    for (index, part) in call.outputs.iter().enumerate() {
        let Some((_, set, method)) = i.identity_part(part) else {
            continue;
        };
        if set.owner != Owner::Concept {
            continue;
        }
        let value = if call.outputs.len() == 1 {
            row.into()
        } else {
            format!(
                "{}.{}",
                if row == "(*row)" { "row" } else { row },
                call.names.fields[index]
            )
        };
        let contains = contains(part, &value, method);
        let declaration = format!("{label}.{}", part.name);
        let check = format!("runtime::check_output(flow, {declaration:?}, {contains})");
        if failure == "?" {
            let _ = writeln!(out, "{check}?;");
        } else {
            let _ = writeln!(out, "if {check}.is_err() {{ {failure}; }}");
        }
    }
}

fn contains(part: &schema::Part, name: &str, method: &str) -> String {
    match part.count {
        Count::One => format!(
            "read.{method}().contains({})",
            if name == "(*row)" { "*row" } else { name }
        ),
        Count::Optional => format!("{name}.is_none_or(|id| read.{method}().contains(id))"),
        Count::Set | Count::Seq => format!("{name}.iter().all(|id| read.{method}().contains(*id))"),
    }
}

pub(super) fn allow_arity(out: &mut String, count: usize) {
    if count > 7 {
        out.push_str("#[allow(clippy::too_many_arguments)]\n");
    }
}

pub(super) fn empty(shape: c::RowCount) -> &'static str {
    match shape {
        c::RowCount::One => "()",
        c::RowCount::Optional => "None",
        c::RowCount::Many => "Vec::new()",
    }
}

fn member_checks(
    i: &Instance<'_>,
    call: &Call<'_>,
    params: &[(String, String)],
    action: bool,
    label: &str,
    out: &mut String,
) {
    if action
        && call.inputs.iter().any(|part| {
            i.identity_part(part)
                .is_some_and(|(_, set, _)| set.owner == Owner::Concept)
        })
    {
        let state = &i.name;
        let _ = writeln!(
            out,
            "let Ok(read) = runtime::checked_read(flow, || cx.states.{state}.read_tx(flow)) else {{ return Call::Faulted; }};"
        );
    }
    let mut names = Names::default();
    for (name, _) in params {
        names.claim(bare(name));
    }
    let members = names.claim("members");
    for (part, (name, _)) in call.inputs.iter().zip(params) {
        let Some((_, set, method)) = i.identity_part(part) else {
            continue;
        };
        if set.owner != Owner::Concept {
            continue;
        }
        let contains = contains(part, name, method);
        let code = format!("{}NotFound", title(&part.name));
        if action {
            let _ = writeln!(
                out,
                "if !({contains}) {{ return Call::Refused({code:?}); }}"
            );
        } else {
            let miss = if call.shape == c::RowCount::One {
                format!("Err(NotFound::Member {{ call: {label:?}, code: {code:?} }})")
            } else {
                format!("Ok({})", empty(call.shape))
            };
            match part.count {
                Count::One => {
                    let _ = writeln!(
                        out,
                        "let {members} = read.{method}();\nlet Some({name}) = {members}.get({name}) else {{ return {miss}; }};"
                    );
                }
                Count::Optional => {
                    let _ = writeln!(
                        out,
                        "let {members} = read.{method}();\nlet {name} = match {name} {{
                            Some(id) => {{
                                let Some(view) = {members}.get(id) else {{ return {miss}; }};
                                Some(view)
                            }}
                            None => None,
                        }};"
                    );
                }
                Count::Set | Count::Seq => {
                    let _ = writeln!(out, "if !({contains}) {{ return {miss}; }}");
                }
            }
        }
    }
}

pub(super) fn call_parameters(i: &Instance<'_>, call: &Call<'_>) -> Vec<(String, String)> {
    let mut names = Names::default();
    for name in [
        "cx",
        "flow",
        "read",
        "tx",
        "mark",
        "output",
        "result",
        "reactions",
    ] {
        names.claim(name);
    }
    call.inputs
        .iter()
        .map(|part| (names.claim(&crate::names::snake(&part.name)), i.part(part)))
        .collect()
}

pub(super) fn parameters(params: &[(String, String)]) -> String {
    params
        .iter()
        .map(|(name, ty)| format!(", {name}: {ty}"))
        .collect()
}

pub(super) fn args(params: &[(String, String)]) -> String {
    params.iter().map(|(name, _)| format!(", {name}")).collect()
}

pub(super) enum QueryHandle {
    Direct,
    View,
}

pub(super) fn forward_query(
    shape: c::RowCount,
    invocation: &str,
    flow: &str,
    handle: QueryHandle,
) -> String {
    match (shape, handle) {
        (c::RowCount::One, QueryHandle::Direct) => format!("runtime::direct_read({invocation})"),
        (c::RowCount::One, QueryHandle::View) => invocation.into(),
        (_, _) => format!("runtime::query_value({flow}, {invocation})"),
    }
}
