use std::collections::BTreeSet;

use super::{
    Alias, Atom, Block, BlockKind, Field, Row, SchemaDescription, declarations::Declarations,
    stage_row,
};
use crate::persistence::SchemaIssue;

impl SchemaDescription {
    /// Compares this application's schema with a stored description.
    pub fn compatibility(
        &self,
        stored: &Self,
        aliases: &[Alias<'_>],
    ) -> Result<(), Vec<SchemaIssue>> {
        if aliases.is_empty() && self == stored {
            return Ok(());
        }
        let mut issues = Vec::new();
        for (index, alias) in aliases.iter().enumerate() {
            if alias.original.is_empty()
                || alias.current.is_empty()
                || aliases[..index]
                    .iter()
                    .any(|other| other.original == alias.original)
            {
                issues.push(invalid_alias(alias.original, alias.current));
            }
        }
        let mut matched = BTreeSet::new();
        for (instance, concept) in &stored.concepts {
            let name = renamed(instance, aliases);
            if !matched.insert(name.clone()) {
                issues.push(invalid_alias(instance, &name));
                continue;
            }
            match self.concepts.iter().find(|(current, _)| *current == name) {
                Some((_, source)) if source == concept => {}
                Some(_) => issues.push(SchemaIssue::ChangedConcept(name)),
                None => issues.push(SchemaIssue::RemovedConcept(name)),
            }
        }
        matched.clear();
        for old in &stored.blocks {
            let name = renamed(&old.name, aliases);
            let Some(new) = self.block(&name) else {
                issues.push(SchemaIssue::RemovedBlock(old.name.clone()));
                continue;
            };
            let has_owner = match old.kind {
                BlockKind::Subset(_) | BlockKind::SingletonSubset { .. } => true,
                _ => old.name.rsplit_once('.').is_some_and(|(parent, _)| {
                    stored
                        .concepts
                        .iter()
                        .any(|(instance, _)| instance == parent)
                }),
            };
            if !matched.insert(name.clone())
                || (has_owner && !same_owner(&old.name, &name, aliases))
            {
                issues.push(invalid_alias(&old.name, &name));
                continue;
            }
            if mapped_kind(&old.kind, aliases) != new.kind {
                issues.push(changed_block(name, &old.kind, &new.kind));
                continue;
            }
            compare_row(&old.row, &new.row, &old.name, &name, aliases, &mut issues);
        }
        matched.clear();
        for (parameter, origins) in &stored.parameters {
            let name = renamed(parameter, aliases);
            if !matched.insert(name.clone()) {
                issues.push(invalid_alias(parameter, &name));
                continue;
            }
            if !self.parameters.iter().any(|(candidate, current)| {
                *candidate == name
                    && origins
                        .iter()
                        .all(|origin| current.contains(&renamed(origin, aliases)))
            }) {
                issues.push(SchemaIssue::ChangedParameter(name));
            }
        }
        matched.clear();
        let mut stored_values = BTreeSet::new();
        for block in &stored.blocks {
            collect_value_types(&block.row, &mut stored_values);
        }
        // Older descriptions also kept normalization versions for action inputs.
        for (original, version) in stored
            .normalizations
            .iter()
            .filter(|(name, _)| stored_values.contains(name.as_str()))
        {
            let name = renamed(original, aliases);
            if !matched.insert(name.clone()) {
                issues.push(invalid_alias(original, &name));
                continue;
            }
            if !self
                .normalizations
                .iter()
                .any(|(current, found)| *current == name && found == version)
            {
                issues.push(SchemaIssue::ChangedValueNormalization(name));
            }
        }
        let current = Declarations::new(self);
        let names = current
            .names()
            .chain(self.concepts.iter().map(|(name, _)| name.as_str()))
            .chain(self.normalizations.iter().map(|(name, _)| name.as_str()))
            .chain(self.parameters.iter().map(|(name, _)| name.as_str()));
        let mut reported = BTreeSet::new();
        for name in names {
            let target = renamed(name, aliases);
            if name != target && reported.insert(name) {
                issues.push(invalid_alias(name, &target));
            }
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(issues)
        }
    }

    pub(crate) fn contains_renamed(&self, name: &str, aliases: &[Alias<'_>]) -> bool {
        self.blocks
            .iter()
            .any(|block| renamed(&block.name, aliases) == name)
    }

    pub(in crate::persistence) fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.name == name)
    }
}

pub(in crate::persistence) fn additive_block(
    old: &Block,
    new: &Block,
    stored: &SchemaDescription,
    current: &SchemaDescription,
) -> bool {
    if old.kind != new.kind {
        return false;
    }
    let owner = old.name.split_once('.').map(|(owner, _)| owner);
    let concept = |schema: &SchemaDescription| {
        schema
            .concepts
            .iter()
            .find(|(name, _)| Some(name.as_str()) == owner)
            .cloned()
    };
    if concept(stored) != concept(current) {
        return false;
    }
    if old.row != new.row {
        let mut issues = Vec::new();
        compare_row(&old.row, &new.row, &old.name, &new.name, &[], &mut issues);
        if !issues.is_empty() {
            return false;
        }
    }
    let mut used = BTreeSet::new();
    collect_value_types(&old.row, &mut used);
    stored
        .normalizations
        .iter()
        .filter(|(name, _)| used.contains(name.as_str()))
        .all(|version| current.normalizations.contains(version))
}

fn collect_value_types<'a>(row: &'a Row, names: &mut BTreeSet<&'a str>) {
    for field in &row.fields {
        if let Atom::Value(name) = &field.atom {
            names.insert(name);
        }
        if let Some(pair) = &field.pair {
            collect_value_types(pair, names);
        }
        for stage in &field.stages {
            collect_value_types(&stage.row, names);
        }
    }
}

fn same_owner(old: &str, new: &str, aliases: &[Alias<'_>]) -> bool {
    old.rsplit_once('.')
        .map(|(parent, _)| renamed(parent, aliases))
        == new.rsplit_once('.').map(|(parent, _)| parent.to_owned())
}

fn mapped_kind(kind: &BlockKind, aliases: &[Alias<'_>]) -> BlockKind {
    match kind {
        BlockKind::Parameter {
            collection,
            parameter,
        } => BlockKind::Parameter {
            collection: *collection,
            parameter: renamed(parameter, aliases),
        },
        kind => kind.clone(),
    }
}

fn changed_block(name: String, old: &BlockKind, new: &BlockKind) -> SchemaIssue {
    match (old, new) {
        (BlockKind::Owned(_), BlockKind::Owned(_))
        | (BlockKind::Subset(_), BlockKind::Subset(_)) => SchemaIssue::ChangedCollection(name),
        (
            BlockKind::Parameter {
                collection: before, ..
            },
            BlockKind::Parameter {
                collection: after, ..
            },
        ) if before != after => SchemaIssue::ChangedCollection(name),
        (BlockKind::Parameter { .. }, BlockKind::Parameter { .. }) => {
            SchemaIssue::ChangedIdentitySource(name)
        }
        (BlockKind::Singleton { .. }, BlockKind::Singleton { .. })
        | (BlockKind::SingletonSubset { .. }, BlockKind::SingletonSubset { .. }) => {
            SchemaIssue::ChangedOptionality(name)
        }
        _ => SchemaIssue::ChangedBlock(name),
    }
}

fn invalid_alias(original: &str, current: &str) -> SchemaIssue {
    SchemaIssue::InvalidAlias {
        original: original.into(),
        current: current.into(),
    }
}

pub(crate) fn renamed(path: &str, aliases: &[Alias<'_>]) -> String {
    aliases
        .iter()
        .filter_map(|alias| {
            let suffix = path.strip_prefix(alias.original)?;
            (suffix.is_empty() || suffix.starts_with('.')).then_some((alias, suffix))
        })
        .max_by_key(|(alias, _)| alias.original.len())
        .map_or_else(
            || path.into(),
            |(alias, suffix)| format!("{}{suffix}", alias.current),
        )
}

pub(super) fn field_name(old: &str, parent: &str, aliases: &[Alias<'_>]) -> Option<String> {
    let name = renamed(old, aliases);
    let local = name.strip_prefix(parent)?.strip_prefix('.')?;
    (!local.contains('.') && !local.is_empty()).then(|| local.into())
}

fn compare_row(
    old: &Row,
    new: &Row,
    old_path: &str,
    new_path: &str,
    aliases: &[Alias<'_>],
    issues: &mut Vec<SchemaIssue>,
) {
    let mut matched = BTreeSet::new();
    for previous in &old.fields {
        let original = format!("{old_path}.{}", previous.name);
        let Some(local) = field_name(&original, new_path, aliases) else {
            issues.push(invalid_alias(&original, &renamed(&original, aliases)));
            continue;
        };
        let Some(current) = new.fields.iter().find(|field| field.name == local) else {
            issues.push(SchemaIssue::RemovedField(original));
            continue;
        };
        let path = format!("{new_path}.{local}");
        if !matched.insert(&current.name) {
            issues.push(invalid_alias(&original, &path));
            continue;
        }
        compare_field(previous, current, &original, &path, aliases, issues);
    }
    for field in &new.fields {
        let path = format!("{new_path}.{}", field.name);
        if !field.optional && field.collection.is_none() && !matched.contains(&field.name) {
            issues.push(SchemaIssue::RequiredField(path));
        }
    }
    for key in &old.unique {
        let names: BTreeSet<_> = key.iter().map(|path| renamed(path, aliases)).collect();
        if !new.unique.iter().any(|current| {
            names.len() == key.len()
                && names.len() == current.len()
                && current.iter().all(|name| names.contains(name))
        }) {
            issues.push(SchemaIssue::RemovedUnique {
                block: new_path.into(),
                fields: key
                    .iter()
                    .map(|path| path.rsplit('.').next().unwrap_or(path).into())
                    .collect(),
            });
        }
    }
}

fn compare_field(
    old: &Field,
    new: &Field,
    old_path: &str,
    new_path: &str,
    aliases: &[Alias<'_>],
    issues: &mut Vec<SchemaIssue>,
) {
    let mut atom = match &old.atom {
        Atom::Value(name) => Atom::Value(renamed(name, aliases)),
        Atom::Identity(name) => Atom::Identity(renamed(name, aliases)),
        Atom::Classification { name, values } => Atom::Classification {
            name: renamed(name, aliases),
            values: values.clone(),
        },
    };
    if let (
        Atom::Classification {
            name: before,
            values: left,
        },
        Atom::Classification {
            name: after,
            values: right,
        },
    ) = (&mut atom, &new.atom)
        && before == after
        && left.iter().all(|value| right.contains(value))
    {
        left.clone_from(right);
    }
    if (old.optional, old.collection, &atom) != (new.optional, new.collection, &new.atom) {
        if old.optional != new.optional {
            issues.push(SchemaIssue::ChangedOptionality(new_path.into()));
        }
        if old.collection != new.collection {
            issues.push(SchemaIssue::ChangedCollection(new_path.into()));
        }
    }
    if atom != new.atom {
        let name = new_path.into();
        issues.push(match (&atom, &new.atom) {
            (Atom::Identity(_), Atom::Identity(_)) => SchemaIssue::ChangedIdentityKinds(name),
            (
                Atom::Classification { name: before, .. },
                Atom::Classification { name: after, .. },
            ) if before == after => SchemaIssue::ChangedClassificationValues(name),
            _ => SchemaIssue::ChangedType(name),
        });
        return;
    }
    let empty = Row::default();
    match (&old.pair, &new.pair) {
        (Some(_), None) => issues.push(SchemaIssue::ChangedType(new_path.into())),
        (_, Some(new)) => compare_row(
            old.pair.as_ref().unwrap_or(&empty),
            new,
            old_path,
            new_path,
            aliases,
            issues,
        ),
        _ => {}
    }
    for stage in &new.stages {
        if let Atom::Classification { values, .. } = &old.atom
            && !values.contains(&stage.name)
        {
            continue;
        }
        let before = stage_row(old, &stage.name).unwrap_or(&empty);
        compare_row(
            before,
            &stage.row,
            &format!("{old_path}.{}", stage.name),
            &format!("{new_path}.{}", stage.name),
            aliases,
            issues,
        );
    }
    for stage in &old.stages {
        if stage_row(new, &stage.name).is_none() {
            issues.push(SchemaIssue::ChangedStage(format!(
                "{new_path}.{}",
                stage.name
            )));
        }
    }
}
