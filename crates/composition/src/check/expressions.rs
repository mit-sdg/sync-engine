use super::{Checker, Context, Env, Match, Types, calls::CallUse, types::LiteralType};
use crate::{Kind, Position, checked as c, evaluation, written as w};

impl Checker<'_> {
    pub(super) fn expression(&mut self, expr: &w::Expr, env: &Env, context: Context) -> c::Expr {
        use w::Expression::*;
        let at = expr.at;
        match &expr.value {
            Name(name) => self.name(name, env),
            ConceptMember(name) => {
                self.error(Kind::UnknownOwnedSet, name.item.at);
                self.invalid(at)
            }
            Literal(literal) => self.literal(literal, at),
            Now => {
                let ty = self.scalar_literal(at, c::Scalar::Instant);
                self.expr(at, c::Value::present(ty), c::Expression::Now)
            }
            Call(call) => self.call_expr(call, at, env, context, CallUse::Expression),
            Fields { row, fields } => {
                let mut row = self.expression(row, env, context);
                for field in fields {
                    row = self.project(row, field, env);
                }
                row
            }
            List(items) => {
                let mut element = c::Value::present(self.types.variable());
                let items = evaluation::ordered(env, items, |env, item| {
                    let item = self.expression(item, env, context);
                    self.compatible(
                        item.value.ty,
                        element.ty,
                        Match::Pass,
                        Kind::TypeMismatch,
                        item.site.at,
                    );
                    element = element.maybe(element.missing() || item.value.missing());
                    item
                })
                .collect();
                self.list(at, element, c::Expression::List(items))
            }
            Parenthesized(inner) => self.expression(inner, env, context),
            Comprehension(comprehension) => {
                let mut env = env.clone();
                let each = self.each(&comprehension.each, &mut env, context);
                let select = if let Some(select) = &comprehension.select {
                    self.expression(select, &env, Context::Filter)
                } else {
                    self.name(&comprehension.each.name, &env)
                };
                self.list(
                    at,
                    select.value,
                    c::Expression::Comprehension(Box::new(each), Box::new(select)),
                )
            }
            Not { operators, operand } => self.negated(operators, operand, env, context),
            Presence { op, operand } => self.presence(op, operand, env, context),
            Compare { left, op, right } => self.comparison(left, op, right, env, context),
            IsKind {
                value,
                kind,
                article,
            } => self.kind_test(value, kind, article.at, env, context),
            And(junction) => self.junction(junction, true, env, context),
            Or(junction) => self.junction(junction, false, env, context),
        }
    }

    pub(super) fn row_expression(&mut self, expr: &w::Expr, env: &Env) -> c::Expr {
        match &expr.value {
            w::Expression::Call(call) => {
                self.call_expr(call, expr.at, env, Context::Fact, CallUse::Row)
            }
            w::Expression::Parenthesized(expr) => self.row_expression(expr, env),
            _ => self.expression(expr, env, Context::Fact),
        }
    }

    pub(super) fn expr(&self, at: Position, value: c::Value, form: c::Expression) -> c::Expr {
        c::Expr {
            site: self.site(at),
            value,
            form,
        }
    }

    pub(super) fn invalid(&self, at: Position) -> c::Expr {
        self.expr(
            at,
            c::Value::present(Types::INVALID),
            c::Expression::Literal(c::Literal::None),
        )
    }

    fn literal(&mut self, literal: &w::Literal, at: Position) -> c::Expr {
        let (literal, ty) = match literal {
            w::Literal::Text(text) => (
                c::Literal::Text(text.clone()),
                self.scalar_literal(at, c::Scalar::Text),
            ),
            w::Literal::Number(number) => {
                let ty = self.scalar_literal(at, c::Scalar::Number);
                if self.types.get(ty) == Some(&c::Type::Scalar(c::Scalar::Number))
                    && number.parse::<usize>().is_err()
                {
                    self.error(Kind::NumberOutOfRange, at);
                }
                (c::Literal::Number(number.clone()), ty)
            }
            w::Literal::Flag(flag) => (
                c::Literal::Flag(*flag),
                self.scalar_literal(at, c::Scalar::Flag),
            ),
            w::Literal::Classification(name) => {
                let choices = self.catalog.classifications(&name.value);
                if choices.is_empty() {
                    self.error(Kind::ClassificationValue, at);
                }
                let ty = if choices.is_empty() {
                    Types::INVALID
                } else {
                    self.literal_type(at, LiteralType::Classification(name.value.clone(), choices))
                };
                (c::Literal::Classification(name.value.clone()), ty)
            }
            w::Literal::None => (c::Literal::None, self.types.variable()),
        };
        self.expr(
            at,
            c::Value::present(ty).maybe(literal == c::Literal::None),
            c::Expression::Literal(literal),
        )
    }

    pub(super) fn scalar_literal(&mut self, at: Position, scalar: c::Scalar) -> c::TypeId {
        let literal = LiteralType::Scalar(scalar);
        let ty = self.literal_type(at, literal.clone());
        if self.types.get(ty).is_some_and(|ty| !literal.accepts(ty)) {
            self.error(Kind::TypeMismatch, at);
        }
        ty
    }

    pub(super) fn require_scalar(&mut self, expr: &c::Expr, scalar: c::Scalar, kind: Kind) {
        let expected = self.types.literal(LiteralType::Scalar(scalar));
        self.compatible(expr.value.ty, expected, Match::Same, kind, expr.site.at);
    }

    fn literal_type(&mut self, at: Position, literal: LiteralType) -> c::TypeId {
        let site = self.site(at);
        *self
            .literal_types
            .entry(site)
            .or_insert_with(|| self.types.literal(literal))
    }

    pub(super) fn name(&mut self, name: &w::Name, env: &Env) -> c::Expr {
        if let Some(local) = env.find(&name.value) {
            let sites: Vec<_> = env
                .unbound
                .iter()
                .filter(|(id, _)| *id == local.id)
                .map(|(_, site)| *site)
                .collect();
            for site in &sites {
                self.error(Kind::IgnoredOutput, site.at);
            }
            if !sites.is_empty() {
                return self.invalid(name.at);
            }
            let expr = self.expr(name.at, local.value, c::Expression::Binding(local.id));
            return self.refined(expr, env);
        }
        if let Some(&id) = self.globals.get(&name.value)
            && let super::Header::Constant(_, value) = self.headers[id.0].form
        {
            return self.expr(name.at, value, c::Expression::Constant(id));
        }
        self.error(Kind::UnknownName, name.at);
        self.invalid(name.at)
    }

    pub(super) fn project(&mut self, row: c::Expr, field: &w::Name, env: &Env) -> c::Expr {
        let value = self.field_value(row.value, field);
        let (row, mut path) = match row.form {
            c::Expression::Fields { row, path } => (row, path),
            _ => (Box::new(row), Vec::new()),
        };
        path.push(c::Field {
            name: field.value.clone(),
            value,
        });
        let expr = self.expr(field.at, value, c::Expression::Fields { row, path });
        let mut expr = self.refined(expr, env);
        if let c::Expression::Fields { path, .. } = &mut expr.form
            && let Some(field) = path.last_mut()
        {
            field.value = expr.value;
        }
        expr
    }

    pub(super) fn field_value(&mut self, row: c::Value, field: &w::Name) -> c::Value {
        match self.types.get(row.ty) {
            Some(c::Type::Row { fields, .. }) => {
                if let Some(found) = fields.iter().find(|f| f.name == field.value) {
                    return found.value.maybe(found.value.missing() || row.missing());
                }
            }
            None if self.types.invalid(row.ty) => return c::Value::present(Types::INVALID),
            None => return c::Value::present(self.types.variable()).maybe(row.missing()),
            _ => {}
        }
        self.error(Kind::UnknownField, field.at);
        c::Value::present(Types::INVALID)
    }

    fn refined(&mut self, mut expr: c::Expr, env: &Env) -> c::Expr {
        if env.present(&expr) {
            expr.value = expr.value.maybe(false);
        }
        if let Some(c::Type::Identity(kinds)) = self.types.get(expr.value.ty) {
            let mut narrowed = kinds.clone();
            env.kinds(&expr, &mut narrowed);
            if !narrowed.is_empty() && &narrowed != kinds {
                expr.value.ty = self.types.known(c::Type::Identity(narrowed));
            }
        } else if self.types.unresolved(expr.value.ty)
            && let Some(kind) = env.known_kind(&expr)
        {
            expr.value.ty = self.types.known(c::Type::Identity(vec![kind.clone()]));
        }
        expr
    }

    fn list(&mut self, at: Position, element: c::Value, form: c::Expression) -> c::Expr {
        let ty = self.types.known(c::Type::List {
            element,
            order: c::ListOrder::Rows,
        });
        self.expr(at, c::Value::present(ty), form)
    }

    pub(super) fn element(&mut self, list: c::Value, at: Position) -> c::Value {
        match self.types.get(list.ty) {
            Some(c::Type::List { element, .. }) => *element,
            None if self.types.invalid(list.ty) => c::Value::present(Types::INVALID),
            None => {
                let element = c::Value::present(self.types.variable());
                let ty = self.types.known(c::Type::List {
                    element,
                    order: c::ListOrder::Rows,
                });
                if self.compatible(list.ty, ty, Match::Same, Kind::ExpectedList, at) {
                    element
                } else {
                    c::Value::present(Types::INVALID)
                }
            }
            _ => {
                self.error(Kind::ExpectedList, at);
                c::Value::present(Types::INVALID)
            }
        }
    }

    pub(super) fn each(&mut self, each: &w::Each, env: &mut Env, context: Context) -> c::Each {
        let list = self.expression(&each.list, env, context);
        let element = self.element(list.value, list.site.at);
        let local = self.local(env, &each.name, element);
        let filter = each.filter.as_ref().map(|filter| {
            let test = self.condition(filter, env, Context::Filter);
            env.branch(&test, true);
            test
        });
        c::Each {
            local,
            list,
            filter,
        }
    }

    pub(super) fn action_row(&self, ty: c::TypeId) -> bool {
        match self.types.get(ty) {
            Some(c::Type::Row { fields, source }) => {
                *source == c::RowSource::Action
                    || fields.iter().any(|f| self.action_row(f.value.ty))
            }
            Some(c::Type::List { element, .. }) => self.action_row(element.ty),
            _ => false,
        }
    }
}
