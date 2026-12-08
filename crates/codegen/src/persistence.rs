//! Generates stored state descriptions and registrations.

use std::{collections::BTreeSet, fmt::Write};

use concept::{
    schema::{SingletonCount, Type},
    written::Collection,
};

use crate::model::{BlockId, BlockKind, Model};

pub(crate) fn render(model: &Model<'_>, out: &mut String) {
    out.push_str(
        "impl State {
        pub fn persist(&self, _store: &mut engine::Store, _instance: &str) {\n",
    );
    for (id, block) in model.blocks.iter().enumerate() {
        if let Some(access) = &block.access {
            let path = path(model, id);
            let method = if matches!(block.kind, BlockKind::SingletonSubset(_)) {
                "persist_subset"
            } else {
                "persist"
            };
            let _ = writeln!(
                out,
                "self.{}.{method}(_store, &format!(\"{{_instance}}.{{}}\", {path:?}));",
                access.method
            );
        }
    }
    let concept = &model.schema.concept;
    let _ = writeln!(
        out,
        "}}
        pub fn describe(schema: &mut engine::persistence::SchemaDescription, instance: &str) {{
            schema.concepts.push((instance.into(), {concept:?}.into()));"
    );
    let stored_values: BTreeSet<_> = model
        .blocks
        .iter()
        .flat_map(|block| &block.fields)
        .filter_map(|field| value_type(&field.ssf.ty))
        .collect();
    for value in model
        .schema
        .value_types
        .iter()
        .filter(|name| stored_values.contains(name.as_str()))
    {
        let ty = crate::names::identifier(value);
        let _ = writeln!(
            out,
            "schema.normalizations.push((format!(\"{{instance}}.{{}}\", {value:?}), <values::{ty} as engine::wire::Wire>::NORMALIZATION_VERSION));"
        );
    }
    for rule in &model.schema.containments {
        let subject = rule.subject.as_deref().map_or_else(
            || model.set(&rule.set),
            |name| model.subset(&rule.set, name),
        );
        let (Some(subject), Some(target)) = (subject, model.subset(&rule.set, &rule.target)) else {
            continue;
        };
        let subject = path(model, subject);
        let target = path(model, target);
        let _ = writeln!(
            out,
            "schema.containments.push((format!(\"{{instance}}.{{}}\", {subject:?}), format!(\"{{instance}}.{{}}\", {target:?})));"
        );
    }
    if model
        .blocks
        .iter()
        .any(|block| !matches!(block.kind, BlockKind::Stage { .. } | BlockKind::Pair { .. }))
    {
        out.push_str("use engine::persistence::{Block, BlockKind, Row");
        let mut items = vec![];
        if model.blocks.iter().any(|b| {
            matches!(
                b.kind,
                BlockKind::ImplicitSet
                    | BlockKind::OwnedSet(_)
                    | BlockKind::ParameterSet(_)
                    | BlockKind::Subset(_)
            )
        }) || model
            .blocks
            .iter()
            .flat_map(|block| &block.fields)
            .any(|field| matches!(field.ssf.ty, Type::Collection { .. }))
        {
            items.push("Collection");
        }
        if model.blocks.iter().any(|b| !b.fields.is_empty()) {
            items.extend(["Atom", "Field"]);
        }
        if !model.stages.is_empty() {
            items.push("Stage");
        }
        for item in items {
            let _ = write!(out, ", {item}");
        }
        out.push_str("};\n");
    }
    for id in 0..model.blocks.len() {
        let Some(kind) = kind(model, id) else {
            continue;
        };
        let path = path(model, id);
        let row = row(model, Some(id));
        let _ = writeln!(
            out,
            "schema.blocks.push(Block {{
            name: format!(\"{{instance}}.{{}}\", {path:?}),
            kind: {kind},
            row: {row},
        }});"
        );
    }
    out.push_str("}\n}\n");
}

fn value_type(ty: &Type) -> Option<&str> {
    match ty {
        Type::Value(name) => Some(name),
        Type::Collection { element, .. } => value_type(element),
        _ => None,
    }
}

fn path(model: &Model<'_>, id: BlockId) -> String {
    let block = &model.blocks[id];
    match block.kind {
        BlockKind::Stage { owner, field, .. } => {
            let field = &model.blocks[owner].fields[field].ssf.name;
            let qualifier = block.qualifier.unwrap_or_default();
            format!("{}.{field}.{qualifier}", path(model, owner))
        }
        BlockKind::Pair { owner, field, .. } => {
            let field = &model.blocks[owner].fields[field].ssf.name;
            format!("{}.{field}", path(model, owner))
        }
        _ => match (block.base, block.qualifier) {
            (Some(base), Some(qualifier)) => {
                format!("{}.{qualifier}", model.blocks[base].declaration)
            }
            _ => block.declaration.clone(),
        },
    }
}

fn kind(model: &Model<'_>, id: BlockId) -> Option<String> {
    let name = |kind, collection| format!("BlockKind::{kind}(Collection::{collection:?})");
    let parameter = |collection| {
        let parameter = crate::model::member(&model.schema.sets[id]);
        format!(
            "BlockKind::Parameter {{ collection: Collection::{collection:?}, parameter: format!(\"{{instance}}.{{}}\", {parameter:?}) }}"
        )
    };
    Some(match model.blocks[id].kind {
        BlockKind::OwnedSet(collection) => name("Owned", collection),
        BlockKind::ImplicitSet => parameter(Collection::Set),
        BlockKind::ParameterSet(collection) => parameter(collection),
        BlockKind::Subset(collection) => name("Subset", collection),
        BlockKind::Singleton(count) => format!(
            "BlockKind::Singleton {{ required: {} }}",
            *count == SingletonCount::Exactly
        ),
        BlockKind::SingletonSubset(count) => format!(
            "BlockKind::SingletonSubset {{ required: {} }}",
            *count == SingletonCount::Exactly
        ),
        BlockKind::Stage { .. } | BlockKind::Pair { .. } => return None,
    })
}

fn row(model: &Model<'_>, id: Option<BlockId>) -> String {
    let mut out = String::from("Row { fields: vec![\n");
    if let Some(id) = id {
        for field in 0..model.blocks[id].fields.len() {
            let _ = writeln!(out, "{},", describe_field(model, id, field));
        }
    }
    out.push_str("], unique: vec![");
    if let Some(id) = id {
        for key in model.blocks[id].uniques {
            out.push_str("vec![");
            for name in &key.fields {
                if let Some((owner, _)) = model.key_field(id, name) {
                    let path = format!("{}.{name}", path(model, owner));
                    let _ = write!(out, "format!(\"{{instance}}.{{}}\", {path:?}),");
                }
            }
            out.push_str("],");
        }
    }
    out.push_str("] }");
    out
}

fn describe_field(model: &Model<'_>, id: BlockId, index: usize) -> String {
    let field = &model.blocks[id].fields[index];
    let name = &field.ssf.name;
    let optional = field.ssf.optional;
    let (atom, collection) = match &field.ssf.ty {
        Type::Collection {
            element,
            collection,
            ..
        } => (&**element, format!("Some(Collection::{collection:?})")),
        atom => (atom, "None".into()),
    };
    let atom = match atom {
        Type::Value(name) => format!("Atom::Value(format!(\"{{instance}}.{{}}\", {name:?}))"),
        Type::Member { set } => format!("Atom::Identity(format!(\"{{instance}}.{{}}\", {set:?}))"),
        Type::SubsetMember { set, qualifier } => {
            format!("Atom::Identity(format!(\"{{instance}}.{{}}.{{}}\", {set:?}, {qualifier:?}))")
        }
        Type::Classification(name) => {
            let mut out = format!(
                "Atom::Classification {{ name: format!(\"{{instance}}.{{}}\", {name:?}), values: vec!["
            );
            if let Some(classification) = model
                .schema
                .classifications
                .iter()
                .find(|kind| kind.name == *name)
            {
                for value in &classification.values {
                    let _ = write!(out, "{value:?}.into(),");
                }
            }
            out.push_str("] }");
            out
        }
        Type::Collection { .. } => String::new(),
    };
    let pair = field.pair.map_or_else(
        || "None".into(),
        |id| format!("Some({})", row(model, Some(id))),
    );
    let mut out = format!(
        "Field {{ name: {name:?}.into(), optional: {optional}, atom: {atom}, collection: {collection}, pair: {pair}, stages: vec!["
    );
    if let Some(id) = field.stage {
        let stage = &model.stages[id];
        for ((variant, _), block) in stage.kind.variants.iter().zip(&stage.blocks) {
            let row = row(model, *block);
            let _ = write!(out, "Stage {{ name: {variant:?}.into(), row: {row} }},");
        }
    }
    out.push_str("] }");
    out
}
