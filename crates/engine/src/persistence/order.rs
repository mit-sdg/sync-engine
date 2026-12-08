use std::{
    collections::{HashMap, HashSet, VecDeque},
    hash::Hash,
};

use crate::wire::BadInput;

/// A positional edit. The destination is measured after removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderEdit<I = String> {
    pub id: I,
    pub from: Option<usize>,
    pub to: Option<usize>,
}

impl<I: Clone + Eq> OrderEdit<I> {
    pub(crate) fn apply(&self, order: &mut VecDeque<I>) -> Result<(), BadInput> {
        if self.from.is_none() && self.to.is_none() {
            return Err(BadInput::Expected(
                "a sequence order edit with a source or destination",
            ));
        }
        if let Some(from) = self.from
            && order.get(from) != Some(&self.id)
        {
            return Err(BadInput::Expected("sequence member at the source position"));
        }
        if let Some(to) = self.to
            && to > order.len() - usize::from(self.from.is_some())
        {
            return Err(BadInput::Expected("sequence destination in bounds"));
        }
        let removed = self.from.and_then(|from| order.remove(from));
        if let Some(to) = self.to {
            order.insert(to, removed.unwrap_or_else(|| self.id.clone()));
        }
        Ok(())
    }

    pub(crate) fn reversed(self) -> Self {
        Self {
            id: self.id,
            from: self.to,
            to: self.from,
        }
    }
}

pub(crate) struct OrderMembership<I>(HashMap<I, bool>);

impl<I: Eq + Hash> OrderMembership<I> {
    pub(crate) fn new() -> Self {
        Self(HashMap::new())
    }

    pub(crate) fn track(&mut self, id: I, before: impl FnOnce() -> bool) {
        self.0.entry(id).or_insert_with(before);
    }

    pub(crate) fn edit(
        &mut self,
        edit: &OrderEdit<I>,
        before: impl FnOnce() -> bool,
    ) -> Result<(), BadInput>
    where
        I: Clone,
    {
        let present = self.0.entry(edit.id.clone()).or_insert_with(before);
        if *present != edit.from.is_some() {
            return Err(BadInput::Expected(if *present {
                "sequence insertion of an absent member"
            } else {
                "sequence removal or move of a present member"
            }));
        }
        *present = edit.to.is_some();
        Ok(())
    }

    pub(crate) fn finish(self, row_exists: impl Fn(&I) -> bool) -> Result<(), BadInput> {
        if self
            .0
            .into_iter()
            .any(|(id, present)| present != row_exists(&id))
        {
            return Err(BadInput::Expected(
                "sequence edits matching the changed row membership",
            ));
        }
        Ok(())
    }
}

pub(crate) fn check_permutation<I: Eq + Hash>(
    order: impl IntoIterator<Item = I>,
    rows: impl IntoIterator<Item = I>,
) -> Result<(), BadInput> {
    let mut members = HashSet::new();
    if !order.into_iter().all(|id| members.insert(id))
        || !rows.into_iter().all(|id| members.remove(&id))
        || !members.is_empty()
    {
        return Err(BadInput::Expected(
            "sequence order containing every member exactly once",
        ));
    }
    Ok(())
}
