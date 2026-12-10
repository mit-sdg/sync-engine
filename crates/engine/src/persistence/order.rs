use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

use crate::wire::BadInput;

/// A sequence edit addressed by member identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderEdit<I = String> {
    Append { id: I },
    Move { id: I, before: Option<I> },
    Remove { id: I },
}

impl<I> OrderEdit<I> {
    pub fn id(&self) -> &I {
        match self {
            Self::Append { id } | Self::Move { id, .. } | Self::Remove { id } => id,
        }
    }

    pub(crate) fn check_membership(&self, present: bool) -> Result<(), BadInput> {
        match (self, present) {
            (Self::Append { .. }, true) => {
                Err(BadInput::Expected("sequence insertion of an absent member"))
            }
            (Self::Move { .. } | Self::Remove { .. }, false) => Err(BadInput::Expected(
                "sequence removal or move of a present member",
            )),
            _ => Ok(()),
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
        let present = self.0.entry(edit.id().clone()).or_insert_with(before);
        edit.check_membership(*present)?;
        *present = !matches!(edit, OrderEdit::Remove { .. });
        Ok(())
    }

    pub(crate) fn finish(self, row_exists: impl Fn(&I) -> bool) -> Result<(), I>
    where
        I: Ord,
    {
        self.0
            .into_iter()
            .filter_map(|(id, present)| (present != row_exists(&id)).then_some(id))
            .min()
            .map_or(Ok(()), Err)
    }
}

pub(crate) fn check_permutation<I: Copy + Ord + Hash>(
    order: impl IntoIterator<Item = I>,
    rows: impl IntoIterator<Item = I>,
) -> Result<(), I> {
    let mut members = HashSet::new();
    for id in order {
        if !members.insert(id) {
            return Err(id);
        }
    }
    let missing = rows.into_iter().filter(|id| !members.remove(id)).min();
    missing
        .or_else(|| members.into_iter().min())
        .map_or(Ok(()), Err)
}
