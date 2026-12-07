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
        out.push_str("}\nimpl App {
            pub fn without_reactions<T>(&mut self, now: u64, seed: u64, run: impl FnOnce(Direct<'_, '_>) -> Result<T, Code>) -> Result<T, Failure<Code>> {
                let cx = Cx { states: &self.states, concepts: &self.concepts, wire: &self.wire, after: &self.after };
                self.store.flow(now, seed, |flow| {
                    let flow = ::std::cell::RefCell::new(flow);
                    run(Direct {\n");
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
                "pub struct {ty}<'a, 'flow> {{ cx: &'a Cx<'a>, flow: &'a ::std::cell::RefCell<&'flow mut Flow> }}\nimpl {ty}<'_, '_> {{"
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
                let params = calls::call_parameters(i, &call);
                let args = calls::args(&params);
                let parts = calls::parameters(&params);
                let method = &call.names.method;
                let invoke = if action {
                    self.checked_action(i, &call, name)
                } else {
                    i.function(&call, false)
                };
                let row = i.raw_result(call.names, call.outputs);
                if action {
                    let _ = writeln!(
                        out,
                        "pub fn {method}(&self{parts}) -> Result<{row}, Code> {{
                        direct_result({invoke}(self.cx, &mut self.flow.borrow_mut(){args}))
                    }}"
                    );
                } else if call.shape == RowCount::One {
                    let _ = writeln!(out, "pub fn {method}(&self{parts}) -> Result<{row}, Code> {{
                        direct_read(&self.flow.borrow(), {invoke}(self.cx, &self.flow.borrow(){args}))
                    }}");
                } else {
                    let shape = types::counted(call.shape, &row);
                    let _ = writeln!(
                        out,
                        "pub fn {method}(&self{parts}) -> {shape} {{ {invoke}(self.cx, &self.flow.borrow(){args}) }}"
                    );
                }
            }
            out.push_str("}\n");
        }
    }
}
