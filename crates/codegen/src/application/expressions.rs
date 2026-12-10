use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    fmt::Write,
};

use composition::checked as c;

use super::{
    App,
    types::{self, field},
};
use crate::names::{Names, snake};

pub(super) struct Body<'a, 'app> {
    pub app: &'a App<'app>,
    locals: HashMap<c::BindingId, (String, c::Value)>,
    pub reads: HashSet<c::BindingId>,
    pub borrowed: HashSet<c::BindingId>,
    pub cached: HashMap<c::Site, usize>,
    pub movable: HashSet<c::BindingId>,
    pub context: Cell<bool>,
    pub flow: bool,
    names: Names,
    pub handlers: &'a [c::Handler],
    pub step_outputs: Vec<c::Local>,
    pub used: super::bindings::Reads,
    pub discard_call: Option<c::Site>,
    pub request: bool,
    pub answer: Option<c::Value>,
    next: usize,
}

impl<'a, 'app> Body<'a, 'app> {
    pub(super) fn new(app: &'a App<'app>) -> Self {
        let mut names = Names::default();
        for name in [
            "cx",
            "flow",
            "cases",
            "rows",
            "keys",
            "input",
            "wire",
            "items",
            "a",
            "b",
            "row",
            "value",
            "item",
            "id",
            "selected",
            "seen",
            "offset",
            "limit",
            "left",
            "right",
            "output",
            "code",
            "computation_cache",
        ] {
            names.claim(name);
        }
        Self {
            app,
            locals: HashMap::new(),
            reads: HashSet::new(),
            borrowed: HashSet::new(),
            cached: HashMap::new(),
            movable: HashSet::new(),
            context: Cell::new(false),
            flow: false,
            names,
            handlers: &[],
            step_outputs: Vec::new(),
            used: super::bindings::Reads::default(),
            discard_call: None,
            request: false,
            answer: None,
            next: 0,
        }
    }

    pub(super) fn local(&mut self, local: &c::Local) -> String {
        self.locals
            .entry(local.id)
            .or_insert_with(|| {
                let name = self.names.claim(&snake(&local.name));
                let name = if self.used.contains(&local.id) || name.starts_with('_') {
                    name
                } else {
                    format!("_{}", crate::model::bare(&name))
                };
                (name, local.value)
            })
            .0
            .clone()
    }

    pub(super) fn set_local_value(&mut self, local: &c::Local) {
        if let Some((_, value)) = self.locals.get_mut(&local.id) {
            *value = local.value;
        }
    }

    pub(super) fn binding_value(&self, id: c::BindingId) -> Option<c::Value> {
        self.locals.get(&id).map(|(_, value)| *value)
    }

    pub(super) fn var(&self, id: c::BindingId) -> &str {
        self.locals.get(&id).map_or("_binding", |(name, _)| name)
    }

    pub(super) fn temp(&mut self, purpose: &str) -> String {
        let n = self.next;
        self.next += 1;
        self.names.claim(&format!("{purpose}_{n}"))
    }

    pub(super) fn use_value(&self, name: &str, value: c::Value, move_value: bool) -> String {
        if move_value || self.copy(value) {
            name.into()
        } else if matches!(self.ty(value), c::Type::Value(_)) {
            format!("runtime::owned(&{name})")
        } else {
            format!("({name}).clone()")
        }
    }

    pub(super) fn copy(&self, value: c::Value) -> bool {
        matches!(
            self.ty(value),
            c::Type::Unit
                | c::Type::Identity(_)
                | c::Type::Classification { .. }
                | c::Type::Scalar(c::Scalar::Flag | c::Scalar::Number | c::Scalar::Instant)
        )
    }

    pub(super) fn ty(&self, value: c::Value) -> &c::Type {
        &self.app.program.types[value.ty.0]
    }

    pub(super) fn expr(&mut self, expr: &c::Expr) -> String {
        use c::Expression::*;
        match &expr.form {
            Literal(literal) => self.literal(literal, expr.value),
            Now => {
                self.flow = true;
                if matches!(self.ty(expr.value), c::Type::Value(_)) {
                    let ty = self.app.types.value(present(expr.value));
                    format!("<{ty} as ::engine::FromClock>::from_clock(flow.now())")
                } else {
                    "flow.now()".into()
                }
            }
            Binding(id) => {
                self.reads.insert(*id);
                let name = self.var(*id);
                let original = self.locals.get(id).map_or(expr.value, |(_, value)| *value);
                self.adapt(
                    if self.borrowed.contains(id) {
                        format!("runtime::owned({name})")
                    } else {
                        self.use_value(name, original, self.movable.contains(id))
                    },
                    original,
                    expr.value,
                )
            }
            Constant(id) => {
                let c::Body::Constant(value) = &self.app.program.declarations[id.0].body else {
                    return "()".into();
                };
                self.adapt(self.expr_literal(value), value.value, expr.value)
            }
            Fields { row, path } => {
                if let (c::Expression::Binding(id), [part]) = (&row.form, path.as_slice())
                    && let Some((name, actual)) = self.locals.get(id)
                    && *actual == row.value
                    && !missing(*actual)
                    && let c::Type::Row { fields, .. } = self.ty(*actual)
                    && let Some(column) = fields.iter().find(|column| column.name == part.name)
                {
                    let code = self.use_value(
                        &format!("{name}.{}", field(fields, &part.name)),
                        column.value,
                        self.movable.contains(id),
                    );
                    let actual = column.value;
                    self.reads.insert(*id);
                    return self.adapt(code, actual, expr.value);
                }
                let mut code = self.expr(row);
                let mut value = row.value;
                for part in path {
                    let (name, column) = match self.ty(value) {
                        c::Type::Row { fields, .. } => (
                            field(fields, &part.name),
                            fields
                                .iter()
                                .find(|f| f.name == part.name)
                                .map_or(part.value, |f| f.value),
                        ),
                        _ => (super::rust(&part.name), part.value),
                    };
                    code = if missing(value) {
                        let map = if missing(column) { "and_then" } else { "map" };
                        format!("({code}).{map}(|row| row.{name})")
                    } else {
                        format!("({code}).{name}")
                    };
                    value = c::Value {
                        presence: if missing(value) {
                            c::Presence::MaybeMissing
                        } else {
                            column.presence
                        },
                        ..column
                    };
                }
                self.adapt(code, value, expr.value)
            }
            Call(call) => self.invoke(expr, call),
            Aggregate(op, operand) => self.aggregate(expr, *op, operand),
            List(items) => {
                let c::Type::List { element, .. } = self.ty(expr.value) else {
                    return "Vec::new()".into();
                };
                let element = *element;
                let items = items
                    .iter()
                    .map(|item| self.as_value(item, element))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("vec![{items}]")
            }
            Record(fields) => {
                let c::Type::Row { fields: shape, .. } = self.ty(expr.value) else {
                    return "()".into();
                };
                let shape = shape.clone();
                let name = self.app.types.row(&shape);
                let mut code = format!("{name} {{");
                for arg in fields {
                    if let Some(part) = shape.iter().find(|part| part.name == arg.part) {
                        let name = field(&shape, &arg.part);
                        let value = self.as_value(&arg.value, part.value);
                        let _ = write!(code, "{},", types::initialize(&name, &value));
                    }
                }
                code.push('}');
                code
            }
            Comprehension(each, select) => {
                let mut out = String::from("{ let mut items = Vec::new();");
                self.each(each, &mut out);
                let _ = write!(out, "items.push({}); }} items }}", self.expr(select));
                out
            }
            Not { count, operand } => {
                let value = self.condition(operand);
                if count % 2 == 0 {
                    value
                } else {
                    format!("!({value})")
                }
            }
            Presence(test, value) => {
                let code = self.expr(value);
                let exists = match (self.ty(value.value), missing(value.value)) {
                    (c::Type::List { .. }, true) => {
                        format!("({code}).is_some_and(|items| !items.is_empty())")
                    }
                    (c::Type::List { .. }, false) => format!("!({code}).is_empty()"),
                    _ => format!("({code}).is_some()"),
                };
                if *test == c::PresenceTest::No {
                    format!("!({exists})")
                } else {
                    exists
                }
            }
            Compare(op, left, right) => self.compare(expr.value, *op, left, right),
            Member(value, identity) => {
                self.context.set(true);
                self.flow = true;
                let i = self.app.instance(&identity.instance);
                let Some((index, _, method)) = i.set(&identity.set) else {
                    return "false".into();
                };
                let ty = &i.interface.identities[index];
                let instance = &i.name;
                let module = &i.module;
                let code = self.expr(value);
                let contains = format!(
                    "cx.states.{instance}.read_tx(flow).map_err(NotFound::from)?.{method}().contains({module}::{ty}::from_ref(id.into()))"
                );
                let result = if missing(value.value) {
                    format!("match {code} {{ Some(id) => {contains}, None => false }}")
                } else {
                    format!("{{ let id = {code}; {contains} }}")
                };
                self.flag(result, expr.value)
            }
            IsKind(value, identity) => {
                self.context.set(true);
                let origin = types::origin(identity);
                let code = self.expr(value);
                let result = if missing(value.value) {
                    format!("({code}).is_some_and(|id| cx.wire.is_origin(id.into(), {origin:?}))")
                } else {
                    format!("cx.wire.is_origin(({code}).into(), {origin:?})")
                };
                self.flag(result, expr.value)
            }
            And(items) | Or(items) => {
                let op = if matches!(&expr.form, And(_)) {
                    " && "
                } else {
                    " || "
                };
                let operands = items
                    .iter()
                    .map(|item| format!("({})", self.condition(item)))
                    .collect::<Vec<_>>()
                    .join(op);
                self.flag(operands, expr.value)
            }
        }
    }

    pub(super) fn answer_value(&mut self, expr: &c::Expr, expected: c::Value) -> String {
        if let c::Expression::Record(parts) = &expr.form
            && parts.iter().all(|part| {
                matches!(
                    part.value.form,
                    c::Expression::Binding(_) | c::Expression::Literal(_)
                )
            })
        {
            let mut repeated = HashSet::new();
            for part in parts {
                if let c::Expression::Binding(id) = part.value.form
                    && !self.movable.insert(id)
                {
                    repeated.insert(id);
                }
            }
            self.movable.retain(|id| !repeated.contains(id));
        }
        let result = self.as_value(expr, expected);
        self.movable.clear();
        result
    }

    pub(super) fn condition(&mut self, expr: &c::Expr) -> String {
        use c::Expression::*;
        if missing(expr.value)
            && matches!(
                expr.form,
                Compare(..) | Member(..) | IsKind(..) | And(_) | Or(_)
            )
        {
            return self.expr(&c::Expr {
                value: present(expr.value),
                ..expr.clone()
            });
        }
        if matches!(self.ty(expr.value), c::Type::Value(_)) {
            let code = self.comparison_operand(expr);
            return if missing(expr.value) {
                format!("({code}).as_ref().is_some_and(::engine::Condition::holds)")
            } else {
                format!("::engine::Condition::holds(&({code}))")
            };
        }
        let code = self.expr(expr);
        if missing(expr.value) {
            format!("({code}).unwrap_or(false)")
        } else {
            code
        }
    }

    pub(super) fn page_bound(&mut self, expr: &c::Expr) -> String {
        if matches!(self.ty(expr.value), c::Type::Value(_)) {
            let code = self.comparison_operand(expr);
            format!("runtime::page_bound(&({code}))?")
        } else {
            self.expr(expr)
        }
    }

    pub(super) fn flag(&self, code: String, value: c::Value) -> String {
        if missing(value) {
            format!("Some({code})")
        } else {
            code
        }
    }

    pub(super) fn context_parameters(&self) -> (&'static str, &'static str) {
        (
            if self.context.get() { "cx" } else { "_cx" },
            if self.flow { "flow" } else { "_flow" },
        )
    }

    pub(super) fn each(&mut self, each: &c::Each, out: &mut String) {
        let list = match &each.list.form {
            c::Expression::Call(call) if invocation::streams(call) => {
                self.invoke_as(&each.list, call, invocation::Output::Iterator)
            }
            _ => self.expr(&each.list),
        };
        let list = if missing(each.list.value) {
            format!("({list}).unwrap_or_default()")
        } else {
            list
        };
        let local = self.local(&each.local);
        let _ = writeln!(out, "for {local} in {list} {{");
        if let Some(filter) = &each.filter {
            let _ = writeln!(out, "if !({}) {{ continue; }}", self.condition(filter));
        }
    }

    pub(super) fn as_value(&mut self, expr: &c::Expr, expected: c::Value) -> String {
        let code = self.expr(expr);
        self.adapt(code, expr.value, expected)
    }

    pub(super) fn adapt(&self, code: String, actual: c::Value, expected: c::Value) -> String {
        if self.app.types.value(actual) == self.app.types.value(expected) {
            return code;
        }
        match (missing(actual), missing(expected)) {
            (true, true) => {
                let converted = self.adapt("value".into(), present(actual), present(expected));
                format!("({code}).map(|value| {converted})")
            }
            (true, false) => self.adapt(
                format!("runtime::present({code})?"),
                present(actual),
                expected,
            ),
            (false, true) => format!("Some({})", self.adapt(code, actual, present(expected))),
            (false, false) => match (self.ty(actual), self.ty(expected)) {
                (c::Type::Identity(_), c::Type::Identity(_)) => {
                    format!("{}(({code}).into())", self.app.types.value(expected))
                }
                (c::Type::List { element: a, .. }, c::Type::List { element: b, .. }) => format!(
                    "({code}).into_iter().map(|item| {}).collect::<Vec<_>>()",
                    self.adapt("item".into(), *a, *b)
                ),
                (c::Type::Row { fields: a, .. }, c::Type::Row { fields: b, .. }) => {
                    let mut output = format!("{{ let row = {code}; {} {{", self.app.types.row(b));
                    for part in b {
                        if let Some(input) = a.iter().find(|f| f.name == part.name) {
                            let source = format!("row.{}", field(a, &part.name));
                            let _ = write!(
                                output,
                                "{}: {},",
                                field(b, &part.name),
                                self.adapt(source, input.value, part.value)
                            );
                        }
                    }
                    output.push_str("} }");
                    output
                }
                _ => code,
            },
        }
    }

    fn expr_literal(&self, expr: &c::Expr) -> String {
        match &expr.form {
            c::Expression::Literal(value) => self.literal(value, expr.value),
            c::Expression::List(items) => format!(
                "vec![{}]",
                items
                    .iter()
                    .map(|item| self.expr_literal(item))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => "()".into(),
        }
    }

    fn literal(&self, literal: &c::Literal, value: c::Value) -> String {
        let ty = self.app.types.value(present(value));
        let named = matches!(self.ty(value), c::Type::Value(_));
        let code = match literal {
            c::Literal::None => return format!("None::<{ty}>"),
            c::Literal::Flag(flag) if named => format!("runtime::literal::<{ty}, bool>({flag})?"),
            c::Literal::Flag(flag) => flag.to_string(),
            c::Literal::Text(text) => {
                let text = composition::decode_text(text);
                if named {
                    format!("runtime::literal::<{ty}, &str>({text:?})?")
                } else {
                    format!("String::from({text:?})")
                }
            }
            c::Literal::Number(number) if named => {
                format!(
                    "{{ const {{ assert!(runtime::number_fits::<{ty}>({number:?}), \"composition number is outside the value type's range\"); }} runtime::number::<{ty}>(::engine::Number::Literal({number:?}))? }}"
                )
            }
            c::Literal::Number(number) => format!("{number}usize"),
            c::Literal::Classification(variant) => {
                let rust = if let c::Type::Classification { concept, name } = self.ty(value) {
                    self.app
                        .classification(concept, name)
                        .1
                        .iter()
                        .find(|(ssf, _)| ssf == variant)
                        .map_or(variant.as_str(), |(_, rust)| rust)
                } else {
                    variant
                };
                format!("{ty}::{rust}")
            }
        };
        self.flag(code, value)
    }

    fn comparison_operand(&mut self, expr: &c::Expr) -> String {
        if let c::Expression::Binding(id) = expr.form
            && let Some((name, actual)) = self.locals.get(&id)
            && self.app.types.value(*actual) == self.app.types.value(expr.value)
        {
            self.reads.insert(id);
            return if self.borrowed.contains(&id) {
                format!("*{name}")
            } else {
                name.clone()
            };
        }
        self.expr(expr)
    }

    fn compare(
        &mut self,
        value: c::Value,
        op: c::Comparison,
        left: &c::Expr,
        right: &c::Expr,
    ) -> String {
        use c::Comparison::*;
        let same_types =
            self.app.types.value(present(left.value)) == self.app.types.value(present(right.value));
        let direct =
            same_types && !self.has_set(left.value) && !self.has_set(right.value) && op != In;
        let a = if direct {
            self.comparison_operand(left)
        } else {
            self.membership_list(left)
        };
        let b = if op == In || !direct {
            self.membership_list(right)
        } else {
            self.comparison_operand(right)
        };
        if direct && op == Is && missing(left.value) != missing(right.value) {
            let a = if missing(left.value) {
                format!("({a}).as_ref()")
            } else {
                format!("Some(&({a}))")
            };
            let b = if missing(right.value) {
                format!("({b}).as_ref()")
            } else {
                format!("Some(&({b}))")
            };
            return self.flag(format!("({a}) == ({b})"), value);
        }
        if !missing(left.value)
            && !missing(right.value)
            && self.app.types.value(left.value) == self.app.types.value(right.value)
            && direct
        {
            let op = match op {
                Is => "==",
                IsNot => "!=",
                Less => "<",
                LessOrEqual => "<=",
                Greater => ">",
                GreaterOrEqual => ">=",
                In => "==",
            };
            return self.flag(format!("({a}) {op} ({b})"), value);
        }
        let test = match op {
            Is | IsNot => {
                let equal = self.equal(present(left.value), present(right.value), "a", "b");
                if op == Is {
                    equal
                } else {
                    format!("!({equal})")
                }
            }
            In => {
                if let c::Type::List { element, .. } = self.ty(right.value) {
                    let equal = self.equal(present(left.value), present(*element), "a", "item");
                    let flatten = if missing(*element) { ".flatten()" } else { "" };
                    format!("b.iter(){flatten}.any(|item| {equal})")
                } else {
                    "false".into()
                }
            }
            Less => "a < b".into(),
            LessOrEqual => "a <= b".into(),
            Greater => "a > b".into(),
            GreaterOrEqual => "a >= b".into(),
        };
        let code = match (missing(left.value), missing(right.value)) {
            (false, false) => format!("{{ let a = &({a}); let b = &({b}); {test} }}"),
            (true, false) => format!(
                "{{ let value = &({a}); let b = &({b}); value.as_ref().is_some_and(|a| {test}) }}"
            ),
            (false, true) => {
                format!("{{ let a = &({a}); ({b}).as_ref().is_some_and(|b| {test}) }}")
            }
            (true, true) => format!(
                "match (({a}).as_ref(), ({b}).as_ref()) {{ (Some(a), Some(b)) => {test}, _ => false }}"
            ),
        };
        self.flag(code, value)
    }

    fn membership_list(&mut self, expr: &c::Expr) -> String {
        let list = if let c::Expression::Constant(id) = expr.form
            && let c::Body::Constant(value) = &self.app.program.declarations[id.0].body
        {
            value
        } else {
            expr
        };
        if let c::Expression::List(items) = &list.form
            && let c::Type::List { element, .. } = self.ty(list.value)
            && !missing(expr.value)
        {
            if let [item] = items.as_slice()
                && matches!(item.form, c::Expression::Binding(_))
                && !self.copy(item.value)
                && self.app.types.value(item.value) == self.app.types.value(*element)
            {
                return format!(
                    "::std::slice::from_ref(&({}))",
                    self.comparison_operand(item)
                );
            }
            let element = *element;
            let items = items
                .iter()
                .map(|item| self.as_value(item, element))
                .collect::<Vec<_>>();
            return format!("[{}]", items.join(", "));
        }
        self.comparison_operand(expr)
    }

    pub(super) fn has_set(&self, value: c::Value) -> bool {
        match self.ty(value) {
            c::Type::List { element, order } => {
                *order == c::ListOrder::Set || self.has_set(*element)
            }
            c::Type::Row { fields, .. } => fields.iter().any(|part| self.has_set(part.value)),
            _ => false,
        }
    }

    fn semantic_hash(&self, value: c::Value, name: &str) -> String {
        if !self.has_set(value) {
            return format!("runtime::value_hash({name})");
        }
        if missing(value) {
            let present = self.semantic_hash(present(value), "item");
            let name = name.trim_start_matches('&');
            return format!("runtime::value_hash(&({name}).as_ref().map(|item| {present}))");
        }
        match self.ty(value) {
            c::Type::List { element, order } => {
                let item = if self.has_set(*element) {
                    format!("|item| {}", self.semantic_hash(*element, "item"))
                } else {
                    "runtime::value_hash".into()
                };
                let name = name.trim_start_matches('&');
                let each = format!("({name}).iter().map({item})");
                if *order == c::ListOrder::Set {
                    format!("runtime::set_hash({each})")
                } else {
                    format!("runtime::ordered_hash({each})")
                }
            }
            c::Type::Row { fields, .. } => {
                let hashes = fields
                    .iter()
                    .map(|part| {
                        self.semantic_hash(
                            part.value,
                            &format!("&({name}).{}", field(fields, &part.name)),
                        )
                    })
                    .collect::<Vec<_>>();
                format!("runtime::value_hash(&[{}])", hashes.join(", "))
            }
            _ => format!("runtime::value_hash({name})"),
        }
    }

    fn equal(&self, left: c::Value, right: c::Value, a: &str, b: &str) -> String {
        if !self.has_set(left)
            && !self.has_set(right)
            && self.app.types.value(left) == self.app.types.value(right)
        {
            return if a.starts_with('&') && b.starts_with('&') {
                format!(
                    "{} == {}",
                    a.trim_start_matches('&'),
                    b.trim_start_matches('&')
                )
            } else {
                format!("{a} == {b}")
            };
        }
        if missing(left) || missing(right) {
            let lhs = if missing(left) {
                format!("({a}).as_ref()")
            } else {
                format!("Some({a})")
            };
            let rhs = if missing(right) {
                format!("({b}).as_ref()")
            } else {
                format!("Some({b})")
            };
            let equal = self.equal(present(left), present(right), "left", "right");
            return format!(
                "match ({lhs}, {rhs}) {{ (Some(left), Some(right)) => {equal}, (None, None) => true, _ => false }}"
            );
        }
        match (self.ty(left), self.ty(right)) {
            (c::Type::Identity(_), c::Type::Identity(_)) => {
                format!("Ref::from(*({a})) == Ref::from(*({b}))")
            }
            (
                c::Type::List {
                    element: left,
                    order: left_order,
                },
                c::Type::List {
                    element: right,
                    order: right_order,
                },
            ) => {
                let equal = self.equal(*left, *right, "left", "right");
                if *left_order == c::ListOrder::Set || *right_order == c::ListOrder::Set {
                    if !self.has_set(*left)
                        && !self.has_set(*right)
                        && self.app.types.value(*left) == self.app.types.value(*right)
                    {
                        return format!("runtime::same_hash_set({a}, {b})");
                    }
                    return format!("runtime::same_set({a}, {b}, |left, right| {equal})");
                }
                format!(
                    "({a}).len() == ({b}).len() && ({a}).iter().zip(({b}).iter()).all(|(left, right)| {equal})"
                )
            }
            (c::Type::Row { fields: left, .. }, c::Type::Row { fields: right, .. }) => {
                let tests = left
                    .iter()
                    .zip(left.iter().map(|f| field(left, &f.name)))
                    .filter_map(|(part, left_rust)| {
                        let other = right.iter().find(|f| f.name == part.name)?;
                        let right_rust = field(right, &other.name);
                        let a = format!("&({a}).{left_rust}");
                        let b = format!("&({b}).{right_rust}");
                        Some(format!("({})", self.equal(part.value, other.value, &a, &b)))
                    })
                    .collect::<Vec<_>>();
                if tests.is_empty() {
                    "true".into()
                } else {
                    tests.join(" && ")
                }
            }
            _ => format!("{a} == {b}"),
        }
    }
}

pub(super) fn missing(value: c::Value) -> bool {
    value.presence == c::Presence::MaybeMissing
}
pub(super) fn present(value: c::Value) -> c::Value {
    c::Value {
        presence: c::Presence::Present,
        ..value
    }
}

mod flow_use;
pub(super) mod invocation;
