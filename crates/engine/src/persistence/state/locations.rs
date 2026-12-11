use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use crate::{Ref, identity::parse_identity, wire::WireCx};

use super::{JournalLocation, SchemaDescription};
use crate::persistence::{Alias, Storage, schema::renamed};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RecordLocation {
    pub(super) file: Arc<PathBuf>,
    pub(super) offset: u64,
    pub(super) sequence: u64,
}

impl RecordLocation {
    pub(super) fn journal_location(&self) -> JournalLocation {
        JournalLocation {
            file: (*self.file).clone(),
            offset: self.offset,
            sequence: self.sequence,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct BlockLocations {
    rows: BTreeMap<String, Vec<(u64, RecordLocation)>>,
    pub(super) singleton: Option<RecordLocation>,
}

impl BlockLocations {
    pub(super) fn record(&mut self, id: &str, location: RecordLocation) {
        if let Some((origin, number)) = parse_identity(id) {
            self.rows
                .entry(origin.into())
                .or_default()
                .push((number, location));
        }
    }
}

/// Writes that survived replay beyond the base.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Locations(BTreeMap<String, BlockLocations>);

impl Locations {
    pub(super) fn insert(&mut self, name: &str, mut block: BlockLocations) {
        for rows in block.rows.values_mut() {
            rows.sort_unstable_by_key(|&(number, _)| number);
        }
        if !block.rows.is_empty() || block.singleton.is_some() {
            self.0.insert(name.into(), block);
        }
    }

    pub(crate) fn write(&self, block: &str, id: Option<&str>) -> Option<JournalLocation> {
        let block = self.0.get(block)?;
        let location = if let Some(id) = id {
            let (origin, number) = parse_identity(id)?;
            find_row(block.rows.get(origin)?, number)?
        } else {
            block.singleton.as_ref()?
        };
        Some(location.journal_location())
    }

    pub(crate) fn locate<'a>(
        &'a self,
        storage: &'a [Storage],
        wire: &'a WireCx,
        schema: &'a SchemaDescription,
        aliases: &'a [Alias<'a>],
    ) -> impl Fn(usize, Option<Ref>) -> Option<JournalLocation> + 'a {
        move |slot, id| {
            let entry = storage
                .iter()
                .find(|entry| entry.slots().next() == Some(slot))?;
            let name = if aliases.is_empty() {
                entry.name()
            } else {
                &schema
                    .blocks
                    .iter()
                    .find(|block| renamed(&block.name, aliases) == entry.name())?
                    .name
            };
            let block = self.0.get(name)?;
            let location = if entry.stores_table() {
                let id = id?;
                block.rows.iter().find_map(|(origin, rows)| {
                    wire.is_origin(id, origin)
                        .then(|| find_row(rows, id.number))
                        .flatten()
                })?
            } else {
                block.singleton.as_ref()?
            };
            Some(location.journal_location())
        }
    }
}

fn find_row(rows: &[(u64, RecordLocation)], number: u64) -> Option<&RecordLocation> {
    let index = rows
        .binary_search_by_key(&number, |&(number, _)| number)
        .ok()?;
    rows.get(index).map(|(_, location)| location)
}
