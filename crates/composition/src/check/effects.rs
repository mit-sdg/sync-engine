use super::{Checker, Header};
use crate::{CheckDiagnostic, Kind, checked as c, flow::Effect, messages};

pub(crate) enum Event {
    Call(CallEvent),
    Error(c::ErrorSource),
}

pub(crate) struct CallEvent {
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
    pub(super) fn check_effects(
        &mut self,
        declarations: &mut [c::Declaration],
    ) -> Vec<c::DeclarationId> {
        let mut view_order = Vec::new();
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
                    view_order.push(c::DeclarationId(*view));
                    active[*view] = false;
                    stack.pop();
                }
            }
        }
        for (id, declaration) in declarations.iter_mut().enumerate() {
            match &mut declaration.body {
                c::Body::Request(request) => {
                    request.errors = summarize(&self.effects[id], &summaries)
                }
                c::Body::View(view) => view.errors = summaries[id].clone().unwrap_or_default(),
                _ => {}
            }
        }
        view_order
    }
}

pub(super) fn condition_warnings(
    declarations: &[c::Declaration],
    effects: &[Vec<Event>],
) -> Vec<((c::Site, String), CheckDiagnostic)> {
    let mut warnings = Vec::new();
    for event in effects.iter().flatten() {
        let Event::Call(call) = event else { continue };
        let Some(site) = call.condition else { continue };
        let (name, errors) = match &call.target {
            c::Target::View(id) => {
                let declaration = &declarations[id.0];
                let c::Body::View(view) = &declaration.body else {
                    continue;
                };
                (declaration.name.clone(), &view.errors)
            }
            c::Target::Query(query) => (format!("{}.{}", query.instance, query.name), &call.errors),
            _ => continue,
        };
        for error in errors {
            if let c::ErrorOrigin::NotFound(_, part, _) = &error.origin {
                warnings.push((
                    (error.site, part.clone()),
                    CheckDiagnostic {
                        file: site.file,
                        diagnostic: messages::condition_not_found(site.at, &name, &error.code),
                    },
                ));
            }
        }
    }
    warnings
}

pub(super) fn flow_effects(effects: &[Vec<Event>]) -> Vec<Vec<Effect<'_>>> {
    effects
        .iter()
        .map(|events| {
            events
                .iter()
                .filter_map(|event| match event {
                    Event::Error(error) => Some(Effect::Error(error)),
                    Event::Call(call) => match &call.target {
                        c::Target::Action(action) => Some(Effect::Action(action, call.site)),
                        _ => None,
                    },
                })
                .collect()
        })
        .collect()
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
