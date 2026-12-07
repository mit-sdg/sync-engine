use std::collections::{HashSet, hash_map::Entry};

use super::{Checker, Header, Types};
use crate::{Kind, Position, checked as c, written as w};

impl Checker<'_> {
    pub(super) fn headers(&mut self, declarations: &[(usize, &w::Declaration)]) {
        let mut addresses = HashSet::new();
        let mut requests = HashSet::new();
        let mut reactions = HashSet::new();
        for (index, &(file, declaration)) in declarations.iter().enumerate() {
            self.file = file;
            let (name, header) = match &declaration.value {
                w::Form::Reaction(reaction) => {
                    if !reactions.insert(&reaction.name.value) {
                        self.error(Kind::DuplicateDeclaration, reaction.name.at);
                    }
                    (&reaction.name, Header::Reaction)
                }
                w::Form::Request(request) => {
                    let address = request.address.as_ref().map_or_else(
                        || request.name.value.clone(),
                        |address| crate::decode_text(&address.value),
                    );
                    let unique_address = addresses.insert(address);
                    if !requests.insert(&request.name.value) {
                        self.error(Kind::DuplicateDeclaration, request.name.at);
                    } else if !unique_address {
                        let at = request
                            .address
                            .as_ref()
                            .map_or(request.name.at, |address| address.at);
                        self.error(Kind::DuplicateAddress, at);
                    }
                    (
                        &request.name,
                        Header::Request(self.fields(request.inputs.iter().map(|i| &i.parameter))),
                    )
                }
                w::Form::View(view) => {
                    let signature = c::Signature {
                        inputs: self.fields(&view.inputs),
                        result: self.result(view.output.as_ref()),
                    };
                    (&view.name, Header::View(signature))
                }
                w::Form::Computation(computation) => {
                    for output in &computation.output.fields {
                        if output.presence == w::Presence::Optional {
                            self.error(Kind::MissingComputationOutput, output.name.at);
                        }
                    }
                    let signature = c::Signature {
                        inputs: self.fields(&computation.inputs),
                        result: self.result(Some(&computation.output)),
                    };
                    (&computation.name, Header::Computation(signature))
                }
                w::Form::Constant(constant) => {
                    let value = c::Value::present(self.types.variable()).maybe(matches!(
                        constant.value.value,
                        w::Expression::Literal(w::Literal::None)
                    ));
                    (&constant.name, Header::Constant(value))
                }
            };
            if !matches!(header, Header::Request(_) | Header::Reaction) {
                match self.globals.entry(name.value.clone()) {
                    Entry::Vacant(slot) => {
                        slot.insert(c::DeclarationId(index));
                    }
                    Entry::Occupied(_) => self.error(Kind::DuplicateDeclaration, name.at),
                }
            }
            self.headers.push(header);
        }
    }

    pub(super) fn result(&mut self, output: Option<&w::Row>) -> c::ResultShape {
        match output {
            None => c::ResultShape::Predicate,
            Some(row) => c::ResultShape::Row {
                count: match row.count {
                    w::RowCount::One => c::RowCount::One,
                    w::RowCount::Optional => c::RowCount::Optional,
                    w::RowCount::Many => c::RowCount::Many,
                },
                fields: self.fields(&row.fields),
            },
        }
    }

    fn fields<'p>(&mut self, fields: impl IntoIterator<Item = &'p w::Parameter>) -> Vec<c::Field> {
        let mut seen = HashSet::new();
        fields
            .into_iter()
            .map(|field| {
                if !seen.insert(&field.name.value) {
                    self.error(Kind::DuplicatePart, field.name.at);
                }
                c::Field {
                    name: field.name.value.clone(),
                    value: c::Value::present(self.annotation(field.kind.as_ref()))
                        .maybe(field.presence == w::Presence::Optional),
                }
            })
            .collect()
    }

    fn annotation(&mut self, annotation: Option<&w::Type>) -> c::TypeId {
        let Some(annotation) = annotation else {
            return self.types.variable();
        };
        let ty = self.named_type(&annotation.value.name, annotation.at);
        if let Some(collection) = annotation.value.collection {
            self.types.known(c::Type::List {
                element: c::Value::present(ty),
                order: match collection {
                    w::Collection::Set => c::ListOrder::Set,
                    w::Collection::Seq => c::ListOrder::Sequence,
                },
            })
        } else {
            ty
        }
    }

    pub(super) fn named_type(&mut self, name: &w::TypeName, at: Position) -> c::TypeId {
        if let w::TypeName::Qualified(q) = name
            && !self.catalog.has_instance(&q.concept.value)
        {
            self.error(Kind::UnknownInstance, q.concept.at);
            return Types::INVALID;
        }
        if let Some(ty) = self.catalog.type_name(name) {
            self.types.known(ty)
        } else {
            self.error(Kind::UnknownType, at);
            Types::INVALID
        }
    }

    pub(super) fn row_value(&mut self, shape: &c::ResultShape, row: RowValue) -> c::Value {
        let c::ResultShape::Row { count, fields } = shape else {
            return c::Value::present(self.types.builtin("Boolean"));
        };
        let source = if row == RowValue::Action {
            c::RowSource::Action
        } else {
            c::RowSource::Fields
        };
        let element = match fields.as_slice() {
            [] if matches!(row, RowValue::Action | RowValue::Expression) => {
                c::Value::present(self.types.known(c::Type::Unit))
            }
            [field] if matches!(row, RowValue::Action | RowValue::Expression) => field.value,
            _ => c::Value::present(self.types.known(c::Type::Row {
                fields: fields.clone(),
                source,
            })),
        };
        if *count == c::RowCount::Many {
            c::Value::present(self.types.known(c::Type::List {
                element,
                order: c::ListOrder::Rows,
            }))
        } else {
            element.maybe(element.missing() || *count == c::RowCount::Optional)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RowValue {
    Action,
    Expression,
    Named,
}
