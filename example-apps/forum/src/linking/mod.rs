include!(concat!(env!("OUT_DIR"), "/linking.rs"));

use std::collections::HashSet;

use engine::{Ref, Sequence};

/// Ordered links between typed sources and targets.
pub struct Linking;

impl Actions for Linking {
    fn set_links(&self, tx: &mut Tx<'_>, source: Source, targets: Vec<Target>) {
        tx.sources().set(
            source,
            SourceFields {
                links: sequence(targets),
            },
        );
    }

    fn clear_links(&self, tx: &mut Tx<'_>, source: Source) {
        let _ = tx.sources().remove(source);
    }

    fn clear_backlinks(&self, tx: &mut Tx<'_>, target: Target) {
        let mut sources = tx.sources();
        let mut matching: Vec<_> = matching_sources(sources.by_links(target)).collect();
        matching.sort_unstable_by_key(|&id| Ref::from(id));
        for source in matching {
            if let Some(row) = sources.get(source) {
                let links = sequence(row.links().iter().copied().filter(|&link| link != target));
                sources.set_links(source, links);
            }
        }
    }
}

impl Queries for Linking {
    fn get_links(&self, tx: &ReadTx<'_>, source: Source) -> Vec<Target> {
        tx.sources()
            .get(source)
            .map(|row| row.links().iter().copied().collect())
            .unwrap_or_default()
    }

    fn get_backlinks(&self, tx: &ReadTx<'_>, target: Target) -> Vec<Source> {
        matching_sources(tx.sources().by_links(target)).collect()
    }
}

fn matching_sources(ids: impl Iterator<Item = Source>) -> impl Iterator<Item = Source> {
    let mut seen = HashSet::new();
    ids.filter(move |&id| seen.insert(id))
}

fn sequence(targets: impl IntoIterator<Item = Target>) -> Sequence<Target> {
    let mut links = Sequence::new();
    for target in targets {
        links.append(target);
    }
    links
}
