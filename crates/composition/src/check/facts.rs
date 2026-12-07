use super::{Checker, Context, Env, Types};
use crate::{Kind, Position, checked as c, written as w};

impl Checker<'_> {
    pub(super) fn fact(
        &mut self,
        fact: &w::FactForm,
        at: Position,
        env: &mut Env,
        fields: &[c::Field],
        total: bool,
    ) -> c::Fact {
        let form = match fact {
            w::FactForm::Name(binding) => {
                let value = self.expression(&binding.value, env, Context::Fact);
                let pattern = self.pattern(&binding.pattern, value.value);
                c::FactForm::Bind(self.fact_bind(
                    value,
                    pattern,
                    binding.otherwise.as_ref(),
                    env,
                    fields,
                    total,
                ))
            }
            w::FactForm::Include {
                fields: names,
                row,
                otherwise,
            } => {
                let value = self.row_expression(row, env);
                let pattern = names
                    .iter()
                    .map(|name| {
                        (
                            name,
                            Some(name.value.clone()),
                            self.field_value(value.value, name),
                        )
                    })
                    .collect();
                c::FactForm::Bind(self.fact_bind(
                    value,
                    pattern,
                    otherwise.as_ref(),
                    env,
                    fields,
                    total,
                ))
            }
            w::FactForm::Each(each) => {
                if total {
                    self.error(Kind::TotalView, at);
                }
                c::FactForm::Each(Box::new(self.each(each, env, Context::Fact)))
            }
            w::FactForm::Condition(condition) => {
                if total {
                    self.error(Kind::TotalView, at);
                }
                let expr = self.condition(condition, env, Context::Fact);
                env.branch(&expr, true);
                c::FactForm::Condition(expr)
            }
        };
        c::Fact {
            site: self.site(at),
            form,
        }
    }

    fn fact_bind(
        &mut self,
        value: c::Expr,
        pattern: Pattern<'_>,
        otherwise: Option<&w::Located<w::Otherwise>>,
        env: &mut Env,
        fields: &[c::Field],
        total: bool,
    ) -> c::Bind {
        let mut drops_row = false;
        if let Some(otherwise) = otherwise
            && !value.value.missing()
            && !pattern.iter().any(|(_, _, value)| value.missing())
            && !self.types.invalid(value.value.ty)
        {
            self.error(Kind::UnexpectedOtherwise, otherwise.at);
        }
        let pattern = pattern
            .into_iter()
            .map(|(name, field, value)| {
                let keep = otherwise.is_some()
                    || fields
                        .iter()
                        .any(|f| f.name == name.value && f.value.missing());
                let missing = if value.missing() && !keep {
                    drops_row = true;
                    c::Missing::SkipCase
                } else {
                    c::Missing::Keep
                };
                let local = self.local(env, name, value.maybe(value.missing() && keep));
                c::Projection {
                    field,
                    local,
                    missing,
                }
            })
            .collect();
        if total && drops_row {
            self.error(Kind::TotalView, value.site.at);
        }
        c::Bind {
            value,
            pattern,
            missing: c::Missing::Keep,
        }
    }

    pub(super) fn pattern<'p>(&mut self, pattern: &'p w::Pattern, row: c::Value) -> Pattern<'p> {
        match pattern {
            w::Pattern::Name(name) => vec![(name, None, row)],
            w::Pattern::Row(pattern) => {
                let ty = self.types.get(row.ty);
                match ty {
                    Some(c::Type::Row { fields, .. }) if fields.len() == pattern.value.len() => {
                        pattern
                            .value
                            .iter()
                            .zip(fields)
                            .map(|(name, field)| {
                                (
                                    name,
                                    Some(field.name.clone()),
                                    field.value.maybe(row.missing() || field.value.missing()),
                                )
                            })
                            .collect()
                    }
                    _ => {
                        let missing_type = ty.is_none() && !self.types.invalid(row.ty);
                        if ty.is_some() {
                            self.error(Kind::RowPattern, pattern.at);
                        }
                        pattern
                            .value
                            .iter()
                            .map(|name| {
                                let ty = if missing_type {
                                    self.types.variable()
                                } else {
                                    Types::INVALID
                                };
                                (name, Some(name.value.clone()), c::Value::present(ty))
                            })
                            .collect()
                    }
                }
            }
        }
    }
}

pub(super) type Pattern<'a> = Vec<(&'a w::Name, Option<String>, c::Value)>;
