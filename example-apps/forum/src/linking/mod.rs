include!(concat!(env!("OUT_DIR"), "/linking.rs"));

use engine::{Ref, Sequence};

/// Ordered links between typed sources and targets.
pub struct Linking;

impl Actions for Linking {
    fn set_links(&self, tx: &mut Tx<'_>, source: Source, targets: Vec<Target>) -> Source {
        let links = sequence(targets);
        let mut lists = tx.link_lists();
        if let Some(id) = lists.find_by_source(&source) {
            lists.set_links(id, links);
        } else {
            lists.add(LinkList { source, links });
        }
        source
    }

    fn clear_links(&self, tx: &mut Tx<'_>, source: Source) -> Source {
        let mut lists = tx.link_lists();
        if let Some(id) = lists.find_by_source(&source) {
            let _ = lists.remove(id);
        }
        source
    }

    fn clear_backlinks(&self, tx: &mut Tx<'_>, target: Target) -> Target {
        let mut lists = tx.link_lists();
        let ids = matching_lists(lists.by_links(target));
        for id in ids {
            if let Some(row) = lists.get(id) {
                let links = sequence(row.links().iter().copied().filter(|&link| link != target));
                lists.set_links(id, links);
            }
        }
        target
    }
}

impl Queries for Linking {
    fn get_links(&self, tx: &ReadTx<'_>, source: Source) -> Vec<Target> {
        let lists = tx.link_lists();
        lists
            .find_by_source(&source)
            .and_then(|id| lists.get(id))
            .map(|row| row.links().iter().copied().collect())
            .unwrap_or_default()
    }

    fn get_backlinks(&self, tx: &ReadTx<'_>, target: Target) -> Vec<Source> {
        let lists = tx.link_lists();
        matching_lists(lists.by_links(target))
            .into_iter()
            .filter_map(|id| Some(*lists.get(id)?.source()))
            .collect()
    }
}

fn matching_lists(ids: impl Iterator<Item = LinkListId>) -> Vec<LinkListId> {
    let mut ids: Vec<_> = ids.collect();
    ids.sort_unstable_by_key(|&id| Ref::from(id));
    ids.dedup();
    ids
}

fn sequence(targets: impl IntoIterator<Item = Target>) -> Sequence<Target> {
    let mut links = Sequence::new();
    for target in targets {
        links.append(target);
    }
    links
}
