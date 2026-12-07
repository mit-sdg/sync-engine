use std::collections::VecDeque;
use std::fmt::Write as _;

use crate::checked::{ConceptCall, DeclarationId, Site};

use super::super::{add_once, call_name, location};
use super::value::{Origin, Part, Scope};

pub(in crate::flow) struct Hint<'a> {
    origin: Origin<'a>,
    site: Site,
    call: &'a ConceptCall,
    part: &'a str,
    further: Vec<Site>,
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

#[derive(Default)]
pub(super) struct Reaches<'a> {
    pub hints: Vec<Hint<'a>>,
    pub following: Vec<usize>,
    pub after: VecDeque<(DeclarationId, Scope<'a>, Vec<usize>)>,
}

impl<'a> Reaches<'a> {
    pub fn unchecked(
        &mut self,
        origin: &Origin<'a>,
        call: &'a ConceptCall,
        site: Site,
        part: &'a str,
    ) {
        if let Some(index) = self.hints.iter().position(|hint| &hint.origin == origin) {
            let hint = &mut self.hints[index];
            if self.following.contains(&index) && hint.site != site {
                add_once(&mut hint.further, &site);
            }
        } else {
            self.hints.push(Hint {
                origin: origin.clone(),
                site,
                call,
                part,
                further: Vec::new(),
            });
            self.following.push(self.hints.len() - 1);
        }
    }
}
