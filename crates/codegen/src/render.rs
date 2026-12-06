//! Renders the Rust items within a concept module.

use std::fmt::Write;

use spec::schema::{Declared, Field, Owner, Schema, SubsetKind, Type};
use spec::written::Collection;

use crate::classifications::{self, Kind, Scope, Stages};
use crate::names::{Names, identifier, snake};

pub(crate) fn items(schema: &Schema) -> String {
    let mut names = Names::default();
    // Reserve names written in SSF before allocating names for generated items.
    let parameters: Vec<_> = schema
        .parameters
        .iter()
        .map(|parameter| names.claim(parameter))
        .collect();
    let owned_rows: Vec<_> = schema
        .sets
        .iter()
        .map(|set| (set.owner == Owner::Concept).then(|| names.claim(member_name(set))))
        .collect();
    let singletons: Vec<_> = schema
        .singletons
        .iter()
        .map(|singleton| names.claim(&singleton.name))
        .collect();
    let kinds = classifications::kinds(schema, &mut names);
    let identities: Vec<_> = schema
        .sets
        .iter()
        .map(|set| {
            let member = member_name(set);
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
    let mut rust = Rust {
        schema,
        kinds: &kinds,
        stages: &stages,
        identities: &identities,
        names,
        source: String::new(),
    };

    for name in &parameters {
        rust.identity(name);
    }
    for (set, identity) in schema.sets.iter().zip(&identities) {
        if set.owner == Owner::Concept {
            rust.identity(identity);
        }
    }
    for (set, owned) in schema.sets.iter().zip(owned_rows) {
        let name = match owned {
            Some(name) => name,
            None if set.declared == Declared::Written => {
                rust.names.claim(&format!("{}Fields", member_name(set)))
            }
            None => continue,
        };
        let scope = Scope {
            set: &set.name,
            within: None,
        };
        rust.row(&name, member_name(set), Some(scope), &set.fields);
    }
    for (singleton, name) in schema.singletons.iter().zip(singletons) {
        rust.row(&name, &singleton.name, None, &singleton.fields);
    }
    for subset in &schema.subsets {
        if !subset.fields.is_empty() && !matches!(subset.kind, SubsetKind::Stage { .. }) {
            let owner = format!("{}{}", subset.qualifier, rust.member(&subset.set));
            let scope = Scope {
                set: &subset.set,
                within: Some(&subset.qualifier),
            };
            let name = rust.names.claim(&owner);
            rust.row(&name, &owner, Some(scope), &subset.fields);
        }
    }
    for kind in &kinds {
        rust.kind(kind);
    }
    for stages in &stages {
        rust.stages(stages);
    }

    if rust.source.ends_with("\n\n") {
        rust.source.pop();
    }
    rust.source
}

fn member_name(set: &spec::schema::Set) -> &str {
    set.member.as_deref().unwrap_or(&set.name)
}

struct Rust<'a> {
    schema: &'a Schema,
    kinds: &'a [Kind<'a>],
    stages: &'a [Stages<'a>],
    identities: &'a [String],
    names: Names,
    source: String,
}

struct Pair<'a> {
    name: String,
    owner: String,
    fields: &'a [Field],
}

impl<'a> Rust<'a> {
    fn identity(&mut self, name: &str) {
        let _ = writeln!(
            self.source,
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub struct {name}(::engine::Ref);\n"
        );
    }

    fn row(&mut self, name: &str, owner: &str, scope: Option<Scope<'a>>, fields: &'a [Field]) {
        if fields.is_empty() {
            let _ = writeln!(self.source, "pub struct {name} {{}}\n");
            return;
        }
        let _ = writeln!(self.source, "pub struct {name} {{");
        let pairs = self.fields(fields, owner, scope, "    ", "pub ");
        self.source.push_str("}\n\n");
        self.pairs(pairs);
    }

    fn fields(
        &mut self,
        fields: &'a [Field],
        owner: &str,
        scope: Option<Scope<'a>>,
        indent: &str,
        visibility: &str,
    ) -> Vec<Pair<'a>> {
        let mut pairs = Vec::new();
        let mut names = Names::default();
        for field in fields {
            let name = names.claim(&snake(&field.name));
            let stages = self
                .stages
                .iter()
                .find(|stages| Some(stages.scope) == scope && stages.field == field.name);
            let ty = match stages {
                Some(stages) => stages.name.clone(),
                None => self.field_type(&field.ty, owner, &mut pairs),
            };
            let ty = if field.optional {
                format!("::std::option::Option<{ty}>")
            } else {
                ty
            };
            if matches!(
                &field.ty,
                Type::Collection {
                    collection: Collection::Set,
                    ..
                }
            ) {
                let _ = writeln!(
                    self.source,
                    "{indent}// Storage may change the collection representation."
                );
            }
            let _ = writeln!(self.source, "{indent}{visibility}{name}: {ty},");
        }
        pairs
    }

    fn field_type(&mut self, ty: &'a Type, owner: &str, pairs: &mut Vec<Pair<'a>>) -> String {
        match ty {
            Type::Value(name) => format!("values::{}", identifier(name)),
            Type::Member { set } | Type::SubsetMember { set, .. } => self
                .schema
                .sets
                .iter()
                .zip(self.identities)
                .find(|(declared, _)| declared.name == *set)
                .map_or_else(|| identifier(set), |(_, identity)| identity.clone()),
            Type::Classification(name) => self
                .kinds
                .iter()
                .find(|kind| kind.ssf_name == name)
                .map_or_else(|| identifier(name), |kind| kind.name.clone()),
            Type::Collection {
                collection,
                element,
                fields,
                ..
            } => {
                let element_type = self.field_type(element, owner, pairs);
                // Opaque identities can be hashed but do not have an order.
                match collection {
                    Collection::Seq => format!("::std::vec::Vec<{element_type}>"),
                    Collection::Set if fields.is_empty() => {
                        format!("::std::collections::HashSet<{element_type}>")
                    }
                    Collection::Set => {
                        let member = match &**element {
                            Type::Member { set } | Type::SubsetMember { set, .. } => {
                                self.member(set)
                            }
                            Type::Value(name) | Type::Classification(name) => name,
                            Type::Collection { .. } => &element_type,
                        };
                        let owner = format!("{owner}{member}");
                        let name = self.names.claim(&owner);
                        let map = format!("::std::collections::HashMap<{element_type}, {name}>");
                        pairs.push(Pair {
                            name,
                            owner,
                            fields,
                        });
                        map
                    }
                }
            }
        }
    }

    fn member<'s>(&self, set: &'s str) -> &'s str
    where
        'a: 's,
    {
        self.schema
            .sets
            .iter()
            .find(|declared| declared.name == set)
            .map_or(set, member_name)
    }

    fn pairs(&mut self, pairs: Vec<Pair<'a>>) {
        for pair in pairs {
            self.row(&pair.name, &pair.owner, None, pair.fields);
        }
    }

    fn kind(&mut self, kind: &Kind<'_>) {
        let _ = writeln!(
            self.source,
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum {} {{",
            kind.name
        );
        for (_, variant) in &kind.variants {
            let _ = writeln!(self.source, "    {variant},");
        }
        self.source.push_str("}\n\n");
    }

    fn stages(&mut self, stages: &Stages<'a>) {
        let name = &stages.name;
        let kind = &stages.kind.name;
        let mut patterns = Vec::new();
        let mut pairs = Vec::new();
        let _ = writeln!(self.source, "pub enum {name} {{");
        for (value, variant) in &stages.kind.variants {
            let stage = self.schema.subsets.iter().find(|subset| {
                subset.qualifier == *value
                    && stages
                        .scope
                        .stage_of(subset, stages.kind.ssf_name, stages.field)
            });
            if let Some(subset) = stage.filter(|subset| !subset.fields.is_empty()) {
                let scope = Scope {
                    set: &subset.set,
                    within: Some(value),
                };
                let owner = format!("{value}{}", self.member(scope.set));
                let _ = writeln!(self.source, "    {variant} {{");
                pairs.extend(self.fields(&subset.fields, &owner, Some(scope), "        ", ""));
                self.source.push_str("    },\n");
                patterns.push(format!("Self::{variant} {{ .. }}"));
            } else {
                let _ = writeln!(self.source, "    {variant},");
                patterns.push(format!("Self::{variant}"));
            }
        }
        let _ = writeln!(
            self.source,
            "}}\n\nimpl {name} {{\n    pub fn kind(&self) -> {kind} {{\n        match self {{"
        );
        for (pattern, (_, variant)) in patterns.iter().zip(&stages.kind.variants) {
            let _ = writeln!(self.source, "            {pattern} => {kind}::{variant},");
        }
        self.source.push_str("        }\n    }\n}\n\n");
        self.pairs(pairs);
    }
}
