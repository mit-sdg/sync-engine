use std::collections::VecDeque;
use std::fmt::Write as _;

use crate::checked::{ConceptCall, Site};

use super::super::{add_once, call_name, location};
use super::value::{Origin, Part};

pub(in crate::flow) struct Hint<'a> {
    origin: Origin<'a>,
    site: Site,
    call: &'a ConceptCall,
    part: &'a str,
    further: Vec<&'a ConceptCall>,
}

impl Hint<'_> {
    pub fn description(&self) -> String {
        let mut input = self.origin.input.to_owned();
        for part in &self.origin.path {
            match part {
                Part::Field(field) => {
                    let _ = write!(input, ".{field}");
                }
                Part::Item => input.push_str("[]"),
            }
        }
        let kind = self.origin.kind;
        let mut text = format!(
            "{input} reaches {} ({}) without a test of {}.{} [{}]",
            call_name(self.call),
            self.part,
            kind.instance,
            kind.set,
            location(self.site)
        );
        match self.further.len() {
            0 => {}
            1 => text.push_str(", and 1 call in the reactions it sets off"),
            count => {
                let _ = write!(text, ", and {count} calls in the reactions it sets off");
            }
        }
        text
    }
}

#[derive(Clone, Copy, Default)]
pub(super) enum TriggeredBy {
    #[default]
    Request,
    When(usize),
    After(usize),
}

impl TriggeredBy {
    fn action(self) -> Option<usize> {
        match self {
            Self::Request => None,
            Self::When(id) | Self::After(id) => Some(id),
        }
    }
}

struct Call<'a> {
    parent: TriggeredBy,
    action: &'a ConceptCall,
    site: Site,
    unchecked: Vec<(Origin<'a>, &'a str)>,
    when: Vec<usize>,
    after: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Calls<'a> {
    roots: Vec<usize>,
    calls: Vec<Call<'a>>,
}

impl<'a> Calls<'a> {
    pub fn record(
        &mut self,
        parent: TriggeredBy,
        action: &'a ConceptCall,
        site: Site,
        unchecked: Vec<(Origin<'a>, &'a str)>,
    ) -> usize {
        let id = self.calls.len();
        match parent {
            TriggeredBy::Request => self.roots.push(id),
            TriggeredBy::When(parent) => self.calls[parent].when.push(id),
            TriggeredBy::After(parent) => self.calls[parent].after.push(id),
        }
        self.calls.push(Call {
            parent,
            action,
            site,
            unchecked,
            when: Vec::new(),
            after: Vec::new(),
        });
        id
    }

    pub fn hints(&self) -> Vec<Hint<'a>> {
        let mut found = Vec::<(usize, Hint<'a>)>::new();
        let mut pending: Vec<_> = self.roots.iter().rev().copied().collect();
        let mut after = VecDeque::new();
        while let Some(id) = pending.pop().or_else(|| after.pop_front()) {
            let call = &self.calls[id];
            pending.extend(call.when.iter().rev().copied());
            after.extend(call.after.iter().copied());
            for (origin, part) in &call.unchecked {
                if let Some((first, hint)) = found.iter_mut().find(|(_, h)| h.origin == *origin) {
                    let mut parent = call.parent.action();
                    while let Some(id) = parent {
                        if id == *first {
                            add_once(&mut hint.further, &call.action);
                            break;
                        }
                        parent = self.calls[id].parent.action();
                    }
                } else {
                    found.push((
                        id,
                        Hint {
                            origin: origin.clone(),
                            site: call.site,
                            call: call.action,
                            part,
                            further: Vec::new(),
                        },
                    ));
                }
            }
        }
        found.into_iter().map(|(_, hint)| hint).collect()
    }
}
