use super::{Node, Rule};
use crate::written::*;

impl Node<'_> {
    pub(crate) fn declaration(self) -> Option<Form> {
        let rule = self.rule();
        let mut parts = self.children();
        let name = parts.next()?.name();
        Some(match rule {
            Rule::reaction => Form::Reaction(Reaction {
                name,
                trigger: None,
                where_: Vec::new(),
                then: Vec::new(),
            }),
            Rule::request => {
                let mut inputs = Vec::new();
                let mut address = None;
                for part in parts {
                    if part.rule() == Rule::address {
                        address = Some(part.first()?.quoted());
                    } else {
                        inputs.push(part.input()?);
                    }
                }
                Form::Request(Request {
                    name,
                    inputs,
                    address,
                    steps: Vec::new(),
                })
            }
            Rule::view => {
                let inputs = parts.next()?.parameters()?;
                let output = if let Some(row) = parts.next() {
                    Some(row.row()?)
                } else {
                    None
                };
                Form::View(View {
                    name,
                    inputs,
                    output,
                    body: ViewBody::Facts(Vec::new()),
                })
            }
            Rule::computation => Form::Computation(Computation {
                name,
                inputs: parts.next()?.parameters()?,
                output: parts.next()?.row()?,
            }),
            Rule::constant => Form::Constant(Constant {
                name,
                value: parts.next()?.expr()?,
            }),
            _ => return None,
        })
    }

    pub(crate) fn trigger(self, section: Rule) -> Option<Located<Trigger>> {
        let at = self.at();
        let value = if self.rule() == Rule::started {
            Trigger::Started
        } else {
            let triggers = self
                .children()
                .filter(|node| node.rule() == Rule::trigger)
                .map(Self::action_trigger)
                .collect::<Option<_>>()?;
            if section == Rule::after_section {
                Trigger::After(triggers)
            } else {
                Trigger::When(triggers)
            }
        };
        Some(Located { at, value })
    }

    fn action_trigger(self) -> Option<ActionTrigger> {
        let mut parts = self.children();
        let action = parts.next()?.qualified()?;
        let inputs = parts.next()?.part_bindings()?;
        let outputs = if let Some(output) = parts.next() {
            let at = output.at();
            Some(Located {
                at,
                value: output.part_bindings()?,
            })
        } else {
            None
        };
        Some(ActionTrigger {
            action,
            inputs,
            outputs,
        })
    }

    fn part_bindings(self) -> Option<Vec<PartBinding>> {
        self.children()
            .map(|part| {
                let mut parts = part.children();
                Some(PartBinding {
                    part: parts.next()?.name(),
                    local: parts.next().map(|node| node.name()),
                })
            })
            .collect()
    }

    fn input(self) -> Option<Input> {
        let mut parts = self.children();
        let parameter = parts.next()?.parameter()?;
        let mut default = None;
        let mut local = None;
        for part in parts {
            if part.rule() == Rule::lower {
                local = Some(part.name());
            } else {
                default = Some(part.expr()?);
            }
        }
        Some(Input {
            parameter,
            default,
            local,
        })
    }

    fn parameters(self) -> Option<Vec<Parameter>> {
        self.children().map(Self::parameter).collect()
    }

    fn parameter(self) -> Option<Parameter> {
        let mut parts = self.children();
        let first = parts.next()?;
        let (presence, name) = if first.rule() == Rule::optional {
            (Presence::Optional, parts.next()?.name())
        } else {
            (Presence::Required, first.name())
        };
        let kind = if let Some(kind) = parts.next() {
            Some(kind.part_type()?)
        } else {
            None
        };
        Some(Parameter {
            name,
            presence,
            kind,
        })
    }

    fn part_type(self) -> Option<Type> {
        let at = self.at();
        let mut parts = self.children();
        let first = parts.next()?;
        let (collection, name) = if first.rule() == Rule::collection {
            let collection = if first.text() == "set" {
                Collection::Set
            } else {
                Collection::Seq
            };
            (Some(collection), parts.next()?)
        } else {
            (None, first)
        };
        Some(Located {
            at,
            value: TypeForm {
                collection,
                name: name.type_name()?,
            },
        })
    }

    pub(super) fn type_name(self) -> Option<TypeName> {
        if self.rule() == Rule::qualified_name {
            Some(TypeName::Qualified(self.qualified()?))
        } else {
            Some(TypeName::Local(
                self.children().map(|word| word.name()).collect(),
            ))
        }
    }

    fn row(self) -> Option<Row> {
        let at = self.at();
        let count = match self.rule() {
            Rule::many_rows => RowCount::Many,
            Rule::optional_row => RowCount::Optional,
            _ => RowCount::One,
        };
        Some(Row {
            at,
            count,
            fields: self.first()?.parameters()?,
        })
    }

    pub(crate) fn nested(self) -> Option<(Name, Row)> {
        let mut parts = self.children();
        Some((parts.next()?.name(), parts.next()?.row()?))
    }

    pub(crate) fn reads(self) -> Located<Vec<Name>> {
        let at = self.at();
        let value = self.children().map(|concept| concept.name()).collect();
        Located { at, value }
    }

    pub(crate) fn sort_keys(self) -> Option<Vec<SortKey>> {
        self.children()
            .map(|key| {
                let mut parts = key.children();
                Some(SortKey {
                    key: parts.next()?.expr()?,
                    descending: parts.next().map(|node| node.at()),
                })
            })
            .collect()
    }

    pub(crate) fn view_bound(self) -> Option<Expr> {
        self.first()?.expr()
    }
}
