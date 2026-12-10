use std::fmt::Write;

use composition::checked as c;

use super::{Body, missing, present};
use crate::application::{
    Instance,
    calls::{self, Call},
    types::field,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::application) enum Output {
    Value,
    Iterator,
    NamedRows,
    NamedResult,
}

pub(in crate::application) fn streams(call: &c::Invocation) -> bool {
    matches!(
        call.signature.result,
        c::ResultShape::Row {
            count: c::RowCount::Many,
            ..
        }
    ) && call.skip_on_missing.is_empty()
        && matches!(call.target, c::Target::Query(_) | c::Target::View(_))
}

impl Body<'_, '_> {
    pub(super) fn invoke(&mut self, expr: &c::Expr, call: &c::Invocation) -> String {
        self.invoke_as(expr, call, Output::Value)
    }

    pub(in crate::application) fn invoke_as(
        &mut self,
        expr: &c::Expr,
        call: &c::Invocation,
        output: Output,
    ) -> String {
        use c::Target::*;
        self.context.set(true);
        self.flow |= matches!(call.target, Action(_) | Query(_) | View(_));
        let action = matches!(call.target, Action(_));
        let concept = match &call.target {
            Action(target) | Query(target) => {
                let instance = self.app.instance(&target.instance);
                instance
                    .call(&target.name, action)
                    .map(|call| (instance, call))
            }
            _ => None,
        };
        use super::flow_use::{FlowUse, flow_use};
        let positions = call.arguments.iter().filter_map(|arg| {
            call.signature
                .inputs
                .iter()
                .position(|part| part.name == arg.part)
        });
        let reordered = !positions.is_sorted();
        let mut arguments = Vec::new();
        let mut has_statements = !call.skip_on_missing.is_empty();
        let label = if call.skip_on_missing.is_empty() {
            String::new()
        } else {
            format!("'{}", self.temp("lookup"))
        };
        let mut out = if label.is_empty() {
            "{\n".into()
        } else {
            format!("{label}: {{\n")
        };
        for arg in &call.arguments {
            let Some((index, part)) = call
                .signature
                .inputs
                .iter()
                .enumerate()
                .find(|(_, part)| part.name == arg.part)
            else {
                continue;
            };
            let use_flow = flow_use(&arg.value);
            let skipped = call.skip_on_missing.contains(&arg.part);
            let temporary = skipped
                || reordered
                || use_flow == FlowUse::Write
                || (action && use_flow == FlowUse::Read);
            let name = if temporary {
                self.temp("arg")
            } else {
                String::new()
            };
            let value = if call.skip_on_missing.contains(&arg.part) {
                let value = self.expr(&arg.value);
                let value = if value.ends_with('}') {
                    format!("({value})")
                } else {
                    value
                };
                let absent = if let c::ResultShape::Row {
                    count: c::RowCount::Many,
                    ..
                } = call.signature.result
                {
                    "Vec::new()"
                } else {
                    "None"
                };
                let _ = writeln!(
                    out,
                    "let Some({name}) = {value} else {{ break {label} {absent}; }};"
                );
                self.adapt(name.clone(), present(arg.value.value), part.value)
            } else {
                self.as_value(&arg.value, part.value)
            };
            let value = if let Some((instance, call)) = &concept {
                instance.to_concept(&call.inputs[index], &value)
            } else if self.app.types.is_set(part.value) && !self.app.types.is_set(arg.value.value) {
                let normalize = if missing(part.value) {
                    "normalize_optional_set"
                } else {
                    "normalize_set"
                };
                format!("runtime::{normalize}({value})")
            } else {
                value
            };
            if !temporary || value == name {
                arguments.push((index, value));
            } else {
                has_statements = true;
                let _ = writeln!(out, "let {name} = {value};");
                arguments.push((index, name));
            }
        }
        let mut args = String::new();
        for index in 0..call.signature.inputs.len() {
            let arg = arguments
                .iter()
                .find(|(i, _)| *i == index)
                .map_or("None", |(_, name)| name.as_str());
            let _ = write!(args, ", {arg}");
        }
        let invoke = match &call.target {
            Action(target) | Query(target) => {
                let Some((instance, schema)) = &concept else {
                    return "()".into();
                };
                let name = instance.function(schema, action);
                let code = format!("{name}(cx, flow{args})");
                if action {
                    self.action_result(expr, target, &code, has_statements)
                } else {
                    format!("{code}?")
                }
            }
            View(id) => format!(
                "view_{}(cx, flow{args}){}",
                crate::application::fragment(self.app.name(*id)),
                if output == Output::NamedResult {
                    ""
                } else {
                    "?"
                }
            ),
            Computation(id) => {
                let wire = if crate::application::types::computation_needs_wire(
                    self.app.program,
                    &call.signature,
                ) {
                    ", cx.wire"
                } else {
                    ""
                };
                format!(
                    "Computations::{}(&cx.concepts.computing{wire}{args})",
                    self.app.name(*id)
                )
            }
        };
        let result = if self.discard_call == Some(expr.site)
            || matches!(output, Output::NamedRows | Output::NamedResult)
        {
            invoke
        } else {
            match &call.signature.result {
                c::ResultShape::Predicate => self.flag(invoke, expr.value),
                c::ResultShape::Row { fields, count } => {
                    let named = matches!(call.target, View(_));
                    let skipped_total =
                        *count == c::RowCount::One && !call.skip_on_missing.is_empty();
                    let result = self.output(
                        expr,
                        *count,
                        fields,
                        invoke,
                        concept.as_ref(),
                        named,
                        skipped_total,
                        output == Output::Iterator,
                    );
                    if skipped_total && !self.output_is_optional(expr, fields) {
                        format!("Some({result})")
                    } else {
                        result
                    }
                }
            }
        };
        if has_statements {
            let _ = write!(out, "{result}\n}}");
            out
        } else {
            result
        }
    }

    fn action_result(
        &mut self,
        expr: &c::Expr,
        target: &c::ConceptCall,
        invoke: &str,
        scoped: bool,
    ) -> String {
        let discarded = self.discard_call == Some(expr.site);
        let handlers: Vec<_> = self
            .handlers
            .iter()
            .filter(|handler| handler.call == expr.site)
            .collect();
        if handlers.is_empty() {
            let discard = if discarded && !matches!(self.ty(expr.value), c::Type::Unit) {
                "let _ = "
            } else {
                ""
            };
            if self.request {
                let end = if scoped && !discard.is_empty() {
                    ";"
                } else {
                    ""
                };
                return format!("{discard}runtime::request_action({invoke})?{end}");
            }
            let action = format!("{}.{}", target.instance, target.name);
            let outcome = self.temp("outcome");
            let result = format!("runtime::reaction_action(flow, {action:?}, {outcome})?");
            let result = if discarded {
                format!("{discard}{result};")
            } else {
                result
            };
            return format!("{{ let {outcome} = {invoke}; {result} }}");
        }
        let done = if discarded {
            "Ok(_) => ()"
        } else {
            "Ok(output) => output"
        };
        let mut out = format!("match runtime::call_result({invoke})? {{\n{done},\n");
        for handler in handlers {
            let code = &handler.code;
            let outcome = match &handler.action {
                c::HandlerAction::Ignore if self.step_outputs.is_empty() => "break 'step".into(),
                c::HandlerAction::Ignore => {
                    let absent = self
                        .step_outputs
                        .iter()
                        .map(|_| "None")
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("break 'step ({absent},)")
                }
                c::HandlerAction::Fail(code) => format!("return Err(Exit::Aborted({code:?}))"),
                c::HandlerAction::CommitError(code) => {
                    format!("return Ok(RequestEnd::CommitError({code:?}))")
                }
                c::HandlerAction::Bind(bind) => {
                    let previous = self.handlers;
                    self.handlers = &[];
                    let mut replacement = String::from("{");
                    let value = self.expr(&bind.value);
                    self.bind(bind, &value, None, &mut replacement);
                    let values = self.step_tuple(bind);
                    let _ = write!(replacement, "break 'step {values} }}");
                    self.handlers = previous;
                    replacement
                }
            };
            let _ = writeln!(out, "Err({code:?}) => {outcome},");
        }
        if self.request {
            out.push_str("Err(code) => return Err(Exit::Aborted(code)),\n");
        } else {
            let call = format!("{}.{}", target.instance, target.name);
            let _ = writeln!(
                out,
                "Err(code) => {{ flow.record_refusal({call:?}, code); return Err(Exit::Faulted); }},"
            );
        }
        out.push('}');
        out
    }

    fn output_is_optional(&self, expr: &c::Expr, fields: &[c::Field]) -> bool {
        matches!(fields, [field] if missing(field.value) && !matches!(self.ty(expr.value), c::Type::Row { fields: desired, .. } if desired == fields))
    }

    #[allow(clippy::too_many_arguments)]
    fn output(
        &self,
        expr: &c::Expr,
        count: c::RowCount,
        fields: &[c::Field],
        invoke: String,
        concept: Option<&(&Instance<'_>, Call<'_>)>,
        named: bool,
        skipped_total: bool,
        iterator: bool,
    ) -> String {
        let want = if count == c::RowCount::Many {
            match self.ty(expr.value) {
                c::Type::List { element, .. } => *element,
                _ => expr.value,
            }
        } else {
            expr.value
        };
        let want_row = match self.ty(want) {
            c::Type::Row {
                fields: desired, ..
            } if fields.len() != 1 || desired == fields => Some(desired.as_slice()),
            _ => None,
        };
        let part = |index: usize, result: &c::Field| {
            let getter = match concept {
                Some((_, raw)) if fields.len() > 1 => format!("row.{}", raw.names.fields[index]),
                _ if named || fields.len() > 1 => format!("row.{}", field(fields, &result.name)),
                _ => "row".into(),
            };
            if let Some((instance, raw)) = concept
                && instance.identity_part(&raw.outputs[index]).is_some()
            {
                let ty = match self.ty(result.value) {
                    c::Type::List { element, .. } => self.app.types.value(present(*element)),
                    _ => self.app.types.value(present(result.value)),
                };
                return calls::map_part(&raw.outputs[index], &getter, |id| {
                    format!("{ty}({id}.into())")
                });
            }
            getter
        };
        let row = if let Some(shape) = want_row {
            if named && shape == fields || concept.is_none() && fields.len() > 1 && shape == fields
            {
                "row".into()
            } else {
                let mut row = format!("{} {{", self.app.types.row(shape));
                for field_out in shape {
                    if let Some((index, field_in)) = fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.name == field_out.name)
                    {
                        let output = field(shape, &field_out.name);
                        let value =
                            self.adapt(part(index, field_in), field_in.value, field_out.value);
                        let _ = write!(row, "{output}: {value},");
                    }
                }
                row.push('}');
                row
            }
        } else if let [single] = fields {
            let mut desired = want;
            if count == c::RowCount::Optional || skipped_total {
                desired.presence = single.value.presence;
            }
            self.adapt(part(0, single), single.value, desired)
        } else {
            "row".into()
        };
        let inner_optional =
            want_row.is_none() && fields.first().is_some_and(|part| missing(part.value));
        match count {
            c::RowCount::One if row == "row" => invoke,
            c::RowCount::One => format!("{{ let row = {invoke}; {row} }}"),
            c::RowCount::Optional if row == "row" && !inner_optional => invoke,
            c::RowCount::Optional if inner_optional => format!("({invoke}).and_then(|row| {row})"),
            c::RowCount::Optional => format!("({invoke}).map(|row| {row})"),
            c::RowCount::Many if row == "row" => invoke,
            c::RowCount::Many => {
                let collect = if iterator { "" } else { ".collect::<Vec<_>>()" };
                format!("({invoke}).into_iter().map(|row| {row}){collect}")
            }
        }
    }

    pub(super) fn aggregate(
        &mut self,
        expr: &c::Expr,
        aggregate: c::Aggregate,
        operand: &c::Expr,
    ) -> String {
        use c::Aggregate::*;
        if aggregate == Count {
            let list = self.comparison_operand(operand);
            let ty = self.app.types.value(present(expr.value));
            let named = matches!(self.ty(expr.value), c::Type::Value(_));
            let count = if missing(operand.value) {
                if named {
                    return format!(
                        "({list}).as_ref().map(|items| runtime::number::<{ty}>(::engine::Number::Count(items.len()))).transpose()?"
                    );
                }
                format!("({list}).as_ref().map(Vec::len)")
            } else {
                format!("({list}).len()")
            };
            return if named {
                format!("runtime::number::<{ty}>(::engine::Number::Count({count}))?")
            } else {
                count
            };
        }
        let list = self.expr(operand);
        if aggregate == Sum {
            return if missing(operand.value) {
                format!("({list}).map(runtime::sum).transpose()?")
            } else {
                format!("runtime::sum({list})?")
            };
        }
        let body = match aggregate {
            Count | Sum => "",
            Min => "items.into_iter().min()",
            Max => "items.into_iter().max()",
            First => "items.into_iter().next()",
            Distinct
                if let c::Type::List { element, .. } = self.ty(operand.value)
                    && self.has_set(*element) =>
            {
                let hash = self.semantic_hash(*element, "item");
                let equal = self.equal(*element, *element, "old", "item");
                return if missing(operand.value) {
                    format!(
                        "({list}).map(|items| runtime::distinct_by(items, |item| {hash}, |old, item| {equal}))"
                    )
                } else {
                    format!("runtime::distinct_by({list}, |item| {hash}, |old, item| {equal})")
                };
            }
            Distinct => {
                "{ let mut seen = ::std::collections::HashSet::new(); items.into_iter().filter(|item| seen.insert(runtime::owned(item))).collect::<Vec<_>>() }"
            }
        };
        if missing(operand.value) {
            let map = if matches!(aggregate, Min | Max | First) {
                "and_then"
            } else {
                "map"
            };
            format!("({list}).{map}(|items| {body})")
        } else {
            let output = format!("{{ let items = {list}; {body} }}");
            if matches!(aggregate, Min | Max | First) {
                output
            } else {
                self.flag(output, expr.value)
            }
        }
    }
}
