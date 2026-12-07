use super::{Node, Rule};
use crate::written::*;

impl Node<'_> {
    pub(crate) fn fact(self, fallback: Option<Self>) -> Option<Fact> {
        let at = self.at();
        let value = match self.rule() {
            Rule::naming => FactForm::Name(self.naming(fallback)?),
            Rule::each => FactForm::Each(self.each()?),
            Rule::include => {
                let mut parts = self.children().peekable();
                let mut fields = Vec::new();
                while parts.peek().is_some_and(|part| part.rule() == Rule::lower) {
                    fields.push(parts.next()?.name());
                }
                let row = parts.next()?.expr()?;
                FactForm::Include {
                    fields,
                    row,
                    otherwise: fallback.and_then(Self::otherwise),
                }
            }
            _ => FactForm::Condition(self.expr()?),
        };
        Some(Located { at, value })
    }

    pub(crate) fn step(self) -> Option<StepAction> {
        Some(match self.rule() {
            Rule::call => StepAction::Call(self.call()?),
            Rule::binding => StepAction::Name(self.binding()?),
            Rule::check => {
                let mut parts = self.children();
                StepAction::Check {
                    condition: parts.next()?.expr()?,
                    otherwise: parts.next()?.first()?.name(),
                }
            }
            Rule::if_block => StepAction::If {
                branches: Vec::new(),
                else_: None,
            },
            Rule::for_each => {
                let mut parts = self.children();
                let mut each = parts.next()?.each()?;
                if let Some(filter) = parts.next() {
                    each.filter = Some(filter.first()?.expr()?);
                }
                StepAction::ForEach {
                    each,
                    body: Vec::new(),
                }
            }
            Rule::answer => StepAction::Answer(self.first()?.answer()?),
            Rule::fail => StepAction::Fail(self.first()?.name()),
            Rule::commit_error => StepAction::CommitError(self.first()?.name()),
            _ => return None,
        })
    }

    pub(crate) fn test(self) -> Option<Test> {
        let test = self.first()?;
        if test.rule() == Rule::lookup_test {
            let mut parts = test.children();
            let name = parts.next()?.name();
            let value = parts.next()?.expr()?;
            let filter = if let Some(filter) = parts.next() {
                Some(filter.first()?.expr()?)
            } else {
                None
            };
            Some(Test::Lookup {
                name,
                value,
                filter,
            })
        } else {
            Some(Test::Condition(test.expr()?))
        }
    }

    pub(crate) fn handler(self) -> Option<Handler> {
        let at = self.at();
        let mut parts = self.children();
        let code = parts.next()?.name();
        let action = parts.next()?;
        let action = Located {
            at: action.at(),
            value: match action.rule() {
                Rule::ignore => HandlerAction::Ignore,
                Rule::fail => HandlerAction::Fail(action.first()?.name()),
                Rule::commit_error => HandlerAction::CommitError(action.first()?.name()),
                Rule::binding => HandlerAction::Name(action.binding()?),
                _ => return None,
            },
        };
        Some(Located {
            at,
            value: HandlerForm { code, action },
        })
    }

    fn binding(self) -> Option<Binding> {
        let mut parts = self.children();
        parts.next()?.naming(parts.next())
    }

    fn naming(self, fallback: Option<Self>) -> Option<Binding> {
        let mut parts = self.children();
        let pattern = parts.next()?;
        let pattern = if pattern.rule() == Rule::row_pattern {
            let at = pattern.at();
            let value = pattern.children().map(|part| part.name()).collect();
            Pattern::Row(Located { at, value })
        } else {
            Pattern::Name(pattern.name())
        };
        let value = parts.next()?.expr()?;
        let otherwise = fallback.and_then(Self::otherwise);
        Some(Binding {
            pattern,
            value,
            otherwise,
        })
    }

    fn otherwise(self) -> Option<Located<Otherwise>> {
        let at = self.at();
        let value = if self.rule() == Rule::otherwise_none {
            Otherwise::None
        } else {
            Otherwise::Error(self.first()?.name())
        };
        Some(Located { at, value })
    }

    fn answer(self) -> Option<Answer> {
        if self.rule() == Rule::call {
            Some(Answer::Call(self.call()?))
        } else {
            let fields = self
                .children()
                .map(|field| {
                    let field = field.argument()?;
                    match field.value {
                        ArgumentForm::Labelled { name, value } => Some(AnswerField {
                            name,
                            value: Some(value),
                        }),
                        ArgumentForm::Shorthand { name, fields } => {
                            if let Some(last) = fields.last().cloned() {
                                Some(AnswerField {
                                    name: last,
                                    value: Some(Located {
                                        at: field.at,
                                        value: Expression::Fields {
                                            row: Box::new(Located {
                                                at: name.at,
                                                value: Expression::Name(name),
                                            }),
                                            fields,
                                        },
                                    }),
                                })
                            } else {
                                Some(AnswerField { name, value: None })
                            }
                        }
                        ArgumentForm::Unlabelled(_) => None,
                    }
                })
                .collect::<Option<_>>()?;
            Some(Answer::Fields(fields))
        }
    }
}
