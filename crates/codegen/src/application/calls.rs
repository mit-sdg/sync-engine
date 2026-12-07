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
        let instance = bare(&self.name);
        let method = bare(&call.names.method);
        let kind = if action { "call" } else { "query" };
        format!("{instance}_{kind}_{method}")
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

    fn action(&self, i: &Instance<'_>, call: &Call<'_>, schema: &schema::Action, out: &mut String) {
        let params = call_parameters(i, call);
        let returns = i.raw_result(call.names, call.outputs);
        let name = i.function(call, true);
        let state = &i.name;
        let module = &i.module;
        let method = &call.names.method;
        let args: String = params
            .iter()
            .map(|(name, _)| format!(", owned(&{name})"))
            .collect();
        let parts = parameters(&params);
        let label = format!("{}.{}", i.ssf.name.text, schema.name);
        let _ = writeln!(
            out,
            "fn {name}(cx: &Cx<'_>, flow: &mut Flow{parts}) -> Call<{returns}, Code> {{"
        );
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
            "{result}match cx.states.{state}.tx(flow) {{
            Ok(mut tx) => {module}::Actions::{method}(&cx.concepts.{state}, &mut tx{args}),
            Err(fault) => {{ flow.record_fault(fault); return Call::Faulted; }}
        }};\nif flow.faulted() {{ return Call::Faulted; }}"
        );
        if let Some(refusal) = &call.names.refusal {
            if call.outputs.is_empty() {
                out.push_str("if let Err(refusal) = result {\n");
            } else {
                out.push_str(
                    "let output = match result {\nOk(output) => output,\nErr(refusal) => {\n",
                );
            }
            out.push_str("flow.undo_to(mark);\nreturn Call::Refused(match refusal {\n");
            for (code, variant) in schema.refusals.iter().zip(&call.names.variants) {
                let _ = writeln!(out, "{module}::{refusal}::{variant} => {:?},", code.code);
            }
            out.push_str("});\n}\n");
            if !call.outputs.is_empty() {
                out.push_str("};\n");
            }
        }

        if let Some(triggers) = self
            .program
            .graph
            .actions
            .iter()
            .find(|t| t.action.instance == i.ssf.name.text && t.action.name == schema.name)
        {
            let invocation = super::reactions::TriggerCall {
                instance: i,
                call,
                params: &params,
                action: &triggers.action,
            };
            self.enqueue_after(&triggers.after, &invocation, out);
            if !triggers.when.is_empty() {
                out.push_str("let reactions = (|| {\n");
                self.dispatch_reactions("action", &triggers.when, Some(&invocation), out);
                let _ = writeln!(out, "Ok(())\n}})();\ncall_end(reactions, {output})\n}}");
                return;
            }
        }
        let _ = writeln!(out, "Call::Done({output})\n}}");
    }

    fn query(&self, i: &Instance<'_>, call: &Call<'_>, ssf: &str, out: &mut String) {
        let params = call_parameters(i, call);
        let parts = parameters(&params);
        let args = args(&params);
        let name = i.function(call, false);
        let row = i.raw_result(call.names, call.outputs);
        let result = if call.shape == c::RowCount::One {
            format!("Result<{row}, NotFound>")
        } else {
            types::counted(call.shape, &row)
        };
        let state = &i.name;
        let module = &i.module;
        let method = &call.names.method;
        let label = format!("{}.{}", i.ssf.name.text, ssf);
        let _ = writeln!(
            out,
            "fn {name}(cx: &Cx<'_>, flow: &Flow{parts}) -> {result} {{"
        );
        match call.shape {
            c::RowCount::One => {
                let _ = writeln!(out, "let read = cx.states.{state}.read_tx(flow)?;");
            }
            count => {
                let empty = empty(count);
                let _ = writeln!(
                    out,
                    "let Ok(read) = cx.states.{state}.read_tx(flow) else {{ return {empty}; }};"
                );
            }
        }
        member_checks(i, call, &params, false, &label, out);
        let invoke = format!("{module}::Queries::{method}(&cx.concepts.{state}, &read{args})");
        if call.shape == c::RowCount::One {
            let _ = writeln!(out, "Ok({invoke})\n}}");
        } else {
            let _ = writeln!(out, "{invoke}\n}}");
        }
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
    for (part, (name, _)) in call.inputs.iter().zip(params) {
        let Some((_, set, method)) = i.identity_part(part) else {
            continue;
        };
        if set.owner != Owner::Concept {
            continue;
        }
        let contains = match part.count {
            Count::One => format!("read.{method}().contains({name})"),
            Count::Optional => format!("{name}.is_none_or(|id| read.{method}().contains(id))"),
            Count::Set | Count::Seq => {
                format!("{name}.iter().all(|id| read.{method}().contains(*id))")
            }
        };
        let code = format!("{}NotFound", title(&part.name));
        if action {
            let state = &i.name;
            let _ = writeln!(
                out,
                "let read = match cx.states.{state}.read_tx(flow) {{
                Ok(read) => read,
                Err(fault) => {{ flow.record_fault(fault); return Call::Faulted; }}
            }};\nif !({contains}) {{ return Call::Refused({code:?}); }}"
            );
        } else {
            let miss = if call.shape == c::RowCount::One {
                format!("Err(NotFound::Member {{ call: {label:?}, code: {code:?} }})")
            } else {
                empty(call.shape).into()
            };
            let _ = writeln!(out, "if !({contains}) {{ return {miss}; }}");
        }
    }
}

pub(super) fn call_parameters(i: &Instance<'_>, call: &Call<'_>) -> Vec<(String, String)> {
    let mut names = Names::default();
    for name in [
        "cx",
        "flow",
        "read",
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
