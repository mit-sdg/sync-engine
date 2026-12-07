use std::fmt::Write;

use composition::checked as c;

use super::expressions::Body;

pub(super) struct Selection {
    label: String,
    pub levels: usize,
    pub can_skip: bool,
}

impl Selection {
    pub fn new<'a>(label: String, facts: impl Iterator<Item = &'a c::Fact>) -> Self {
        let can_skip = facts
            .map(skips)
            .take_while(Option::is_some)
            .flatten()
            .any(|skips| skips);
        Self {
            label,
            levels: 0,
            can_skip,
        }
    }

    pub fn open(&self, out: &mut String) {
        if self.can_skip {
            let _ = writeln!(out, "'{}: {{", self.label);
        }
    }

    pub fn emit(&mut self, body: &mut Body<'_, '_>, fact: &c::Fact, out: &mut String) {
        let skip = if self.levels == 0 {
            format!("break '{}", self.label)
        } else {
            "continue".into()
        };
        body.fact(fact, &skip, out);
        if matches!(fact.form, c::FactForm::Each(_)) {
            self.levels += 1;
        }
    }

    pub fn close(&self, out: &mut String) {
        for _ in 0..self.levels + usize::from(self.can_skip) {
            out.push_str("}\n");
        }
    }
}

fn skips(fact: &c::Fact) -> Option<bool> {
    match &fact.form {
        c::FactForm::Each(_) => None,
        c::FactForm::Condition(_) => Some(true),
        c::FactForm::Bind(bind) => Some(
            bind.missing == c::Missing::SkipCase
                || bind
                    .pattern
                    .iter()
                    .any(|p| p.missing == c::Missing::SkipCase),
        ),
    }
}
