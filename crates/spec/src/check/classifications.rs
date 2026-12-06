//! Binds classification types and stages before the field pass.

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{ClassificationType, Schema};
use crate::written::{Collection, Field, FieldKind, Member, Name};

use super::fields::field_name;
use super::names::{Names, written_fields};
use super::resolve::{BlockId, ClassificationBinding, Resolver};
use super::stages::{self, RecoveryLinks};
use super::types::Types;

pub(super) fn collect(
    names: &Names<'_>,
    resolver: &mut Resolver,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut collector = Collector {
        resolver,
        schema,
        recovery_links: RecoveryLinks::default(),
    };
    let mut candidates = Vec::new();
    for block in &names.blocks {
        if block.scope.is_some() {
            collector.members(
                &block.declaration.members,
                &block.id(),
                &mut Vec::new(),
                &mut candidates,
            );
        }
    }
    for block in names
        .blocks
        .iter()
        .filter(|block| block.scope.is_none())
        .chain(&names.unread)
    {
        collector.rejected(
            &block.declaration.members,
            block.domain.as_ref(),
            Some(block.origin),
        );
    }
    std::mem::take(&mut collector.recovery_links).finish(
        names,
        collector.resolver,
        collector.schema,
    );
    collector.bind_types(candidates, diagnostics);
    stages::check_declarations(names, resolver, schema, diagnostics);
}

struct Candidate<'a> {
    field: &'a Field,
    type_name: &'a Name,
    values: &'a [Name],
    root: BlockId,
    containers: Vec<&'a Field>,
    first: bool,
    stage_errors: Vec<Diagnostic>,
}

struct Collector<'a> {
    resolver: &'a mut Resolver,
    schema: &'a mut Schema,
    recovery_links: RecoveryLinks,
}

impl Collector<'_> {
    fn members<'a>(
        &mut self,
        members: &'a [Member],
        root: &BlockId,
        containers: &mut Vec<&'a Field>,
        candidates: &mut Vec<Candidate<'a>>,
    ) {
        let local;
        let id = if let Some(container) = containers.last() {
            local = BlockId::Local(container.at.line);
            &local
        } else {
            root
        };
        let owner = containers.is_empty().then_some(root);
        for field in written_fields(members) {
            self.resolver.write_field(id, field_name(field), field.at);
        }
        for field in written_fields(members) {
            let first =
                self.resolver.written_field(id, &field_name(field)).found() == Some(field.at);
            if let FieldKind::Classification { type_name, values } = &field.kind {
                let mut stage_errors = Vec::new();
                if let Some(owner) = owner {
                    stages::bind(
                        owner,
                        values,
                        &type_name.text,
                        self.resolver,
                        self.schema,
                        &mut stage_errors,
                    );
                }
                candidates.push(Candidate {
                    field,
                    type_name,
                    values,
                    root: root.clone(),
                    containers: containers.clone(),
                    first,
                    stage_errors,
                });
            } else if first
                && matches!(
                    field.kind,
                    FieldKind::Collection {
                        collection: Collection::Set,
                        ..
                    }
                )
            {
                containers.push(field);
                self.members(&field.members, root, containers, candidates);
                containers.pop();
            } else {
                self.rejected(&field.members, None, Some(field.at));
            }
        }
        self.rejected(members, owner, None);
    }

    fn rejected(
        &mut self,
        members: &[Member],
        owner: Option<&BlockId>,
        rejected_block: Option<Position>,
    ) {
        for member in members {
            match member {
                Member::Field(field) => {
                    if let Some(origin) = rejected_block {
                        self.fail_field(field, owner, origin);
                    }
                }
                Member::Unrecognized(line) => {
                    for reading in &line.readings {
                        if let Member::Field(field) = reading {
                            self.fail_field(field, owner, line.text.at);
                        }
                    }
                }
                Member::Rule(_) | Member::Unique(_) => {}
            }
        }
    }

    fn fail_field(&mut self, field: &Field, owner: Option<&BlockId>, origin: Position) {
        if let Some(owner) = owner {
            self.resolver.fail_field(owner, field_name(field), origin);
        }
        if let FieldKind::Classification { type_name, values } = &field.kind {
            self.resolver
                .classifications
                .fail(type_name.text.clone(), origin);
            if let Some(owner) = owner {
                self.recovery_links
                    .failed(owner, values, origin, self.resolver);
            }
        } else {
            self.rejected(&field.members, None, Some(origin));
        }
    }

    fn bind_types(
        &mut self,
        mut candidates: Vec<Candidate<'_>>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut failed = std::mem::take(&mut self.resolver.classifications);
        let mut scratch = Vec::new();
        loop {
            // Classifications can be referenced forward, including from the type of
            // an enclosing collection. Start with all possible bindings; each round
            // only removes those whose blocks cannot be kept.
            self.resolver.classifications = failed.clone();
            for candidate in &candidates {
                self.resolver.classifications.bind(
                    candidate.type_name.text.clone(),
                    ClassificationBinding::Written,
                );
            }
            let before = candidates.len();
            candidates.retain(|candidate| {
                let mut types = Types {
                    resolver: self.resolver,
                    schema: self.schema,
                    diagnostics: &mut scratch,
                };
                let lost = candidate
                    .containers
                    .iter()
                    .enumerate()
                    .find(|(index, field)| {
                        if *index == 0
                            && types
                                .resolver
                                .inherited_field(&candidate.root, &field_name(field))
                                .found()
                                .is_some()
                        {
                            return true;
                        }
                        if let FieldKind::Collection {
                            words, singular, ..
                        } = &field.kind
                        {
                            types.diagnostics.clear();
                            types.element(field, words, singular.as_ref()).is_none()
                        } else {
                            false
                        }
                    });
                if let Some((_, field)) = lost {
                    failed.fail(candidate.type_name.text.clone(), field.at);
                }
                lost.is_none()
            });
            if candidates.len() == before {
                break;
            }
        }
        self.resolver.classifications = failed;
        for candidate in candidates {
            let mut found = Vec::new();
            self.classification(candidate.type_name, candidate.values, &mut found);
            found.extend(candidate.stage_errors);
            if candidate.first
                && (!candidate.containers.is_empty()
                    || self
                        .resolver
                        .inherited_field(&candidate.root, &field_name(candidate.field))
                        .found()
                        .is_none())
            {
                diagnostics.extend(found);
            }
        }
    }

    fn classification(
        &mut self,
        type_name: &Name,
        values: &[Name],
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let (distinct, repeated) = distinct(values);
        let name = &type_name.text;
        if let Some(repeated) = repeated {
            diagnostics.push(errors::repeated_classification_value(
                repeated.at,
                name,
                &repeated.text,
            ));
        }
        if let Some(ClassificationBinding::Checked(index)) =
            self.resolver.classifications.get(name).copied().found()
        {
            let known = &self.schema.classifications[index];
            if known.values.len() != distinct.len()
                || !known
                    .values
                    .iter()
                    .all(|value| distinct.iter().any(|written| written.text == *value))
            {
                diagnostics.push(errors::classification_values_differ(type_name.at, name));
            }
        } else {
            if self
                .resolver
                .members
                .get(name)
                .or(|| self.resolver.singletons.get(name))
                .found()
                .is_some()
            {
                diagnostics.push(errors::classification_type_collision(type_name.at, name));
            }
            self.resolver.classifications.bind(
                name.clone(),
                ClassificationBinding::Checked(self.schema.classifications.len()),
            );
            self.schema.classifications.push(ClassificationType {
                name: name.clone(),
                values: distinct.iter().map(|value| value.text.clone()).collect(),
            });
        }
    }
}

fn distinct(values: &[Name]) -> (Vec<&Name>, Option<&Name>) {
    let mut distinct: Vec<&Name> = Vec::new();
    let mut repeated = None;
    for value in values {
        if distinct.iter().any(|known| known.text == value.text) {
            repeated.get_or_insert(value);
        } else {
            distinct.push(value);
        }
    }
    (distinct, repeated)
}
