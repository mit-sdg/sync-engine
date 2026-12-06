//! Renders concept types and their typed transaction facade.

use std::fmt::Write;

use spec::schema::{Owner, Schema, Type};

use crate::{
    access, classifications,
    format::indent,
    model::{BlockKind, Model, member},
    names::{Names, identifier},
};

pub(crate) fn items(schema: &Schema) -> String {
    let mut names = Names::default();
    for name in [
        "State", "Tx", "Result", "Some", "None", "Ok", "Iterator", "FnOnce", "engine", "values",
    ] {
        names.claim(name);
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
                names.claim(member(set))
            } else {
                String::new()
            }
        })
        .collect();
    let singletons = schema
        .singletons
        .iter()
        .map(|singleton| {
            if singleton.fields.is_empty() {
                String::new()
            } else {
                names.claim(&singleton.name)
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
    if model
        .blocks
        .iter()
        .flat_map(|block| &block.fields)
        .any(|field| uses_values(&field.ssf.ty))
    {
        source.push_str("use super::values;\n");
    }
    source.push('\n');
    for name in parameters {
        identity(&mut source, &name);
        let _ = writeln!(
            source,
            "impl {name} {{\n    /// Binds an outside identity to this parameter.\n    pub fn bind(identity: engine::Ref) -> Self {{\n        Self(identity)\n    }}\n}}\n"
        );
    }
    for (id, block) in model.blocks.iter().enumerate() {
        if matches!(block.kind, BlockKind::OwnedSet(_)) {
            identity(&mut source, &model.identities[id]);
        }
        if !block.fields.is_empty()
            && (block.kind.storage().is_some() || matches!(block.kind, BlockKind::Pair { .. }))
        {
            let _ = writeln!(source, "#[derive(Clone)]\npub struct {} {{", block.row);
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
    source.push_str(access::render(&mut model, &kinds).trim_end());
    let module = model.names.claim("state_access");
    let mut out = format!("mod {module} {{\n");
    indent(&mut out, &source);
    let _ = writeln!(out, "}}\n\npub use {module}::*;");
    out
}

fn identity(out: &mut String, name: &str) {
    let _ = writeln!(
        out,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub struct {name}(engine::Ref);\n"
    );
}

fn uses_values(ty: &Type) -> bool {
    match ty {
        Type::Value(_) => true,
        Type::Collection { element, .. } => uses_values(element),
        _ => false,
    }
}
