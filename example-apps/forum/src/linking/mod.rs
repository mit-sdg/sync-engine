include!(concat!(env!("OUT_DIR"), "/linking.rs"));

use engine::{Ref, Sequence};

/// Ordered links between typed sources and targets.
pub struct Linking;

impl Actions for Linking {
    fn set_links(&self, tx: &mut Tx<'_>, source: Source, targets: Vec<Target>) -> Source {
        tx.sources().set(
            source,
            SourceFields {
                links: sequence(targets),
            },
        );
        source
    }

    fn clear_links(&self, tx: &mut Tx<'_>, source: Source) -> Source {
        let _ = tx.sources().remove(source);
        source
    }

    fn clear_backlinks(&self, tx: &mut Tx<'_>, target: Target) -> Target {
        let mut sources = tx.sources();
        for source in matching_sources(sources.by_links(target)) {
            if let Some(row) = sources.get(source) {
                let links = sequence(row.links().iter().copied().filter(|&link| link != target));
                sources.set_links(source, links);
            }
        }
        target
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
        matching_sources(tx.sources().by_links(target))
    }
}

fn matching_sources(ids: impl Iterator<Item = Source>) -> Vec<Source> {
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
