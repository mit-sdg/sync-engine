use std::{collections::BTreeMap, mem};

use crate::Ref;

type Origin = (u32, u32);

const PAGE_SIZE: usize = 1024;

pub(crate) struct IdentitySlots<T> {
    owned: Option<Origin>,
    local: Pages<T>,
    outside: BTreeMap<Origin, Pages<T>>,
    sparse: BTreeMap<Ref, T>,
}

struct Pages<T> {
    directory: Vec<Option<Page<T>>>,
    dense_len: usize,
}

struct Page<T> {
    slots: Box<[Option<T>; PAGE_SIZE]>,
    occupied: u16,
}

impl<T> Default for Pages<T> {
    fn default() -> Self {
        Self {
            directory: Vec::new(),
            dense_len: 0,
        }
    }
}

impl<T> Pages<T> {
    fn get(&self, index: usize) -> Option<&T> {
        let page = self.directory.get(index / PAGE_SIZE)?.as_ref()?;
        page.slots[index % PAGE_SIZE].as_ref()
    }

    fn allocated(&self) -> impl Iterator<Item = (usize, &Page<T>)> {
        self.directory
            .iter()
            .enumerate()
            .filter_map(|(number, page)| Some((number, page.as_ref()?)))
    }

    fn page_for_write(&mut self, index: usize) -> Option<&mut Option<Page<T>>> {
        // Use the previous high-water mark even after freeing pages.
        if index.saturating_sub(self.dense_len) >= PAGE_SIZE {
            return None;
        }
        let len = index.checked_add(1)?;
        let number = index / PAGE_SIZE;
        if number >= self.directory.len() {
            self.directory
                .try_reserve(number + 1 - self.directory.len())
                .ok()?;
            self.directory.resize_with(number + 1, || None);
        }
        let page = &mut self.directory[number];
        if page.is_none() {
            let mut slots = Vec::new();
            slots.try_reserve_exact(PAGE_SIZE).ok()?;
            slots.resize_with(PAGE_SIZE, || None);
            *page = Some(Page {
                slots: slots.into_boxed_slice().try_into().ok()?,
                occupied: 0,
            });
        }
        self.dense_len = self.dense_len.max(len);
        Some(page)
    }

    fn replace(&mut self, index: usize, entry: Option<T>) -> Result<Option<T>, T> {
        let page = if entry.is_some() {
            self.page_for_write(index)
        } else {
            self.directory.get_mut(index / PAGE_SIZE)
        };
        if let Some(page) = page
            && let Some(allocated) = page
        {
            let present = u16::from(entry.is_some());
            let old = mem::replace(&mut allocated.slots[index % PAGE_SIZE], entry);
            allocated.occupied = allocated.occupied + present - u16::from(old.is_some());
            if allocated.occupied == 0 {
                *page = None;
            }
            Ok(old)
        } else {
            entry.map_or(Ok(None), Err)
        }
    }
}

impl<T> IdentitySlots<T> {
    pub(crate) fn new(owned: Option<Ref>) -> Self {
        Self {
            owned: owned.map(origin),
            local: Pages::default(),
            outside: BTreeMap::new(),
            sparse: BTreeMap::new(),
        }
    }

    pub(crate) fn empty_like(&self) -> Self {
        Self {
            owned: self.owned,
            local: Pages::default(),
            outside: BTreeMap::new(),
            sparse: BTreeMap::new(),
        }
    }

    pub(crate) fn get(&self, id: Ref) -> Option<&T> {
        let origin = origin(id);
        let pages = if self.owned == Some(origin) {
            Some(&self.local)
        } else {
            self.outside.get(&origin)
        };
        pages
            .and_then(|pages| pages.get(index(id)?))
            .or_else(|| self.sparse.get(&id))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.sparse.is_empty()
            && self.local.allocated().next().is_none()
            && self
                .outside
                .values()
                .all(|pages| pages.allocated().next().is_none())
    }

    pub(crate) fn ids(&self) -> Vec<Ref> {
        let dense = self
            .owned
            .iter()
            .map(|origin| (origin, &self.local))
            .chain(&self.outside);
        let mut ids = Vec::new();
        for (&(namespace, origin), pages) in dense {
            for (number, page) in pages.allocated() {
                let start = number * PAGE_SIZE;
                for (offset, entry) in page.slots.iter().enumerate() {
                    if entry.is_some()
                        && let Ok(index) = u64::try_from(start + offset)
                        && let Some(number) = index.checked_add(1)
                    {
                        ids.push(Ref {
                            namespace,
                            origin,
                            number,
                        });
                    }
                }
            }
        }
        ids.extend(self.sparse.keys().copied());
        ids.sort_unstable();
        ids
    }

    pub(crate) fn replace(&mut self, id: Ref, entry: Option<T>) -> Option<T> {
        if let Some(old) = self.sparse.remove(&id) {
            if let Some(entry) = entry {
                self.sparse.insert(id, entry);
            }
            return Some(old);
        }
        let origin = origin(id);
        let pages = if self.owned == Some(origin) {
            &mut self.local
        } else if entry.is_some() {
            self.outside.entry(origin).or_default()
        } else {
            self.outside.get_mut(&origin)?
        };
        match index(id) {
            Some(index) => match pages.replace(index, entry) {
                Ok(old) => old,
                Err(entry) => self.sparse.insert(id, entry),
            },
            None => self.sparse.insert(id, entry?),
        }
    }

    #[cfg(test)]
    pub(crate) fn allocated_pages(&self) -> usize {
        self.local.allocated().count()
            + self
                .outside
                .values()
                .map(|pages| pages.allocated().count())
                .sum::<usize>()
    }
}

fn origin(id: Ref) -> Origin {
    (id.namespace, id.origin)
}

fn index(id: Ref) -> Option<usize> {
    usize::try_from(id.number.checked_sub(1)?).ok()
}
