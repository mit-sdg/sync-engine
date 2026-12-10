pub mod values;

include!(concat!(env!("OUT_DIR"), "/tagging.rs"));

use engine::{Ref, Sequence};
use values::Name;

/// A tag catalog and ordered applications to targets.
pub struct Tagging;

impl Actions for Tagging {
    fn create_tag(&self, tx: &mut Tx<'_>, name: Name) -> Result<TagId, CreateTagRefusal> {
        let mut tags = tx.tags();
        if tags.find_by_name(&name).is_some() {
            return Err(CreateTagRefusal::TagAlreadyExists);
        }
        Ok(tags.append(Tag { name }))
    }

    fn add_tag(
        &self,
        tx: &mut Tx<'_>,
        target: Target,
        tag: TagId,
    ) -> Result<Target, AddTagRefusal> {
        let mut targets = tx.targets();
        if let Some(row) = targets.get(target) {
            let mut applied = row.applied().clone();
            if applied.iter().any(|&id| id == tag) {
                return Err(AddTagRefusal::TagAlreadyApplied);
            }
            applied.append(tag);
            targets.set_applied(target, applied);
        } else {
            let mut applied = Sequence::new();
            applied.append(tag);
            targets.set(target, TargetFields { applied });
        }
        Ok(target)
    }

    fn remove_tag(
        &self,
        tx: &mut Tx<'_>,
        target: Target,
        tag: TagId,
    ) -> Result<Target, RemoveTagRefusal> {
        if !remove_application(&mut tx.targets(), target, tag) {
            return Err(RemoveTagRefusal::TagNotApplied);
        }
        Ok(target)
    }

    fn delete_tag(&self, tx: &mut Tx<'_>, tag: TagId) {
        let mut targets = tx.targets();
        let tagged: Vec<_> = targets.by_applied(tag).collect();
        for target in tagged {
            remove_application(&mut targets, target, tag);
        }
        let _ = tx.tags().remove(tag);
    }

    fn clear_target(&self, tx: &mut Tx<'_>, target: Target) -> Target {
        let _ = tx.targets().remove(target);
        target
    }
}

impl Queries for Tagging {
    fn get_tags(&self, tx: &ReadTx<'_>, target: Target) -> Vec<GetTagsRow> {
        let targets = tx.targets();
        let Some(row) = targets.get(target) else {
            return Vec::new();
        };
        let tags = tx.tags();
        row.applied()
            .iter()
            .filter_map(|&tag| {
                Some(GetTagsRow {
                    tag,
                    name: tags.get(tag)?.name().clone(),
                })
            })
            .collect()
    }

    fn get_targets(&self, tx: &ReadTx<'_>, tag: TagId) -> Vec<Target> {
        let mut targets: Vec<_> = tx.targets().by_applied(tag).collect();
        targets.sort_unstable_by_key(|&target| Ref::from(target));
        targets
    }

    fn get_by_name(&self, tx: &ReadTx<'_>, name: Name) -> Option<TagId> {
        tx.tags().find_by_name(&name)
    }

    fn get_all_tags(&self, tx: &ReadTx<'_>) -> Vec<GetAllTagsRow> {
        let tags = tx.tags();
        tags.iter()
            .filter_map(|tag| {
                Some(GetAllTagsRow {
                    tag,
                    name: tags.get(tag)?.name().clone(),
                })
            })
            .collect()
    }
}

fn remove_application(targets: &mut TargetsTx<'_>, target: Target, tag: TagId) -> bool {
    let Some(row) = targets.get(target) else {
        return false;
    };
    let mut applied = row.applied().clone();
    let Some(position) = applied.iter().position(|&id| id == tag) else {
        return false;
    };
    applied.remove(position);
    if applied.is_empty() {
        let _ = targets.remove(target);
    } else {
        targets.set_applied(target, applied);
    }
    true
}
