//! Generates stored state descriptions and registrations.

use std::fmt::Write;

use concept::{
    schema::{SingletonCount, Type},
    written::Collection,
};

use crate::model::{Block, BlockKind, MemberField, Model};

pub(crate) fn render(model: &Model<'_>, out: &mut String) {
    out.push_str(
        "impl State {
        pub fn persist(&self, _store: &mut engine::Store, _instance: &str) {\n",
    );
    for block in &model.blocks {
        if let Some(access) = &block.access {
            let path = path(model, block);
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
    for value in &model.schema.value_types {
        let ty = crate::names::identifier(value);
        let _ = writeln!(
            out,
            "schema.normalizations.push((format!(\"{{instance}}.{{}}\", {value:?}), <values::{ty} as engine::wire::Wire>::NORMALIZATION_VERSION));"
        );
    }
    for rule in &model.schema.containments {
        let set = &rule.set;
        let subject = rule
            .subject
            .as_ref()
            .map_or_else(|| set.clone(), |name| format!("{set}.{name}"));
        let target = format!("{set}.{}", rule.target);
        let _ = writeln!(
            out,
            "schema.containments.push((format!(\"{{instance}}.{{}}\", {subject:?}), format!(\"{{instance}}.{{}}\", {target:?})));"
        );
    }
    if model.blocks.iter().any(|block| kind(block.kind).is_some()) {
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
    for block in &model.blocks {
        let Some(kind) = kind(block.kind) else {
            continue;
        };
        let path = path(model, block);
        let row = row(model, Some(block));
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

fn path(model: &Model<'_>, block: &Block<'_>) -> String {
    match (block.base, block.qualifier) {
        (Some(base), Some(qualifier)) => format!("{}.{qualifier}", model.blocks[base].declaration),
        _ => block.declaration.clone(),
    }
}

fn kind(kind: BlockKind<'_>) -> Option<String> {
    let name = |kind, collection| format!("BlockKind::{kind}(Collection::{collection:?})");
    Some(match kind {
        BlockKind::OwnedSet(collection) => name("Owned", collection),
        BlockKind::ImplicitSet => name("Parameter", Collection::Set),
        BlockKind::ParameterSet(collection) => name("Parameter", collection),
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

fn row(model: &Model<'_>, block: Option<&Block<'_>>) -> String {
    let mut out = String::from("Row { fields: vec![\n");
    if let Some(block) = block {
        for field in &block.fields {
            let _ = writeln!(out, "{},", describe_field(model, field));
        }
    }
    out.push_str("], unique: vec![");
    if let Some(block) = block {
        for key in block.uniques {
            out.push_str("vec![");
            for field in &key.fields {
                let _ = write!(out, "{field:?}.into(),");
            }
            out.push_str("],");
        }
    }
    out.push_str("] }");
    out
}

fn describe_field(model: &Model<'_>, field: &MemberField<'_>) -> String {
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
        Type::Value(name) => format!("Atom::Value({name:?}.into())"),
        Type::Member { set } => format!("Atom::Identity(format!(\"{{instance}}.{{}}\", {set:?}))"),
        Type::SubsetMember { set, qualifier } => {
            format!("Atom::Identity(format!(\"{{instance}}.{{}}.{{}}\", {set:?}, {qualifier:?}))")
        }
        Type::Classification(name) => {
            let mut out = format!("Atom::Classification {{ name: {name:?}.into(), values: vec![");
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
        |id| format!("Some({})", row(model, Some(&model.blocks[id]))),
    );
    let mut out = format!(
        "Field {{ name: {name:?}.into(), optional: {optional}, atom: {atom}, collection: {collection}, pair: {pair}, stages: vec!["
    );
    if let Some(id) = field.stage {
        let stage = &model.stages[id];
        for ((variant, _), block) in stage.kind.variants.iter().zip(&stage.blocks) {
            let row = row(model, block.map(|index| &model.blocks[index]));
            let _ = write!(out, "Stage {{ name: {variant:?}.into(), row: {row} }},");
        }
    }
    out.push_str("] }");
    out
}
