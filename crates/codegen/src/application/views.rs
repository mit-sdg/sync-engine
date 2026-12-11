use std::fmt::Write;

use composition::checked as c;
use concept::schema::Owner;

use super::{
    App, calls,
    expressions::Body,
    stem,
    types::{counted, field},
};
use crate::model::bare;

impl App<'_> {
    pub(super) fn render_views(&self, out: &mut String) {
        let mut trait_code = String::from("pub trait CodeViews {\n");
        let mut computing = String::from("pub trait Computations {\n");
        for (index, d) in self.program.declarations.iter().enumerate() {
            let name = &self.names[index];
            let function = super::fragment(name);
            match &d.body {
                c::Body::View(view) => {
                    let mut body = Body::new(self);
                    match &view.body {
                        c::ViewBody::Facts(rows) => body.used.view(rows),
                        c::ViewBody::Code { .. } => {
                            for local in &view.inputs {
                                body.used.keep(local.id);
                            }
                            body.context.set(true);
                            body.flow = true;
                        }
                    }
                    let params: Vec<_> = view
                        .inputs
                        .iter()
                        .map(|local| (body.local(local), self.types.value(local.value)))
                        .collect();
                    let signature = calls::parameters(&params);
                    let mut typed_args = String::new();
                    for (local, (name, _)) in view.inputs.iter().zip(&params) {
                        let argument = if self.types.is_set(local.value) {
                            let normalize = if super::expressions::missing(local.value) {
                                "normalize_optional_set"
                            } else {
                                "normalize_set"
                            };
                            format!("runtime::{normalize}({name})")
                        } else {
                            name.clone()
                        };
                        let _ = write!(typed_args, ", {argument}");
                    }
                    let args = calls::args(&params);
                    let read = if params.is_empty() {
                        format!("view_{function}")
                    } else {
                        format!("|cx, flow| view_{function}(cx, flow{typed_args})")
                    };
                    let result = match (
                        &view.signature.result,
                        self.types.view_row(c::DeclarationId(index)),
                    ) {
                        (c::ResultShape::Row { count, fields }, Some(alias)) => {
                            let row = self.types.row(fields);
                            let _ = writeln!(out, "pub type {alias} = {row};");
                            counted(*count, alias)
                        }
                        _ => self.types.result(&view.signature.result),
                    };
                    let returns = format!("Result<{result}, NotFound>");
                    let _ = writeln!(
                        out,
                        "impl App {{
                        pub fn {name}(&self, now: u64{signature}) -> {returns} {{
                            self.read_view(now, {read})
                        }}
                    }}"
                    );
                    let mut statements = String::new();
                    match &view.body {
                        c::ViewBody::Facts(rows) => {
                            body.view_rows(rows, &d.name, false, &mut statements)
                        }
                        c::ViewBody::Code { reads } => {
                            let handle = format!("{}Reads", stem(function));
                            let _ = writeln!(
                                statements,
                                "runtime::read_result(flow, CodeViews::{name}(&cx.concepts.computing, {handle} {{ cx, flow }}{args}))?"
                            );
                            let _ = writeln!(
                                trait_code,
                                "fn {name}(&self, reads: {handle}<'_>{signature}) -> {returns};"
                            );
                            self.code_reads(reads, &handle, out);
                        }
                    }
                    let (cx, flow) = body.context_parameters();
                    let _ = writeln!(
                        out,
                        "fn view_{function}({cx}: &Cx<'_>, {flow}: &Flow{signature}) -> {returns} {{"
                    );
                    out.push_str(&statements);
                    out.push_str("}\n");
                }
                c::Body::Computation(signature) => {
                    let names =
                        super::types::field_names(signature.inputs.iter().map(|f| f.name.as_str()));
                    let params: Vec<_> = signature
                        .inputs
                        .iter()
                        .zip(names)
                        .map(|(f, name)| (name, self.types.value(f.value)))
                        .collect();
                    let wire = if super::types::computation_needs_wire(self.program, signature) {
                        ", wire: &WireCx"
                    } else {
                        ""
                    };
                    let result = match &signature.result {
                        c::ResultShape::Row { fields, .. } if let [single] = fields.as_slice() => {
                            self.types.value(single.value)
                        }
                        _ => self.types.result(&signature.result),
                    };
                    let _ = writeln!(
                        computing,
                        "fn {name}(&self{wire}{}) -> {result};",
                        calls::parameters(&params)
                    );
                }
                _ => {}
            }
        }
        let _ = writeln!(out, "{computing}}}\n{trait_code}}}");
    }

    fn code_reads(&self, reads: &[String], handle: &str, out: &mut String) {
        let _ = writeln!(
            out,
            "pub struct {handle}<'a> {{ cx: &'a Cx<'a>, flow: &'a Flow<'a> }}\nimpl<'a> {handle}<'a> {{"
        );
        for name in reads {
            let instance = self.instance(name);
            let method = &instance.name;
            let ty = stem(bare(method));
            let _ = writeln!(
                out,
                "pub fn {method}(&self) -> {handle}{ty}<'a> {{ {handle}{ty} {{ cx: self.cx, flow: self.flow }} }}"
            );
        }
        out.push_str("}\n");
        for name in reads {
            let instance = self.instance(name);
            let state = &instance.name;
            let ty = stem(bare(state));
            let _ = writeln!(
                out,
                "pub struct {handle}{ty}<'a> {{ cx: &'a Cx<'a>, flow: &'a Flow<'a> }}\nimpl {handle}{ty}<'_> {{"
            );
            let mut names = crate::names::Names::default();
            for query in &instance.schema.queries {
                let Some(call) = instance.call(&query.name, false) else {
                    continue;
                };
                let method = names.claim(bare(&call.names.method));
                let params = calls::call_parameters(instance, &call);
                let f = instance.function(&call, false);
                let row = instance.raw_result(call.names, call.outputs);
                let result = if call.shape == c::RowCount::One {
                    format!("Result<{row}, NotFound>")
                } else {
                    counted(call.shape, &row)
                };
                let args = calls::args(&params);
                let invoke = format!("{f}(self.cx, self.flow{args})");
                let body = calls::forward_query(
                    call.shape,
                    &invoke,
                    "self.flow",
                    calls::QueryHandle::View,
                );
                let _ = writeln!(
                    out,
                    "pub fn {method}(&self{}) -> {result} {{ {body} }}",
                    calls::parameters(&params)
                );
            }
            for (index, set) in instance.schema.sets.iter().enumerate() {
                if set.owner != Owner::Concept {
                    continue;
                }
                let Some(access) = &instance.interface.sets[index] else {
                    continue;
                };
                let method = names.claim(&format!("in_{}", bare(access)));
                let id = &instance.interface.identities[index];
                let module = &instance.module;
                let _ = writeln!(
                    out,
                    "pub fn {method}(&self, id: {module}::{id}) -> bool {{ !self.flow.faulted() && self.cx.states.{state}.read_tx(self.flow).is_ok_and(|read| read.{access}().contains(id)) }}"
                );
            }
            out.push_str("}\n");
        }
    }
}

impl Body<'_, '_> {
    fn allow_move(&mut self, expr: &c::Expr, owned: &std::collections::HashSet<c::BindingId>) {
        let expr = if let c::Expression::Fields { row, .. } = &expr.form {
            row
        } else {
            expr
        };
        if let c::Expression::Binding(id) = expr.form
            && owned.contains(&id)
            && self.used.once(id)
        {
            self.movable.insert(id);
        }
    }

    fn forward_rows(
        &mut self,
        rows: &c::ViewRows,
        output: super::expressions::invocation::Output,
    ) -> Option<String> {
        use super::expressions::invocation::streams;
        if rows.limit.is_some() || rows.offset.is_some() || !rows.order_by.is_empty() {
            return None;
        }
        let c::ResultShape::Row {
            count: c::RowCount::Many,
            fields,
        } = &rows.result
        else {
            return None;
        };
        let [
            c::ViewLine::Fact(c::Fact {
                form: c::FactForm::Each(each),
                ..
            }),
        ] = rows.lines.as_slice()
        else {
            return None;
        };
        let c::Expression::Call(call) = &each.list.form else {
            return None;
        };
        let c::ResultShape::Row { fields: source, .. } = &call.signature.result else {
            return None;
        };
        if each.filter.is_none()
            && matches!(call.target, c::Target::View(_))
            && streams(call)
            && source == fields
            && rows.fields.as_slice() == [each.local.id]
        {
            Some(self.invoke_as(&each.list, call, output))
        } else {
            None
        }
    }

    fn view_rows(&mut self, rows: &c::ViewRows, declaration: &str, nested: bool, out: &mut String) {
        let (open, close) = if nested { ("", "") } else { ("Ok(", ")") };
        let total = matches!(
            rows.result,
            c::ResultShape::Row {
                count: c::RowCount::One,
                ..
            }
        );
        use super::expressions::invocation::Output;
        if !nested && let Some(source) = self.forward_rows(rows, Output::NamedResult) {
            let _ = writeln!(out, "{source}");
            return;
        }
        let predicate = rows.result == c::ResultShape::Predicate;
        if predicate
            && rows.limit.is_none()
            && rows.offset.is_none()
            && rows.order_by.is_empty()
            && let [
                c::ViewLine::Fact(c::Fact {
                    form: c::FactForm::Condition(condition),
                    ..
                }),
            ] = rows.lines.as_slice()
        {
            let test = self.condition(condition);
            if matches!(condition.form, c::Expression::Call(_))
                && let Some(call) = test.strip_suffix('?')
            {
                let _ = writeln!(out, "{call}");
            } else {
                let _ = writeln!(out, "Ok({test})");
            }
            return;
        }
        let selected = self.temp("rows");
        let bounds = self.temp("bounds");
        let case = self.temp("case");
        let has_bounds = rows.limit.is_some() || rows.offset.is_some();
        let count_cases = has_bounds || predicate && !rows.order_by.is_empty();
        if !total && (!predicate || count_cases) {
            let _ = writeln!(out, "let mut {selected} = Vec::new();");
            if has_bounds {
                let _ = writeln!(out, "let mut {bounds} = None;");
            }
        }
        let page_exit = (rows.limit.is_some()
            && rows.order_by.is_empty()
            && rows.lines.iter().any(|line| {
                matches!(
                    line,
                    c::ViewLine::Fact(c::Fact {
                        form: c::FactForm::Each(_),
                        ..
                    })
                )
            }))
        .then(|| self.temp("page"));
        if let Some(label) = &page_exit {
            let _ = writeln!(out, "'{label}: {{");
        }
        let mut selection = super::selection::Selection::new(
            case,
            rows.lines.iter().filter_map(|line| match line {
                c::ViewLine::Fact(fact) => Some(fact),
                c::ViewLine::Nested { .. } => None,
            }),
        );
        selection.open(out);
        let mut owned = std::collections::HashSet::new();
        for line in &rows.lines {
            match line {
                c::ViewLine::Fact(fact) => match &fact.form {
                    c::FactForm::Bind(bind) => {
                        self.allow_move(&bind.value, &owned);
                        selection.emit(self, fact, out);
                        self.movable.clear();
                        owned.extend(bind.pattern.iter().map(|part| part.local.id));
                    }
                    c::FactForm::Each(each) => {
                        self.allow_move(&each.list, &owned);
                        selection.emit(self, fact, out);
                        self.movable.clear();
                        owned.clear();
                        owned.insert(each.local.id);
                    }
                    c::FactForm::Condition(_) => selection.emit(self, fact, out),
                },
                c::ViewLine::Nested { local, rows } => {
                    owned.insert(local.id);
                    let name = self.local(local);
                    if let Some(source) = self.forward_rows(rows, Output::NamedRows) {
                        let _ = writeln!(out, "let {name} = {source};");
                    } else {
                        let _ = writeln!(out, "let {name} = {{");
                        self.view_rows(rows, declaration, true, out);
                        out.push_str("};\n");
                    }
                }
            }
        }
        let keys: Vec<_> = rows
            .order_by
            .iter()
            .map(|key| {
                let expr = self.expr(&key.key);
                if !total && !predicate && key.direction == c::Direction::Descending {
                    format!("::std::cmp::Reverse({expr})")
                } else {
                    expr
                }
            })
            .collect();
        if total || predicate {
            for key in &keys {
                let _ = writeln!(out, "let _ = {key};");
            }
        }
        if has_bounds && !total {
            let limit = rows
                .limit
                .as_ref()
                .map_or_else(|| "usize::MAX".into(), |expr| self.page_bound(expr));
            let offset = rows
                .offset
                .as_ref()
                .map_or_else(|| "0".into(), |expr| self.page_bound(expr));
            let _ = writeln!(
                out,
                "if {bounds}.is_none() {{ {bounds} = Some(({offset}, {limit})); }}"
            );
        }
        if let c::ResultShape::Row { fields, .. } = &rows.result {
            let mut row = format!("{} {{", self.app.types.row(fields));
            for (part, id) in fields.iter().zip(&rows.fields) {
                let name = self.var(*id);
                let value = self.binding_value(*id).unwrap_or(part.value);
                let expr = self.adapt(
                    self.use_value(
                        name,
                        value,
                        (total && !nested || owned.contains(id))
                            && rows.fields.iter().filter(|field| *field == id).count() == 1,
                    ),
                    value,
                    part.value,
                );
                let _ = writeln!(
                    row,
                    "{},",
                    super::types::initialize(&field(fields, &part.name), &expr)
                );
            }
            row.push('}');
            if total {
                let _ = writeln!(out, "{open}{row}{close}");
                return;
            }
            if keys.is_empty() {
                let _ = writeln!(out, "{selected}.push({row});");
            } else {
                let key = if keys.len() <= 12 {
                    format!("({},)", keys.join(", "))
                } else {
                    keys.into_iter()
                        .rev()
                        .fold("()".to_owned(), |rest, key| format!("({key}, {rest})"))
                };
                let _ = writeln!(out, "{selected}.push(({key}, {row}));");
            }
        } else if count_cases {
            let _ = writeln!(out, "{selected}.push(());");
        } else if !selection.can_skip && selection.levels == 0 {
            out.push_str("Ok(true)\n");
            return;
        } else {
            out.push_str("return Ok(true);\n");
        }
        if let Some(label) = &page_exit {
            let _ = writeln!(
                out,
                "if let Some((offset, limit)) = {bounds}
                && {selected}.len() >= usize::saturating_add(offset, limit) {{
                    break '{label};
                }}"
            );
        }
        selection.close(out);
        if page_exit.is_some() {
            out.push_str("}\n");
        }
        if predicate {
            if has_bounds {
                let _ = writeln!(
                    out,
                    "let (offset, limit) = {bounds}.unwrap_or((0, 0));\nOk(limit != 0 && {selected}.len() > offset)"
                );
            } else if count_cases {
                let _ = writeln!(out, "Ok(!{selected}.is_empty())");
            } else {
                out.push_str("Ok(false)\n");
            }
            return;
        }
        if !rows.order_by.is_empty() {
            let _ = writeln!(out, "{selected}.sort_by(|(a, _), (b, _)| a.cmp(b));");
        }
        // Keep the iterator concrete through pagination and the cardinality check.
        let map = if rows.order_by.is_empty() {
            ""
        } else {
            ".map(|(_, row)| row)"
        };
        let page = if has_bounds {
            let _ = writeln!(
                out,
                "let (offset, limit) = {bounds}.unwrap_or((0, usize::MAX));"
            );
            ".skip(offset).take(limit)"
        } else {
            ""
        };
        let iterator = format!("{selected}.into_iter(){map}{page}");
        if matches!(
            rows.result,
            c::ResultShape::Row {
                count: c::RowCount::Optional,
                ..
            }
        ) {
            let _ = writeln!(
                out,
                "let mut selected = {iterator};\nlet row = selected.next();\nif selected.next().is_some() {{ return Err(Fault::execution({declaration:?}).into()); }}\n{open}row{close}"
            );
        } else if rows.order_by.is_empty() && !has_bounds {
            let _ = writeln!(out, "{open}{selected}{close}");
        } else {
            let _ = writeln!(out, "{open}{iterator}.collect(){close}");
        }
    }
}
