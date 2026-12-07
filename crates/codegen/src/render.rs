//! Renders concept types and their typed transaction facade.

use std::fmt::Write;

use concept::schema::{Owner, Schema};

use crate::{
    access, classifications,
    model::{BlockKind, Model, member},
    names::{Names, identifier},
    signatures, wire,
};

pub(crate) fn items(schema: &Schema) -> String {
    let mut names = Names::default();
    for name in [
        "State", "Tx", "ReadTx", "Actions", "Queries", "Result", "Some", "None", "Ok", "Iterator",
        "FnOnce", "engine", "values",
    ] {
        names.claim(name);
    }
    if schema
        .singletons
        .iter()
        .any(|row| crate::state::needs_initial(&row.count, row.fields.iter()))
    {
        names.claim("Initial");
    }
    let parameters: Vec<_> = schema
        .parameters
        .iter()
        .map(|parameter| names.claim(parameter))
        .collect();
    let rows = schema
        .sets
        .iter()
        .map(|set| {
            if set.owner == Owner::Concept && !set.fields.is_empty() {
                Some(names.claim(member(set)))
            } else {
                None
            }
        })
        .collect();
    let singletons = schema
        .singletons
        .iter()
        .map(|singleton| {
            if singleton.fields.is_empty() {
                None
            } else {
                Some(names.claim(&singleton.name))
            }
        })
        .collect();
    let kinds = classifications::kinds(schema, &mut names);
    let identities = schema
        .sets
        .iter()
        .map(|set| {
            let member = member(set);
            match set.owner {
                Owner::Concept => names.claim(&format!("{member}Id")),
                Owner::Parameter => schema
                    .parameters
                    .iter()
                    .zip(&parameters)
                    .find(|(parameter, _)| *parameter == member)
                    .map_or_else(|| identifier(member), |(_, name)| name.clone()),
            }
        })
        .collect();
    let mut model = Model::new(schema, &kinds, names, identities, rows, singletons);
    let mut source = String::from("use ::engine;\n");
    let has_values = !schema.value_types.is_empty();
    if has_values {
        source.push_str("use super::values;\n");
    }
    source.push('\n');
    for name in &parameters {
        identity(&mut source, name);
        let _ = writeln!(
            source,
            "impl {name} {{\n    /// Binds an outside identity to this parameter.\n    pub fn bind(identity: engine::Ref) -> Self {{\n        Self(identity)\n    }}\n}}\n"
        );
    }
    for (id, block) in model.blocks.iter().enumerate() {
        if matches!(block.kind, BlockKind::OwnedSet(_)) {
            identity(&mut source, &model.identities[id]);
        }
        if let Some(row) = &block.row {
            let _ = writeln!(source, "#[derive(Clone)]\npub struct {row} {{");
            for field in &block.fields {
                let _ = writeln!(source, "    pub {}: {},", field.name, field.ty);
            }
            source.push_str("}\n\n");
        }
    }
    for kind in &kinds {
        let _ = writeln!(
            source,
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum {} {{",
            kind.name
        );
        for (_, variant) in &kind.variants {
            let _ = writeln!(source, "    {variant},");
        }
        source.push_str("}\n\n");
    }
    for stage in &model.stages {
        let name = &stage.name;
        let kind = &stage.kind.name;
        let mut patterns = Vec::new();
        let _ = writeln!(source, "#[derive(Clone)]\npub enum {name} {{");
        for ((_, variant), block) in stage.kind.variants.iter().zip(&stage.blocks) {
            let fields = block
                .map(|id| model.blocks[id].fields.as_slice())
                .unwrap_or_default();
            if fields.is_empty() {
                let _ = writeln!(source, "    {variant},");
                patterns.push(format!("Self::{variant}"));
            } else {
                let _ = writeln!(source, "    {variant} {{");
                for field in fields {
                    let _ = writeln!(source, "        {}: {},", field.name, field.ty);
                }
                source.push_str("    },\n");
                patterns.push(format!("Self::{variant} {{ .. }}"));
            }
        }
        let _ = writeln!(
            source,
            "}}\n\nimpl {name} {{\n    pub fn kind(&self) -> {kind} {{\n        match self {{"
        );
        for (pattern, (_, variant)) in patterns.iter().zip(&stage.kind.variants) {
            let _ = writeln!(source, "            {pattern} => {kind}::{variant},");
        }
        source.push_str("        }\n    }\n}\n\n");
    }
    source.push_str(&access::render(&mut model, &kinds));
    let mut signature_codecs = String::new();
    signatures::render(&mut model, &kinds, &mut source, &mut signature_codecs);
    let wire_module = model.names.claim("wire_impls");
    wire::render(
        &mut source,
        &model,
        &kinds,
        &wire_module,
        &parameters,
        &signature_codecs,
    );
    let source = source.trim_end();
    let module = model.names.claim("state_access");
    let note = if has_values {
        "// Include next to the concept's handwritten `values` module.\n"
    } else {
        ""
    };
    format!("{note}mod {module} {{\n{source}\n}}\n\npub use {module}::*;\n")
}

fn identity(out: &mut String, name: &str) {
    let _ = writeln!(
        out,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub struct {name}(engine::Ref);\n"
    );
}
