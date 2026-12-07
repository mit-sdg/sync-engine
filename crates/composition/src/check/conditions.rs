use super::{Checker, Context, Env, Match, Types};
use crate::{Kind, Position, checked as c, written as w};

impl Checker<'_> {
    pub(super) fn condition(&mut self, expr: &w::Expr, env: &Env, context: Context) -> c::Expr {
        let start = self.events.len();
        let checked = self.expression(expr, env, context);
        self.require_condition(&checked);
        let site = self.site(expr.at);
        for event in &mut self.events[start..] {
            event.condition(site);
        }
        checked
    }

    fn require_condition(&mut self, expr: &c::Expr) {
        let boolean = self.types.builtin("Boolean");
        self.compatible(
            expr.value.ty,
            boolean,
            Match::Same,
            Kind::ExpectedCondition,
            expr.site.at,
        );
    }

    fn boolean(&mut self, at: Position, missing: bool, form: c::Expression) -> c::Expr {
        let ty = self.types.builtin("Boolean");
        self.expr(at, c::Value::present(ty).maybe(missing), form)
    }

    pub(super) fn negated(
        &mut self,
        positions: &[Position],
        operand: &w::Expr,
        env: &Env,
        context: Context,
    ) -> c::Expr {
        let operand = self.expression(operand, env, context);
        self.require_condition(&operand);
        if operand.value.missing()
            && let Some(&at) = positions.last()
        {
            self.error(Kind::MissingComparison, at);
        }
        let at = positions.first().copied().unwrap_or(operand.site.at);
        self.boolean(
            at,
            false,
            c::Expression::Not {
                count: positions.len(),
                operand: Box::new(operand),
            },
        )
    }

    pub(super) fn presence(
        &mut self,
        op: &w::Located<w::PresenceTest>,
        operand: &w::Expr,
        env: &Env,
        context: Context,
    ) -> c::Expr {
        let operand = self.expression(operand, env, context);
        let total_call = matches!(&operand.form, c::Expression::Call(call)
            if matches!(call.target, c::Target::View(_) | c::Target::Query(_))
                && matches!(call.signature.result, c::ResultShape::Predicate | c::ResultShape::Row { count: c::RowCount::One, .. })
                && call.skip_on_missing.is_empty());
        if !self.types.invalid(operand.value.ty)
            && (total_call
                || !operand.value.missing()
                    && !matches!(self.types.get(operand.value.ty), Some(c::Type::List { .. })))
        {
            self.error(Kind::PresenceTest, op.at);
        }
        let op_kind = match op.value {
            w::PresenceTest::Exists => c::PresenceTest::Exists,
            w::PresenceTest::No => c::PresenceTest::No,
        };
        self.boolean(
            op.at,
            false,
            c::Expression::Presence(op_kind, Box::new(operand)),
        )
    }

    pub(super) fn comparison(
        &mut self,
        left: &w::Expr,
        op: &w::Located<w::Comparison>,
        right: &w::Expr,
        env: &Env,
        context: Context,
    ) -> c::Expr {
        use w::Comparison as Op;
        let start = self.events.len();
        let left = self.expression(left, env, context);
        if op.value == Op::In
            && let w::Expression::ConceptMember(name) = ungroup(right)
        {
            return self.membership(left, name, op.at);
        }
        let mut right_env = env.clone();
        if self.events[start..].iter().any(super::Event::action) {
            right_env.action();
        }
        let right = self.expression(right, &right_env, context);
        let missing = left.value.missing() || right.value.missing();
        let ordered = matches!(
            op.value,
            Op::Less | Op::LessOrEqual | Op::Greater | Op::GreaterOrEqual
        );
        if matches!(op.value, Op::Is | Op::IsNot) && (is_none(&left) || is_none(&right)) {
            self.error(Kind::CompareNone, op.at);
        } else if missing && (op.value == Op::IsNot || ordered) {
            self.error(Kind::MissingComparison, op.at);
        } else {
            let expected = if op.value == Op::In {
                self.element(right.value, right.site.at).ty
            } else {
                right.value.ty
            };
            if self.compatible(
                left.value.ty,
                expected,
                Match::Compare,
                Kind::TypeMismatch,
                op.at,
            ) && ordered
            {
                self.order(left.value, op.at);
            }
        }
        let comparison = match op.value {
            Op::Is => c::Comparison::Is,
            Op::IsNot => c::Comparison::IsNot,
            Op::Less => c::Comparison::Less,
            Op::LessOrEqual => c::Comparison::LessOrEqual,
            Op::Greater => c::Comparison::Greater,
            Op::GreaterOrEqual => c::Comparison::GreaterOrEqual,
            Op::In => c::Comparison::In,
        };
        self.boolean(
            op.at,
            missing,
            c::Expression::Compare(comparison, Box::new(left), Box::new(right)),
        )
    }

    fn membership(&mut self, left: c::Expr, set: &w::QualifiedName, at: Position) -> c::Expr {
        let instance = &set.concept.value;
        if !self.catalog.has_instance(instance) {
            self.error(Kind::UnknownInstance, set.concept.at);
            return self.invalid(at);
        }
        let Some(identity) = self.catalog.owned_set(instance, &set.item.value) else {
            self.error(Kind::UnknownOwnedSet, set.item.at);
            return self.invalid(at);
        };
        let expected = self.types.known(c::Type::Identity(vec![identity.clone()]));
        self.compatible(left.value.ty, expected, Match::Pass, Kind::TypeMismatch, at);
        self.boolean(
            at,
            left.value.missing(),
            c::Expression::Member(Box::new(left), identity),
        )
    }

    pub(super) fn kind_test(
        &mut self,
        value: &w::Expr,
        name: &w::TypeName,
        at: Position,
        env: &Env,
        context: Context,
    ) -> c::Expr {
        let value = self.expression(value, env, context);
        let tested = self.named_type(name, at);
        if self.types.invalid(tested) || self.types.invalid(value.value.ty) {
            return self.invalid(at);
        }
        let Some(c::Type::Identity(kinds)) = self.types.get(tested) else {
            self.error(Kind::KindTest, at);
            return self.invalid(at);
        };
        let [kind] = kinds.as_slice() else {
            self.error(Kind::KindTest, at);
            return self.invalid(at);
        };
        if let Some(ty) = self.types.get(value.value.ty)
            && !matches!(ty, c::Type::Identity(allowed) if allowed.contains(kind))
        {
            self.error(Kind::KindTest, at);
            return self.invalid(at);
        }
        self.boolean(
            at,
            value.value.missing(),
            c::Expression::IsKind(Box::new(value), kind.clone()),
        )
    }

    pub(super) fn junction(
        &mut self,
        junction: &w::Junction,
        and: bool,
        env: &Env,
        context: Context,
    ) -> c::Expr {
        let mut env = env.clone();
        let mut missing = false;
        let operands = std::iter::once(junction.first.as_ref())
            .chain(junction.rest.iter().map(|(_, operand)| operand))
            .map(|operand| {
                let start = self.events.len();
                let operand = self.expression(operand, &env, context);
                if self.events[start..].iter().any(super::Event::action) {
                    env.action();
                }
                self.require_condition(&operand);
                missing |= operand.value.missing();
                env.branch(&operand, and);
                operand
            })
            .collect();
        self.boolean(
            junction.first.at,
            missing,
            if and {
                c::Expression::And(operands)
            } else {
                c::Expression::Or(operands)
            },
        )
    }

    pub(super) fn order(&mut self, value: c::Value, at: Position) {
        match self.types.get(value.ty) {
            Some(c::Type::Value(_)) | None if !self.types.invalid(value.ty) => {
                self.ordering.push(c::Ordering {
                    site: self.site(at),
                    ty: value.ty,
                });
            }
            Some(_) => self.error(Kind::UnorderedType, at),
            _ => {}
        }
    }
}

fn ungroup(expr: &w::Expr) -> &w::Expression {
    match &expr.value {
        w::Expression::Parenthesized(expr) => ungroup(expr),
        value => value,
    }
}

fn is_none(expr: &c::Expr) -> bool {
    matches!(expr.form, c::Expression::Literal(c::Literal::None)) && expr.value.ty != Types::INVALID
}
