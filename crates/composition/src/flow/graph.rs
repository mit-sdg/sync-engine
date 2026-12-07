use std::collections::HashMap;

use crate::{CheckDiagnostic, check::effects::Event, checked::*, messages};

use super::{add_once, call_name, report};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Write<'a> {
    pub reaction: DeclarationId,
    pub site: &'a ActionSite,
}

pub(super) struct Graph {
    pub model: TriggerGraph,
    actions: HashMap<ConceptCall, usize>,
    bodies: HashMap<DeclarationId, usize>,
}

impl Graph {
    pub fn new(
        declarations: &[Declaration],
        app: &app::App,
        concepts: &HashMap<String, concept::schema::Schema>,
        effects: &[Vec<Event>],
    ) -> Self {
        let mut model = TriggerGraph::default();
        let mut actions = HashMap::new();
        let mut bodies = HashMap::new();
        for instance in &app.instances {
            if let Some(schema) = concepts.get(&instance.concept.text) {
                for action in &schema.actions {
                    let action = ConceptCall {
                        instance: instance.name.text.clone(),
                        name: action.name.clone(),
                    };
                    actions.insert(action.clone(), model.actions.len());
                    model.actions.push(ActionTriggers {
                        action,
                        when: Vec::new(),
                        after: Vec::new(),
                    });
                }
            }
        }
        for (index, declaration) in declarations.iter().enumerate() {
            let id = DeclarationId(index);
            if matches!(declaration.body, Body::Request(_) | Body::Reaction(_)) {
                bodies.insert(id, model.bodies.len());
                model.bodies.push(BodyCalls {
                    declaration: id,
                    calls: effects[index]
                        .iter()
                        .filter_map(|event| match event {
                            Event::Call(call) => match &call.target {
                                Target::Action(action) => Some(ActionSite {
                                    action: action.clone(),
                                    site: call.site,
                                }),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect(),
                });
            }
            if let Body::Reaction(reaction) = &declaration.body {
                let triggers = match &reaction.trigger {
                    Trigger::Started => {
                        model.started.push(id);
                        continue;
                    }
                    Trigger::When(triggers) | Trigger::After(triggers) => triggers,
                };
                for trigger in triggers {
                    if let Some(&action) = actions.get(&trigger.action) {
                        let action = &mut model.actions[action];
                        let list = if matches!(reaction.trigger, Trigger::When(_)) {
                            &mut action.when
                        } else {
                            &mut action.after
                        };
                        if !list.contains(&id) {
                            list.push(id);
                        }
                    }
                }
            }
        }
        for list in model
            .actions
            .iter_mut()
            .flat_map(|action| [&mut action.when, &mut action.after])
            .chain([&mut model.started])
        {
            list.sort_by_key(|id| &declarations[id.0].name);
        }
        Self {
            model,
            actions,
            bodies,
        }
    }

    pub fn when(&self, action: &ConceptCall) -> &[DeclarationId] {
        self.actions
            .get(action)
            .map_or(&[], |&index| &self.model.actions[index].when)
    }

    pub fn after(&self, action: &ConceptCall) -> &[DeclarationId] {
        self.actions
            .get(action)
            .map_or(&[], |&index| &self.model.actions[index].after)
    }

    pub fn calls(&self, id: DeclarationId) -> &[ActionSite] {
        self.bodies
            .get(&id)
            .map_or(&[], |&index| &self.model.bodies[index].calls)
    }

    pub fn footprints(
        &self,
        declarations: usize,
        postorder: &[DeclarationId],
    ) -> Vec<Vec<Write<'_>>> {
        let mut footprints = vec![Vec::new(); declarations];
        for &reaction in postorder {
            let mut writes = Vec::new();
            for site in self.calls(reaction) {
                add_once(&mut writes, &Write { reaction, site });
                for id in self.when(&site.action) {
                    for found in &footprints[id.0] {
                        add_once(&mut writes, found);
                    }
                }
            }
            footprints[reaction.0] = writes;
        }
        footprints
    }

    pub fn postorder(
        &self,
        declarations: &[Declaration],
        diagnostics: &mut Vec<CheckDiagnostic>,
    ) -> Option<Vec<DeclarationId>> {
        enum Seen {
            New,
            Active(usize),
            Done,
        }
        let mut seen: Vec<_> = declarations.iter().map(|_| Seen::New).collect();
        let mut order = Vec::new();
        let mut acyclic = true;
        for (root, declaration) in declarations.iter().enumerate() {
            if !matches!(declaration.body, Body::Reaction(_)) || !matches!(seen[root], Seen::New) {
                continue;
            }
            seen[root] = Seen::Active(0);
            let mut stack = vec![(DeclarationId(root), self.edges(DeclarationId(root)))];
            while let Some((from, edges)) = stack.last_mut() {
                if let Some((site, to)) = edges.next() {
                    match seen[to.0] {
                        Seen::Active(start) => {
                            acyclic = false;
                            let names = stack[start..]
                                .iter()
                                .map(|(id, _)| declarations[id.0].name.as_str())
                                .chain([declarations[to.0].name.as_str()])
                                .collect::<Vec<_>>();
                            report(
                                diagnostics,
                                site.site,
                                messages::reaction_cycle(
                                    site.site.at,
                                    &names,
                                    &call_name(&site.action),
                                ),
                            );
                        }
                        Seen::New => {
                            seen[to.0] = Seen::Active(stack.len());
                            stack.push((to, self.edges(to)));
                        }
                        Seen::Done => {}
                    }
                } else {
                    seen[from.0] = Seen::Done;
                    order.push(*from);
                    stack.pop();
                }
            }
        }
        acyclic.then_some(order)
    }

    fn edges(&self, id: DeclarationId) -> impl Iterator<Item = (&ActionSite, DeclarationId)> {
        self.calls(id).iter().flat_map(|site| {
            self.when(&site.action)
                .iter()
                .chain(self.after(&site.action))
                .map(move |&next| (site, next))
        })
    }
}
