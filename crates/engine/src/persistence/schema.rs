use super::SchemaIssue;
mod remap;
pub(super) use remap::remap_row;

/// A former name for a stored declaration or field.
#[derive(Clone, Copy, Debug)]
pub struct Alias<'a> {
    pub original: &'a str,
    pub current: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SchemaDescription {
    pub concepts: Vec<(String, String)>,
    pub normalizations: Vec<(String, u64)>,
    pub parameters: Vec<(String, Vec<String>)>,
    pub containments: Vec<(String, String)>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub kind: BlockKind,
    pub row: Row,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Owned(Collection),
    Parameter(Collection),
    Subset(Collection),
    Singleton { required: bool },
    SingletonSubset { required: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    Set,
    Seq,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub fields: Vec<Field>,
    pub unique: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub optional: bool,
    pub atom: Atom,
    pub collection: Option<Collection>,
    pub pair: Option<Row>,
    pub stages: Vec<Stage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Atom {
    Value(String),
    Classification { name: String, values: Vec<String> },
    Identity(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub name: String,
    pub row: Row,
}

impl SchemaDescription {
    /// Compares this application's schema with a stored description.
    pub fn compatibility(
        &self,
        stored: &Self,
        aliases: &[Alias<'_>],
    ) -> Result<(), Vec<SchemaIssue>> {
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
        for (instance, concept) in &stored.concepts {
            let name = renamed(instance, aliases);
            match self.concepts.iter().find(|(current, _)| *current == name) {
                Some((_, source)) if source == concept => {}
                Some(_) => issues.push(SchemaIssue::ChangedConcept(name)),
                None => issues.push(SchemaIssue::RemovedConcept(name)),
            }
        }
        let mut matched = std::collections::BTreeSet::new();
        for old in &stored.blocks {
            let name = renamed(&old.name, aliases);
            let Some(new) = self.block(&name) else {
                issues.push(SchemaIssue::RemovedBlock(old.name.clone()));
                continue;
            };
            if !matched.insert(&new.name) {
                issues.push(invalid_alias(&old.name, &name));
                continue;
            }
            if old.kind != new.kind {
                issues.push(changed_block(name, &old.kind, &new.kind));
                continue;
            }
            compare_row(&old.row, &new.row, &old.name, &name, aliases, &mut issues);
        }
        for (parameter, origins) in &stored.parameters {
            let name = renamed(parameter, aliases);
            if !self.parameters.iter().any(|(candidate, current)| {
                *candidate == name
                    && origins
                        .iter()
                        .all(|origin| current.contains(&renamed(origin, aliases)))
            }) {
                issues.push(SchemaIssue::ChangedParameter(name));
            }
        }
        for (name, version) in &stored.normalizations {
            let name = renamed(name, aliases);
            if !self
                .normalizations
                .iter()
                .any(|(current, found)| *current == name && found == version)
            {
                issues.push(SchemaIssue::ChangedValueNormalization(name));
            }
        }
        let old_rules: Vec<_> = stored
            .containments
            .iter()
            .map(|(subject, target)| (renamed(subject, aliases), renamed(target, aliases)))
            .collect();
        for (subject, target) in &old_rules {
            if !self
                .containments
                .contains(&(subject.clone(), target.clone()))
            {
                issues.push(SchemaIssue::ChangedContainment {
                    subject: subject.clone(),
                    target: target.clone(),
                });
            }
        }
        let old_stages = stored
            .blocks
            .iter()
            .flat_map(|block| {
                block
                    .row
                    .fields
                    .iter()
                    .filter_map(|field| match &field.atom {
                        Atom::Classification { values, .. } => Some(values),
                        _ => None,
                    })
                    .flatten()
                    .map(|value| renamed(&format!("{}.{value}", block.name), aliases))
            })
            .collect::<std::collections::BTreeSet<_>>();
        for (subject, target) in &self.containments {
            if (matched.contains(subject)
                || matched.contains(target)
                || old_stages.contains(subject)
                || old_stages.contains(target))
                && !old_rules.contains(&(subject.clone(), target.clone()))
            {
                issues.push(SchemaIssue::ChangedContainment {
                    subject: subject.clone(),
                    target: target.clone(),
                });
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

    pub(super) fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.name == name)
    }
}

fn changed_block(name: String, old: &BlockKind, new: &BlockKind) -> SchemaIssue {
    match (old, new) {
        (BlockKind::Owned(_), BlockKind::Owned(_))
        | (BlockKind::Parameter(_), BlockKind::Parameter(_))
        | (BlockKind::Subset(_), BlockKind::Subset(_)) => SchemaIssue::ChangedCollection(name),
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

pub(super) fn renamed(path: &str, aliases: &[Alias<'_>]) -> String {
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

fn field_name(old: &str, parent: &str, aliases: &[Alias<'_>]) -> Option<String> {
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
    let mut matched = std::collections::BTreeSet::new();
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
        let target = renamed(&path, aliases);
        if path != target {
            issues.push(invalid_alias(&path, &target));
        } else if !field.optional && !matched.contains(&field.name) {
            issues.push(SchemaIssue::RequiredField(path));
        }
    }
    for key in &old.unique {
        let names: Option<Vec<_>> = key
            .iter()
            .map(|name| field_name(&format!("{old_path}.{name}"), new_path, aliases))
            .collect();
        if !names.is_some_and(|names| {
            new.unique.iter().any(|current| {
                names.len() == current.len() && names.iter().all(|name| current.contains(name))
            })
        }) {
            issues.push(SchemaIssue::RemovedUnique {
                block: new_path.into(),
                fields: key.clone(),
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
    if old.optional != new.optional {
        issues.push(SchemaIssue::ChangedOptionality(new_path.into()));
    }
    if old.collection != new.collection {
        issues.push(SchemaIssue::ChangedCollection(new_path.into()));
    }
    match (&old.atom, &new.atom) {
        (Atom::Identity(before), Atom::Identity(after)) => {
            if renamed(before, aliases) != *after {
                issues.push(SchemaIssue::ChangedIdentityKinds(new_path.into()));
                return;
            }
        }
        (
            Atom::Classification {
                name: before,
                values: left,
            },
            Atom::Classification {
                name: after,
                values: right,
            },
        ) if before == after => {
            if !left.iter().all(|value| right.contains(value)) {
                issues.push(SchemaIssue::ChangedClassificationValues(new_path.into()));
                return;
            }
        }
        (before, after) if before == after => {}
        _ => {
            issues.push(SchemaIssue::ChangedType(new_path.into()));
            return;
        }
    }
    let empty = Row::default();
    match (&old.pair, &new.pair) {
        (Some(old), None) => {
            compare_row(old, &empty, old_path, new_path, aliases, issues);
        }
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
            compare_row(
                &stage.row,
                &empty,
                &format!("{old_path}.{}", stage.name),
                &format!("{new_path}.{}", stage.name),
                aliases,
                issues,
            );
        }
    }
}

fn stage_row<'a>(field: &'a Field, variant: &str) -> Option<&'a Row> {
    field
        .stages
        .iter()
        .find(|stage| stage.name == variant)
        .map(|stage| &stage.row)
}
