use super::{App, calls, fragment, stem, types};
use composition::checked::RowCount;
use std::fmt::Write;

impl App<'_> {
    pub(super) fn render_direct(&self, out: &mut String) {
        out.push_str("pub struct Direct<'a, 'flow> {\n");
        for i in &self.instances {
            let _ = writeln!(
                out,
                "pub {}: Direct{}<'a, 'flow>,",
                i.name,
                stem(fragment(&i.name))
            );
        }
        let context = self.context();
        let _ = writeln!(out, "}}\nimpl App {{
            pub fn without_reactions<T>(&mut self, now: u64, seed: u64, run: impl FnOnce(Direct<'_, '_>) -> Result<T, Code>) -> Result<T, Failure<Code>> {{
                let cx = {context};
                self.store.named_flow(\"without_reactions\", now, seed, |flow| {{
                    let flow = ::std::cell::RefCell::new(flow);
                    run(Direct {{\n");
        for i in &self.instances {
            let _ = writeln!(
                out,
                "{}: Direct{} {{ cx: &cx, flow: &flow }},",
                i.name,
                stem(fragment(&i.name))
            );
        }
        out.push_str("})\n})\n}\n}\n");
        for i in &self.instances {
            let ty = format!("Direct{}", stem(fragment(&i.name)));
            let _ = writeln!(
                out,
                "pub struct {ty}<'a, 'flow> {{ cx: &'a Cx<'a>, flow: &'a ::std::cell::RefCell<&'flow mut Flow<'static>> }}\nimpl {ty}<'_, '_> {{"
            );
            for (name, action) in i
                .schema
                .actions
                .iter()
                .map(|a| (&a.name, true))
                .chain(i.schema.queries.iter().map(|q| (&q.name, false)))
            {
                let Some(call) = i.call(name, action) else {
                    continue;
                };
                let dispatches =
                    action && self.checked_action(i, &call, name) != i.function(&call, true);
                let mut params = calls::call_parameters(i, &call);
                let mut arguments = String::new();
                let mut kinds = String::new();
                for (part, (name, ty)) in call.inputs.iter().zip(&mut params) {
                    if let Some(identity) = self.types.part_identity(i, part) {
                        *ty = count_part(part, identity);
                        if i.identity_part(part).is_some_and(|(_, set, _)| {
                            set.owner == concept::schema::Owner::Parameter
                        }) {
                            let check = match part.count {
                                concept::written::Count::One => {
                                    format!("self.cx.wire.is_kind({name})")
                                }
                                concept::written::Count::Optional => {
                                    format!("{name}.is_none_or(|id| self.cx.wire.is_kind(id))")
                                }
                                _ => format!("{name}.iter().all(|&id| self.cx.wire.is_kind(id))"),
                            };
                            let failure = if action || call.shape == RowCount::One {
                                "Err(\"BadInput\")"
                            } else {
                                calls::empty(call.shape)
                            };
                            let _ = writeln!(kinds, "if !({check}) {{ return {failure}; }}");
                        }
                    }
                    let argument = i.to_concept(part, name);
                    if dispatches && part.count == concept::written::Count::Set {
                        let _ = write!(arguments, ", runtime::normalize_set({argument})");
                    } else {
                        let _ = write!(arguments, ", {argument}");
                    }
                }
                let parts = calls::parameters(&params);
                let method = &call.names.method;
                let invoke = if action {
                    self.checked_action(i, &call, name)
                } else {
                    i.function(&call, false)
                };
                let raw = i.raw_result(call.names, call.outputs);
                let identity = if let [part] = call.outputs {
                    self.types.part_identity(i, part).map(|ty| (part, ty))
                } else {
                    None
                };
                let row = identity.map_or(raw, |(part, identity)| count_part(part, identity));
                let flow = if action {
                    "&mut self.flow.borrow_mut()"
                } else {
                    "&self.flow.borrow()"
                };
                let invoke = format!("{invoke}(self.cx, {flow}{arguments})");
                let body = if action {
                    format!("runtime::direct_result({invoke})")
                } else {
                    calls::forward_query(call.shape, &invoke, flow, calls::QueryHandle::Direct)
                };
                let result = if action || call.shape == RowCount::One {
                    format!("Result<{row}, Code>")
                } else {
                    types::counted(call.shape, &row)
                };
                let body = if let Some((part, identity)) = identity {
                    let convert =
                        calls::map_part(part, "value", |id| format!("{identity}({id}.into())"));
                    if call.shape == RowCount::Many && !action {
                        format!("{body}.into_iter().map(|value| {convert}).collect()")
                    } else {
                        format!("{body}.map(|value| {convert})")
                    }
                } else {
                    body
                };
                calls::allow_arity(out, params.len() + 1);
                let _ = writeln!(
                    out,
                    "pub fn {method}(&self{parts}) -> {result} {{ {kinds}{body} }}"
                );
            }
            out.push_str("}\n");
        }
    }
}

fn count_part(part: &concept::schema::Part, ty: &str) -> String {
    match part.count {
        concept::written::Count::One => ty.into(),
        concept::written::Count::Optional => format!("Option<{ty}>"),
        _ => format!("Vec<{ty}>"),
    }
}
