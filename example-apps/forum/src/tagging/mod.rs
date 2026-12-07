pub mod values;

include!(concat!(env!("OUT_DIR"), "/tagging.rs"));

use engine::Sequence;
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
        let mut lists = tx.tag_lists();
        if let Some(id) = lists.find_by_target(&target) {
            if let Some(list) = lists.get(id) {
                let mut applied = list.applied().clone();
                if applied.iter().any(|&id| id == tag) {
                    return Err(AddTagRefusal::TagAlreadyApplied);
                }
                applied.append(tag);
                lists.set_applied(id, applied);
            }
        } else {
            let mut applied = Sequence::new();
            applied.append(tag);
            lists.append(TagList { target, applied });
        }
        Ok(target)
    }

    fn remove_tag(
        &self,
        tx: &mut Tx<'_>,
        target: Target,
        tag: TagId,
    ) -> Result<Target, RemoveTagRefusal> {
        let mut lists = tx.tag_lists();
        let id = lists
            .find_by_target(&target)
            .ok_or(RemoveTagRefusal::TagNotApplied)?;
        if !remove_application(&mut lists, id, tag) {
            return Err(RemoveTagRefusal::TagNotApplied);
        }
        Ok(target)
    }

    fn delete_tag(&self, tx: &mut Tx<'_>, tag: TagId) -> TagId {
        let mut lists = tx.tag_lists();
        let ids: Vec<_> = lists.by_applied(tag).collect();
        for id in ids {
            remove_application(&mut lists, id, tag);
        }
        let _ = tx.tags().remove(tag);
        tag
    }

    fn clear_target(&self, tx: &mut Tx<'_>, target: Target) -> Target {
        let mut lists = tx.tag_lists();
        if let Some(id) = lists.find_by_target(&target) {
            let _ = lists.remove(id);
        }
        target
    }
}

impl Queries for Tagging {
    fn get_tags(&self, tx: &ReadTx<'_>, target: Target) -> Vec<GetTagsRow> {
        let lists = tx.tag_lists();
        let Some(list) = lists.find_by_target(&target).and_then(|id| lists.get(id)) else {
            return Vec::new();
        };
        let tags = tx.tags();
        list.applied()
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
        let lists = tx.tag_lists();
        lists
            .by_applied(tag)
            .filter_map(|id| lists.get(id).map(|row| *row.target()))
            .collect()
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

fn remove_application(lists: &mut TagListsTx<'_>, id: TagListId, tag: TagId) -> bool {
    let Some(list) = lists.get(id) else {
        return false;
    };
    let mut applied = list.applied().clone();
    let Some(position) = applied.iter().position(|&id| id == tag) else {
        return false;
    };
    applied.remove(position);
    if applied.is_empty() {
        let _ = lists.remove(id);
    } else {
        lists.set_applied(id, applied);
    }
    true
}
