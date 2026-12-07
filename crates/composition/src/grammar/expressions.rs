use super::{Node, Rule};
use crate::written::*;

impl Node<'_> {
    pub(super) fn expr(self) -> Option<Expr> {
        let at = self.at();
        let value = match self.rule() {
            Rule::disjunction | Rule::conjunction => return self.junction(),
            Rule::comparison => return self.comparison(),
            Rule::postfix => {
                let mut parts = self.children();
                let row = parts.next()?.expr()?;
                let fields: Vec<_> = parts.map(|field| field.name()).collect();
                if fields.is_empty() {
                    return Some(row);
                }
                Expression::Fields {
                    row: Box::new(row),
                    fields,
                }
            }
            Rule::parenthesized => {
                let inner = self.first()?.expr()?;
                if matches!(inner.value, Expression::Comprehension(_)) {
                    return Some(Located {
                        at,
                        value: inner.value,
                    });
                }
                Expression::Parenthesized(Box::new(inner))
            }
            Rule::list | Rule::constant_list => {
                Expression::List(self.children().map(Self::expr).collect::<Option<_>>()?)
            }
            Rule::direct_comprehension => return self.first()?.expr(),
            Rule::comprehension => Expression::Comprehension(Box::new(self.comprehension()?)),
            Rule::negated => {
                let mut parts = self.children().peekable();
                let mut operators = Vec::new();
                while parts.peek().is_some_and(|part| part.rule() == Rule::not_op) {
                    operators.push(parts.next()?.at());
                }
                Expression::Not {
                    operators,
                    operand: Box::new(parts.next()?.expr()?),
                }
            }
            Rule::presence_test => {
                let mut parts = self.children();
                let operator = parts.next()?;
                let op = operator.locate(if operator.rule() == Rule::exists_op {
                    PresenceTest::Exists
                } else {
                    PresenceTest::No
                });
                Expression::Presence {
                    op,
                    operand: Box::new(parts.next()?.expr()?),
                }
            }
            Rule::call => Expression::Call(self.call()?),
            Rule::qualified_name => Expression::ConceptMember(self.qualified()?),
            Rule::lower => Expression::Name(self.name()),
            Rule::now => Expression::Now,
            Rule::text => Expression::Literal(Literal::Text(self.quoted().value)),
            Rule::number => Expression::Literal(Literal::Number(self.text().to_owned())),
            Rule::flag => Expression::Literal(Literal::Flag(self.text() == "true")),
            Rule::none => Expression::Literal(Literal::None),
            Rule::upper => Expression::Literal(Literal::Classification(self.name())),
            _ => return None,
        };
        Some(Located { at, value })
    }

    fn junction(self) -> Option<Expr> {
        let rule = self.rule();
        let mut parts = self.children();
        let first = parts.next()?.expr()?;
        let mut rest = Vec::new();
        while let Some(operator) = parts.next() {
            rest.push((operator.at(), parts.next()?.expr()?));
        }
        if rest.is_empty() {
            return Some(first);
        }
        let at = first.at;
        let junction = Junction {
            first: Box::new(first),
            rest,
        };
        let value = if rule == Rule::disjunction {
            Expression::Or(junction)
        } else {
            Expression::And(junction)
        };
        Some(Located { at, value })
    }

    fn comparison(self) -> Option<Expr> {
        let mut parts = self.children();
        let left = parts.next()?.expr()?;
        let Some(operator) = parts.next() else {
            return Some(left);
        };
        let at = left.at;
        let value = if operator.rule() == Rule::kind_test {
            let mut kind = operator.children();
            let article = kind.next()?;
            let article = article.locate(if article.text() == "a" {
                Article::A
            } else {
                Article::An
            });
            Expression::IsKind {
                value: Box::new(left),
                article,
                kind: kind.next()?.type_name()?,
            }
        } else {
            let op = match operator.rule() {
                Rule::is_op => Comparison::Is,
                Rule::is_not => Comparison::IsNot,
                Rule::in_op => Comparison::In,
                Rule::ordered_op => match operator.text().trim() {
                    "<" => Comparison::Less,
                    "<=" => Comparison::LessOrEqual,
                    ">" => Comparison::Greater,
                    ">=" => Comparison::GreaterOrEqual,
                    _ => return None,
                },
                _ => return None,
            };
            Expression::Compare {
                left: Box::new(left),
                op: operator.locate(op),
                right: Box::new(parts.next()?.expr()?),
            }
        };
        Some(Located { at, value })
    }

    fn comprehension(self) -> Option<Comprehension> {
        let mut parts = self.children().peekable();
        let mut each = parts.next()?.each()?;
        if parts.peek().is_some_and(|part| part.rule() == Rule::filter) {
            each.filter = Some(parts.next()?.first()?.expr()?);
        }
        let select = if let Some(node) = parts.next() {
            Some(node.expr()?)
        } else {
            None
        };
        Some(Comprehension { each, select })
    }

    pub(super) fn each(self) -> Option<Each> {
        let mut parts = self.children();
        let name = parts.next()?.name();
        let list = parts.next()?.expr()?;
        Some(Each {
            name,
            list,
            filter: None,
        })
    }

    pub(super) fn call(self) -> Option<Call> {
        let mut parts = self.children();
        let target = parts.next()?;
        let target = if target.rule() == Rule::qualified_call {
            CallTarget::Concept(target.qualified()?)
        } else {
            CallTarget::Local(target.name())
        };
        let arguments = parts.next()?;
        let arguments = if arguments.rule() == Rule::direct_comprehension {
            let at = arguments.at();
            vec![Located {
                at,
                value: ArgumentForm::Unlabelled(arguments.expr()?),
            }]
        } else {
            arguments
                .children()
                .map(Self::argument)
                .collect::<Option<_>>()?
        };
        Some(Call { target, arguments })
    }

    pub(super) fn argument(self) -> Option<Argument> {
        let at = self.at();
        let rule = self.rule();
        let mut parts = self.children();
        let first = parts.next()?;
        let value = match rule {
            Rule::labelled => ArgumentForm::Labelled {
                name: first.name(),
                value: parts.next()?.expr()?,
            },
            Rule::shorthand => ArgumentForm::Shorthand {
                name: first.name(),
                fields: parts.map(|field| field.name()).collect(),
            },
            Rule::unlabelled => ArgumentForm::Unlabelled(first.expr()?),
            _ => return None,
        };
        Some(Located { at, value })
    }

    pub(super) fn qualified(self) -> Option<QualifiedName> {
        let mut parts = self.children();
        Some(QualifiedName {
            concept: parts.next()?.name(),
            item: parts.next()?.name(),
        })
    }
}
