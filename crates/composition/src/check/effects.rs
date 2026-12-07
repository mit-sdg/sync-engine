use super::{Checker, Header};
use crate::{CheckDiagnostic, Kind, checked as c, messages};

pub(super) enum Event {
    Call(CallEvent),
    Error(c::ErrorSource),
}

pub(super) struct CallEvent {
    pub site: c::Site,
    pub target: c::Target,
    pub errors: Vec<c::ErrorSource>,
    pub catches: Vec<String>,
    pub condition: Option<c::Site>,
}

impl Event {
    pub fn action(&self) -> bool {
        matches!(
            self,
            Self::Call(CallEvent {
                target: c::Target::Action(_),
                ..
            })
        )
    }

    pub fn condition(&mut self, site: c::Site) {
        if let Self::Call(call) = self {
            call.condition.get_or_insert(site);
        }
    }

    fn view(&self) -> Option<(c::DeclarationId, c::Site)> {
        match self {
            Self::Call(CallEvent {
                target: c::Target::View(id),
                site,
                ..
            }) => Some((*id, *site)),
            _ => None,
        }
    }
}

impl Checker<'_> {
    pub(super) fn check_effects(&mut self, declarations: &mut [c::Declaration]) {
        let mut summaries = vec![None; declarations.len()];
        let mut active = vec![false; declarations.len()];
        for root in 0..declarations.len() {
            if summaries[root].is_some() || !matches!(self.headers[root], Header::View(_)) {
                continue;
            }
            let mut stack = vec![(root, 0)];
            active[root] = true;
            while let Some((view, next)) = stack.last_mut() {
                if let Some(event) = self.effects[*view].get(*next) {
                    *next += 1;
                    if let Some((id, site)) = event.view() {
                        if active[id.0] {
                            self.diagnostics.push(CheckDiagnostic {
                                file: site.file,
                                diagnostic: messages::error(Kind::RecursiveView, site.at),
                            });
                        } else if summaries[id.0].is_none() {
                            active[id.0] = true;
                            stack.push((id.0, 0));
                        }
                    }
                } else {
                    summaries[*view] = Some(summarize(&self.effects[*view], &summaries));
                    active[*view] = false;
                    stack.pop();
                }
            }
        }
        let names: Vec<_> = declarations
            .iter()
            .map(|declaration| declaration.name.clone())
            .collect();
        for (id, declaration) in declarations.iter_mut().enumerate() {
            for event in &self.effects[id] {
                if let Event::Call(call) = event
                    && let Some(site) = call.condition
                {
                    let errors = propagated(call, &summaries)
                        .iter()
                        .filter(|error| matches!(error.origin, c::ErrorOrigin::NotFound(..)));
                    for error in errors {
                        let name = match &call.target {
                            c::Target::View(id) => names[id.0].clone(),
                            c::Target::Query(query) => format!("{}.{}", query.instance, query.name),
                            _ => continue,
                        };
                        self.diagnostics.push(CheckDiagnostic {
                            file: site.file,
                            diagnostic: messages::condition_not_found(site.at, &name, &error.code),
                        });
                    }
                }
            }
            match &mut declaration.body {
                c::Body::Request(request) => {
                    request.errors = summarize(&self.effects[id], &summaries)
                }
                c::Body::View(view) => view.errors = summaries[id].clone().unwrap_or_default(),
                _ => {}
            }
        }
    }
}

fn summarize(events: &[Event], views: &[Option<Vec<c::ErrorSource>>]) -> Vec<c::ErrorSource> {
    let mut errors = Vec::new();
    for event in events {
        let found = match event {
            Event::Error(error) => std::slice::from_ref(error),
            Event::Call(call) => propagated(call, views),
        };
        for error in found {
            if !errors.contains(error) {
                errors.push(error.clone());
            }
        }
    }
    errors
}

fn propagated<'a>(
    call: &'a CallEvent,
    views: &'a [Option<Vec<c::ErrorSource>>],
) -> &'a [c::ErrorSource] {
    match call.target {
        c::Target::View(id) => views[id.0].as_deref().unwrap_or_default(),
        _ => &call.errors,
    }
}
