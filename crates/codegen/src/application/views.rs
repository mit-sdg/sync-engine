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
                    let params: Vec<_> = view
                        .inputs
                        .iter()
                        .map(|local| (body.local(local), self.types.value(local.value)))
                        .collect();
                    let signature = calls::parameters(&params);
                    let args = calls::args(&params);
                    let read = if params.is_empty() {
                        format!("view_{function}")
                    } else {
                        format!("|cx, flow| view_{function}(cx, flow{args})")
                    };
                    let result = self.types.result(&view.signature.result);
                    let returns = format!("Result<{result}, NotFound>");
                    if let c::ResultShape::Row { fields, .. } = &view.signature.result {
                        let alias = format!("{}Row", stem(function));
                        let row = self.types.row(fields);
                        if alias != row {
                            let _ = writeln!(out, "pub type {alias} = {row};");
                        }
                    }
                    let _ = writeln!(
                        out,
                        "impl App {{
                        pub fn {name}(&mut self, now: u64{signature}) -> {returns} {{
                            self.read_view(now, {read})
                        }}
                    }}"
                    );
                    let _ = writeln!(
                        out,
                        "fn view_{function}(cx: &Cx<'_>, flow: &Flow{signature}) -> {returns} {{"
                    );
                    match &view.body {
                        c::ViewBody::Facts(rows) => body.view_rows(rows, &d.name, false, out),
                        c::ViewBody::Code { reads } => {
                            let handle = format!("{}Reads", stem(function));
                            let _ = writeln!(
                                out,
                                "CodeViews::{name}(&cx.concepts.computing, {handle} {{ cx, flow }}{args})\n}}"
                            );
                            let _ = writeln!(
                                trait_code,
                                "fn {name}(&self, reads: {handle}<'_>{signature}) -> {returns};"
                            );
                            self.code_reads(reads, &handle, out);
                            continue;
                        }
                    }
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
                    let wire = if super::types::identity_result(self.program, &signature.result) {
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
            "pub struct {handle}<'a> {{ cx: &'a Cx<'a>, flow: &'a Flow }}\nimpl<'a> {handle}<'a> {{"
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
                "pub struct {handle}{ty}<'a> {{ cx: &'a Cx<'a>, flow: &'a Flow }}\nimpl {handle}{ty}<'_> {{"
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
                let _ = writeln!(
                    out,
                    "pub fn {method}(&self{}) -> {result} {{ {f}(self.cx, self.flow{}) }}",
                    calls::parameters(&params),
                    calls::args(&params)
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
                    "pub fn {method}(&self, id: {module}::{id}) -> bool {{ self.cx.states.{state}.read_tx(self.flow).is_ok_and(|read| read.{access}().contains(id)) }}"
                );
            }
            out.push_str("}\n");
        }
    }
}

impl Body<'_, '_> {
    fn view_rows(&mut self, rows: &c::ViewRows, declaration: &str, nested: bool, out: &mut String) {
        let (open, close) = if nested { ("", "") } else { ("Ok(", ")") };
        let total = matches!(
            rows.result,
            c::ResultShape::Row {
                count: c::RowCount::One,
                ..
            }
        );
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
            let _ = writeln!(out, "Ok({})", self.condition(condition));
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
        let has_skip = rows
            .lines
            .iter()
            .take_while(|line| {
                !matches!(
                    line,
                    c::ViewLine::Fact(c::Fact {
                        form: c::FactForm::Each(_),
                        ..
                    })
                )
            })
            .any(|line| match line {
                c::ViewLine::Fact(c::Fact {
                    form: c::FactForm::Condition(_),
                    ..
                }) => true,
                c::ViewLine::Fact(c::Fact {
                    form: c::FactForm::Bind(bind),
                    ..
                }) => {
                    bind.missing == c::Missing::SkipCase
                        || bind
                            .pattern
                            .iter()
                            .any(|p| p.missing == c::Missing::SkipCase)
                }
                _ => false,
            });
        if has_skip {
            let _ = writeln!(out, "'{case}: {{");
        }
        let mut skip = format!("break '{case}");
        let mut levels = 0;
        for line in &rows.lines {
            match line {
                c::ViewLine::Fact(fact) => {
                    self.fact(fact, &skip, out);
                    if matches!(fact.form, c::FactForm::Each(_)) {
                        levels += 1;
                        skip = "continue".into();
                    }
                }
                c::ViewLine::Nested { local, rows } => {
                    let name = self.local(local);
                    let _ = writeln!(out, "let {name} = {{");
                    self.view_rows(rows, declaration, true, out);
                    out.push_str("};\n");
                }
            }
        }
        if let c::ResultShape::Row { fields, .. } = &rows.result {
            let mut row = format!("{} {{", self.app.types.row(fields));
            for (part, id) in fields.iter().zip(&rows.fields) {
                let name = self.var(*id);
                let value = self.binding_value(*id).unwrap_or(part.value);
                let expr = self.adapt(self.use_value(name, value, total), value, part.value);
                let _ = writeln!(
                    row,
                    "{},",
                    super::types::initialize(&field(fields, &part.name), &expr)
                );
            }
            row.push('}');
            if total {
                for key in &rows.order_by {
                    let _ = writeln!(out, "{};", self.expr(&key.key));
                }
                let _ = writeln!(out, "{open}{row}{close}");
                return;
            }
            if has_bounds {
                let limit = rows
                    .limit
                    .as_ref()
                    .map_or_else(|| "usize::MAX".into(), |expr| self.expr(expr));
                let offset = rows
                    .offset
                    .as_ref()
                    .map_or_else(|| "0".into(), |expr| self.expr(expr));
                let _ = writeln!(
                    out,
                    "if {bounds}.is_none() {{ {bounds} = Some(({offset}, {limit})); }}"
                );
            }
            if rows.order_by.is_empty() {
                let _ = writeln!(out, "{selected}.push({row});");
            } else {
                let keys: Vec<_> = rows
                    .order_by
                    .iter()
                    .map(|key| {
                        let expr = self.expr(&key.key);
                        if key.direction == c::Direction::Descending {
                            format!("::std::cmp::Reverse({expr})")
                        } else {
                            expr
                        }
                    })
                    .collect();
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
            for key in &rows.order_by {
                let _ = writeln!(out, "let _ = {};", self.expr(&key.key));
            }
            if !has_bounds {
                let _ = writeln!(out, "{selected}.push(());");
            } else {
                let limit = rows
                    .limit
                    .as_ref()
                    .map_or_else(|| "usize::MAX".into(), |expr| self.expr(expr));
                let offset = rows
                    .offset
                    .as_ref()
                    .map_or_else(|| "0".into(), |expr| self.expr(expr));
                let _ = writeln!(
                    out,
                    "if {bounds}.is_none() {{ {bounds} = Some(({offset}, {limit})); }}\n{selected}.push(());"
                );
            }
        } else if !has_skip && levels == 0 {
            out.push_str("Ok(true)\n");
            return;
        } else {
            out.push_str("return Ok(true);\n");
        }
        for _ in 0..levels + usize::from(has_skip) {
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
