use super::{
    AfterPayload, Atom, Block, BlockKind, Collection, Field, Row, SchemaDescription, Stage,
};
use crate::wire::{Value, json, object_from};
use Value::{Bool, Integer, List, String as Text};

impl SchemaDescription {
    /// Encodes a schema-history entry as JSON.
    pub fn to_json(&self) -> Option<Vec<u8>> {
        let mut output = Vec::new();
        history_object(&self.to_wire(), 0, &mut output)?;
        output.push(b'\n');
        Some(output)
    }

    /// Reads a schema-history entry.
    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        Self::from_wire(&json::decode_exact(bytes, bytes.len())?)
    }

    #[doc(hidden)]
    pub fn to_wire(&self) -> Value {
        encode(self)
    }

    #[doc(hidden)]
    pub fn from_wire(value: &Value) -> Option<Self> {
        decode(value)
    }
}

fn history_object(value: &Value, depth: usize, output: &mut Vec<u8>) -> Option<()> {
    output.push(b'{');
    for (index, (name, value)) in value.as_object().ok()?.iter().enumerate() {
        if index != 0 {
            output.extend(b", ");
        }
        output.extend(json::encode_exact(&Text(name.clone()))?);
        output.extend(b": ");
        match name.as_str() {
            "row" | "pair" => history_object(value, depth, output)?,
            "blocks" | "concepts" | "parameters" | "normalizations" | "after" | "fields"
            | "unique" | "stages" => {
                history_list(name, value.as_list().ok()?, depth, output)?;
            }
            _ => output.extend(json::encode_exact(value)?),
        }
    }
    output.push(b'}');
    Some(())
}

fn history_list(name: &str, values: &[Value], depth: usize, output: &mut Vec<u8>) -> Option<()> {
    output.push(b'[');
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            output.push(b',');
        }
        history_line(depth + 1, output);
        match name {
            "blocks" | "fields" => history_object(value, depth + 1, output)?,
            "stages" => {
                let [label, row] = value.as_list().ok()? else {
                    return None;
                };
                output.push(b'[');
                output.extend(json::encode_exact(label)?);
                output.extend(b", ");
                history_object(row, depth + 1, output)?;
                output.push(b']');
            }
            _ => output.extend(json::encode_exact(value)?),
        }
    }
    if !values.is_empty() {
        history_line(depth, output);
    }
    output.push(b']');
    Some(())
}

fn history_line(depth: usize, output: &mut Vec<u8>) {
    output.push(b'\n');
    output.extend(std::iter::repeat_n(b' ', depth * 2));
}

fn encode(schema: &SchemaDescription) -> Value {
    let mut fields = vec![
        (
            "concepts",
            pairs(&schema.concepts, |value| Text(value.clone())),
        ),
        (
            "normalizations",
            pairs(&schema.normalizations, |value| number(*value)),
        ),
        (
            "parameters",
            pairs(&schema.parameters, |value| {
                list(value, |name| Text(name.clone()))
            }),
        ),
        ("blocks", list(&schema.blocks, block_value)),
    ];
    if !schema.after_payloads.is_empty() {
        fields.push((
            "after",
            list(&schema.after_payloads, |payload| {
                List(vec![
                    Text(payload.reaction.clone()),
                    number(payload.version),
                    pairs(&payload.fields, Clone::clone),
                ])
            }),
        ));
    }
    object_from(fields)
}

fn decode(value: &Value) -> Option<SchemaDescription> {
    Some(SchemaDescription {
        concepts: read_pairs(field(value, "concepts")?, |value| Some(text(value)?.into()))?,
        normalizations: read_pairs(field(value, "normalizations")?, unsigned)?,
        parameters: read_pairs(field(value, "parameters")?, strings)?,
        blocks: read_list(field(value, "blocks")?, block)?,
        after_payloads: match field(value, "after") {
            Some(payloads) => read_list(payloads, |value| {
                let [reaction, version, fields] = value.as_list().ok()? else {
                    return None;
                };
                Some(AfterPayload {
                    reaction: text(reaction)?.into(),
                    version: unsigned(version)?,
                    fields: read_pairs(fields, |value| Some(value.clone()))?,
                })
            })?,
            None => vec![],
        },
    })
}

fn pairs<T>(items: &[(String, T)], encode: impl Fn(&T) -> Value) -> Value {
    list(items, |(key, value)| {
        List(vec![Text(key.clone()), encode(value)])
    })
}

fn read_pairs<T>(items: &Value, decode: impl Fn(&Value) -> Option<T>) -> Option<Vec<(String, T)>> {
    read_list(items, |entry| {
        let [key, value] = entry.as_list().ok()? else {
            return None;
        };
        Some((text(key)?.into(), decode(value)?))
    })
}

fn block_value(block: &Block) -> Value {
    let (kind, shape) = match &block.kind {
        BlockKind::Owned(collection) => ("owned", collection_value(*collection)),
        BlockKind::Parameter {
            collection,
            parameter,
        } => (
            "parameter",
            List(vec![collection_value(*collection), Text(parameter.clone())]),
        ),
        BlockKind::Subset(collection) => ("subset", collection_value(*collection)),
        BlockKind::Singleton { required } => ("singleton", Bool(*required)),
        BlockKind::SingletonSubset { required } => ("singleton-subset", Bool(*required)),
    };
    object_from([
        ("name", Text(block.name.clone())),
        ("kind", List(vec![Text(kind.into()), shape])),
        ("row", row_value(&block.row)),
    ])
}

fn block(value: &Value) -> Option<Block> {
    let [kind, shape] = field(value, "kind")?.as_list().ok()? else {
        return None;
    };
    let kind = match (text(kind)?, shape) {
        ("owned", shape) => BlockKind::Owned(collection(shape)?),
        ("parameter", List(parts)) => {
            let [shape, parameter] = parts.as_slice() else {
                return None;
            };
            BlockKind::Parameter {
                collection: collection(shape)?,
                parameter: text(parameter)?.into(),
            }
        }
        ("subset", shape) => BlockKind::Subset(collection(shape)?),
        ("singleton", Bool(required)) => BlockKind::Singleton {
            required: *required,
        },
        ("singleton-subset", Bool(required)) => BlockKind::SingletonSubset {
            required: *required,
        },
        _ => return None,
    };
    Some(Block {
        name: text(field(value, "name")?)?.into(),
        kind,
        row: row(field(value, "row")?)?,
    })
}

fn collection_value(collection: Collection) -> Value {
    Text(
        match collection {
            Collection::Set => "set",
            Collection::Seq => "seq",
        }
        .into(),
    )
}

fn collection(value: &Value) -> Option<Collection> {
    match text(value)? {
        "set" => Some(Collection::Set),
        "seq" => Some(Collection::Seq),
        _ => None,
    }
}

fn row_value(row: &Row) -> Value {
    object_from([
        ("fields", list(&row.fields, field_value)),
        (
            "unique",
            list(&row.unique, |key| list(key, |name| Text(name.clone()))),
        ),
    ])
}

fn row(value: &Value) -> Option<Row> {
    Some(Row {
        fields: read_list(field(value, "fields")?, read_field)?,
        unique: read_list(field(value, "unique")?, strings)?,
    })
}

fn field_value(field: &Field) -> Value {
    let atom = match &field.atom {
        Atom::Value(name) => vec![Text("value".into()), Text(name.clone())],
        Atom::Identity(name) => vec![Text("identity".into()), Text(name.clone())],
        Atom::Classification { name, values } => vec![
            Text("classification".into()),
            Text(name.clone()),
            list(values, |value| Text(value.clone())),
        ],
    };
    let mut fields = vec![
        ("name", Text(field.name.clone())),
        ("optional", Bool(field.optional)),
        ("atom", List(atom)),
    ];
    if let Some(collection) = field.collection {
        fields.push(("collection", collection_value(collection)));
    }
    if let Some(pair) = &field.pair {
        fields.push(("pair", row_value(pair)));
    }
    if !field.stages.is_empty() {
        fields.push((
            "stages",
            list(&field.stages, |stage| {
                List(vec![Text(stage.name.clone()), row_value(&stage.row)])
            }),
        ));
    }
    object_from(fields)
}

fn read_field(value: &Value) -> Option<Field> {
    let Bool(optional) = field(value, "optional")? else {
        return None;
    };
    let atom = match field(value, "atom")?.as_list().ok()? {
        [kind, name] if text(kind)? == "value" => Atom::Value(text(name)?.into()),
        [kind, name] if text(kind)? == "identity" => Atom::Identity(text(name)?.into()),
        [kind, name, values] if text(kind)? == "classification" => Atom::Classification {
            name: text(name)?.into(),
            values: strings(values)?,
        },
        _ => return None,
    };
    Some(Field {
        name: text(field(value, "name")?)?.into(),
        optional: *optional,
        atom,
        collection: match field(value, "collection") {
            Some(value) => Some(collection(value)?),
            None => None,
        },
        pair: match field(value, "pair") {
            Some(value) => Some(row(value)?),
            None => None,
        },
        stages: match field(value, "stages") {
            Some(value) => read_list(value, |stage| {
                let [name, value] = stage.as_list().ok()? else {
                    return None;
                };
                Some(Stage {
                    name: text(name)?.into(),
                    row: row(value)?,
                })
            })?,
            None => Vec::new(),
        },
    })
}

fn number(value: u64) -> Value {
    Integer(value.into())
}

fn unsigned(value: &Value) -> Option<u64> {
    let Integer(value) = value else {
        return None;
    };
    (*value).try_into().ok()
}

fn text(value: &Value) -> Option<&str> {
    match value {
        Text(text) => Some(text),
        _ => None,
    }
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.field(key).ok().flatten()
}

fn list<T>(items: &[T], encode: impl Fn(&T) -> Value) -> Value {
    List(items.iter().map(encode).collect())
}

fn read_list<T>(value: &Value, decode: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.as_list().ok()?.iter().map(decode).collect()
}

fn strings(value: &Value) -> Option<Vec<String>> {
    read_list(value, |item| Some(text(item)?.into()))
}
