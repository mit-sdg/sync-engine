use std::collections::{BTreeMap, BTreeSet};

use super::{Atom, BlockKind, Row, SchemaDescription};

pub(super) struct Declarations {
    names: Vec<String>,
    endpoints: BTreeSet<String>,
    stage_names: BTreeMap<String, Option<String>>,
}

impl Declarations {
    pub(super) fn new(schema: &SchemaDescription) -> Self {
        let mut declarations = Self {
            names: Vec::new(),
            endpoints: BTreeSet::new(),
            stage_names: BTreeMap::new(),
        };
        for block in &schema.blocks {
            let name = &block.name;
            declarations.names.push(name.clone());
            declarations.endpoints.insert(name.clone());
            let base = match block.kind {
                BlockKind::Subset(_) | BlockKind::SingletonSubset { .. } => name
                    .rsplit_once('.')
                    .map_or(name.as_str(), |(base, _)| base),
                _ => name,
            };
            declarations.add_row(&block.row, name, base);
        }
        declarations
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    pub(super) fn endpoint<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        if self.endpoints.contains(name) {
            return Some(name);
        }
        // Older descriptions named stages by their set and qualifier.
        self.stage_names.get(name)?.as_deref()
    }

    fn add_row(&mut self, row: &Row, owner: &str, base: &str) {
        for field in &row.fields {
            let path = format!("{owner}.{}", field.name);
            self.names.push(path.clone());
            if let Atom::Classification { name, .. } = &field.atom {
                self.names.push(name.clone());
            }
            if let Some(pair) = &field.pair {
                self.add_row(pair, &path, base);
            }
            for stage in &field.stages {
                let name = format!("{path}.{}", stage.name);
                let short = format!("{base}.{}", stage.name);
                self.names.extend([name.clone(), short.clone()]);
                self.endpoints.insert(name.clone());
                self.stage_names
                    .entry(short)
                    .and_modify(|existing| *existing = None)
                    .or_insert_with(|| Some(name.clone()));
                self.add_row(&stage.row, &name, base);
            }
        }
    }
}
