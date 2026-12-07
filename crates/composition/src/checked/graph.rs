use super::{ConceptCall, DeclarationId, Site};

/// The possible calls and triggers of a checked app.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TriggerGraph {
    /// Every instance action, in app and schema declaration order.
    pub actions: Vec<ActionTriggers>,
    /// Every request and reaction, in declaration order.
    pub bodies: Vec<BodyCalls>,
    /// Startup reactions, in name order.
    pub started: Vec<DeclarationId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionTriggers {
    pub action: ConceptCall,
    /// Immediate reactions, in name order.
    pub when: Vec<DeclarationId>,
    /// Reactions recorded for after commit, in name order.
    pub after: Vec<DeclarationId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyCalls {
    pub declaration: DeclarationId,
    /// Call sites in evaluation order, including alternatives.
    pub calls: Vec<ActionSite>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionSite {
    pub action: ConceptCall,
    pub site: Site,
}
