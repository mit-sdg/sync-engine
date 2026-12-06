//! Renders concept types and their typed transaction facade.

use std::fmt::Write;

use spec::schema::{Declared, Owner, Schema, SubsetKind};

use crate::{
    access, classifications,
    model::{Location, Model, member},
    names::{Names, identifier},
};

pub(crate) fn items(schema: &Schema) -> String {
    let mut names = Names::default();
    for name in [
        "State", "Tx", "Result", "Some", "None", "Ok", "Err", "Iterator", "FnOnce", "Default",
    ] {
        names.claim(name);
    }
    let parameters: Vec<_> = schema
        .parameters
        .iter()
        .map(|parameter| names.claim(parameter))
        .collect();
    let rows: Vec<_> = schema
        .sets
        .iter()
        .map(|set| {
            if set.owner == Owner::Concept {
                names.claim(member(set))
            } else {
                String::new()
            }
        })
        .collect();
    let singletons = schema
        .singletons
        .iter()
        .map(|singleton| names.claim(&singleton.name))
        .collect();
    let kinds = classifications::kinds(schema, &mut names);
    let identities: Vec<_> = schema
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
    let stages = classifications::stages(schema, &kinds, &mut names);
    let mut model = Model::new(schema, &kinds, &stages, names, identities, rows, singletons);
    let mut source = String::new();
    for name in parameters.iter().map(String::as_str).chain(
        schema
            .sets
            .iter()
            .zip(&model.identities)
            .filter_map(|(set, name)| (set.owner == Owner::Concept).then_some(name.as_str())),
    ) {
        let _ = writeln!(
            source,
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub struct {name}(engine::Ref);\n"
        );
    }

    for (i, block) in model.blocks.iter().enumerate() {
        if matches!(block.at, Location::Pair { .. })
            || matches!(block.at, Location::Set(set) if schema.sets[set].declared == Declared::Written)
            || (model.stored(i)
                && (!matches!(block.at, Location::Subset(_)) || !block.fields.is_empty()))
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
    for stage in &stages {
        let name = &stage.name;
        let kind = &stage.kind.name;
        let mut patterns = Vec::new();
        let _ = writeln!(source, "#[derive(Clone)]\npub enum {name} {{");
        for (value, variant) in &stage.kind.variants {
            let block = schema
                .subsets
                .iter()
                .find(|subset| {
                    subset.qualifier == *value
                        && stage
                            .scope
                            .stage_of(subset, stage.kind.ssf_name, stage.field)
                })
                .and_then(|subset| model.subset(&subset.set, &subset.qualifier));
            if let Some(block) = block.filter(|&i| !model.blocks[i].fields.is_empty()) {
                let _ = writeln!(source, "    {variant} {{");
                for field in &model.blocks[block].fields {
                    let _ = writeln!(source, "        {}: {},", field.name, field.ty);
                }
                source.push_str("    },\n");
                patterns.push(format!("Self::{variant} {{ .. }}"));
            } else {
                let _ = writeln!(source, "    {variant},");
                patterns.push(format!("Self::{variant}"));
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
    // The nested module hides accessor internals from hand-written actions.
    if (0..model.blocks.len()).any(|block| model.stored(block)) {
        source.push_str("mod state_access {\n    use super::*;\n\n");
    } else {
        source.push_str("mod state_access {\n");
    }
    for line in access::render(&mut model, &kinds).trim_end().lines() {
        if !line.is_empty() {
            source.push_str("    ");
        }
        source.push_str(line);
        source.push('\n');
    }
    source.push_str("}\npub use state_access::*;\n");
    source
}

pub(crate) fn row_type<'a>(model: &'a Model<'_>, block: usize) -> &'a str {
    let block = &model.blocks[block];
    if matches!(block.at, Location::Subset(_)) && block.fields.is_empty() {
        "()"
    } else {
        &block.row
    }
}

pub(crate) fn stage_block(model: &Model<'_>, block: usize) -> bool {
    matches!(model.blocks[block].at, Location::Subset(i) if matches!(model.schema.subsets[i].kind, SubsetKind::Stage { .. }))
}
