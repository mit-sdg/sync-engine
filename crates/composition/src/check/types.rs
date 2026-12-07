mod identities;

use std::collections::{HashMap, HashSet};

use identities::Bounds;

use crate::checked::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LiteralType {
    Text,
    Number(NumberRange),
    Classification(String, Vec<(String, String)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NumberRange {
    Count,
    Time,
    Other,
}

#[derive(Clone)]
enum Node {
    Link(TypeId),
    Variable(Vec<LiteralType>),
    Known(Type),
    InferredIdentity(Bounds),
    Invalid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Match {
    Same,
    Pass,
    Compare,
}

pub(super) struct Types {
    nodes: Vec<Node>,
    known: HashMap<Type, TypeId>,
    classifications: HashSet<TypeId>,
    watermark: usize,
    pub changed: bool,
}

impl Types {
    pub const INVALID: TypeId = TypeId(0);

    pub fn new() -> Self {
        Self {
            nodes: vec![Node::Invalid],
            known: HashMap::new(),
            classifications: HashSet::new(),
            watermark: 0,
            changed: false,
        }
    }

    pub fn begin_pass(&mut self) {
        self.watermark = self.nodes.len();
        self.changed = false;
    }

    fn push(&mut self, node: Node) -> TypeId {
        let id = TypeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    fn update(&mut self, id: TypeId, node: Node) {
        self.changed |= id.0 < self.watermark;
        self.nodes[id.0] = node;
    }

    pub fn variable(&mut self) -> TypeId {
        self.push(Node::Variable(Vec::new()))
    }

    pub fn literal(&mut self, literal: LiteralType) -> TypeId {
        let classification = matches!(literal, LiteralType::Classification(..));
        let id = self.push(Node::Variable(vec![literal]));
        if classification {
            self.classifications.insert(id);
        }
        id
    }

    pub fn known(&mut self, ty: Type) -> TypeId {
        if let Some(id) = self.known.get(&ty) {
            return *id;
        }
        let id = self.push(Node::Known(ty.clone()));
        self.known.insert(ty, id);
        id
    }

    pub fn builtin(&mut self, name: &str) -> TypeId {
        self.known(Type::Value(name.to_owned()))
    }

    pub fn root(&self, mut id: TypeId) -> TypeId {
        while let Node::Link(next) = self.nodes[id.0] {
            id = next;
        }
        id
    }

    pub fn get(&self, id: TypeId) -> Option<&Type> {
        match &self.nodes[self.root(id).0] {
            Node::Known(ty) | Node::InferredIdentity(Bounds { ty, .. }) => Some(ty),
            _ => None,
        }
    }

    pub fn invalid(&self, id: TypeId) -> bool {
        self.root(id) == Self::INVALID
    }

    pub fn unresolved(&self, id: TypeId) -> bool {
        match &self.nodes[self.root(id).0] {
            Node::Variable(literals) => !literals
                .iter()
                .any(|lit| matches!(lit, LiteralType::Classification(..))),
            Node::Known(Type::List { element, .. }) => self.unresolved(element.ty),
            Node::Known(Type::Row { fields, .. }) => {
                fields.iter().any(|f| self.unresolved(f.value.ty))
            }
            _ => false,
        }
    }

    pub fn reject_if_unknown(&mut self, id: TypeId) {
        let id = self.root(id);
        if matches!(self.nodes[id.0], Node::Variable(_)) {
            self.update(id, Node::Link(Self::INVALID));
        }
    }

    pub fn solve_literals(&mut self) {
        for index in 0..self.nodes.len() {
            let Node::Variable(literals) = &self.nodes[index] else {
                continue;
            };
            if let Some(ty) = default_type(literals) {
                let ty = self.known(ty);
                self.update(TypeId(index), Node::Link(ty));
            }
        }
    }

    pub fn match_types(&mut self, actual: TypeId, expected: TypeId, how: Match) -> bool {
        let actual = self.root(actual);
        let expected = self.root(expected);
        if actual == expected || actual == Self::INVALID || expected == Self::INVALID {
            return true;
        }
        match (self.nodes[actual.0].clone(), self.nodes[expected.0].clone()) {
            (Node::Variable(a), Node::Variable(b)) => {
                let (keep, link, mut kept, added) = if actual.0 < expected.0 {
                    (actual, expected, a, b)
                } else {
                    (expected, actual, b, a)
                };
                let len = kept.len();
                for literal in added {
                    if !kept.contains(&literal) {
                        kept.push(literal);
                    }
                }
                if kept.contains(&LiteralType::Text)
                    && kept
                        .iter()
                        .any(|literal| matches!(literal, LiteralType::Number(_)))
                {
                    return false;
                }
                if kept.len() > len {
                    self.update(keep, Node::Variable(kept));
                }
                self.update(link, Node::Link(keep));
                true
            }
            (Node::Variable(_) | Node::InferredIdentity(_), Node::Known(Type::Identity(kinds))) => {
                self.identity_constraint(actual, expected, &kinds, how, true)
            }
            (Node::Known(Type::Identity(kinds)), Node::Variable(_) | Node::InferredIdentity(_)) => {
                self.identity_constraint(expected, actual, &kinds, how, false)
            }
            (Node::InferredIdentity(a), Node::InferredIdentity(b)) => {
                self.match_identities(actual, a, expected, b, how)
            }
            (Node::InferredIdentity(a), Node::Variable(literals)) if literals.is_empty() => {
                self.match_identities(actual, a, expected, Bounds::new(), how)
            }
            (Node::Variable(literals), Node::InferredIdentity(b)) if literals.is_empty() => {
                self.match_identities(actual, Bounds::new(), expected, b, how)
            }
            (Node::InferredIdentity(_), _) | (_, Node::InferredIdentity(_)) => false,
            (Node::Variable(literals), Node::Known(ty)) => {
                self.constrain(actual, literals, expected, &ty)
            }
            (Node::Known(ty), Node::Variable(literals)) => {
                self.constrain(expected, literals, actual, &ty)
            }
            (Node::Known(a), Node::Known(b)) => self.match_known(a, b, how),
            _ => true,
        }
    }

    fn constrain(
        &mut self,
        id: TypeId,
        literals: Vec<LiteralType>,
        other: TypeId,
        ty: &Type,
    ) -> bool {
        if !literals.iter().all(|literal| literal.accepts(ty)) || self.contains(other, id) {
            return false;
        }
        self.update(id, Node::Link(other));
        true
    }

    fn contains(&self, ty: TypeId, var: TypeId) -> bool {
        self.root(ty) == var
            || match self.get(ty) {
                Some(Type::Row { fields, .. }) => {
                    fields.iter().any(|f| self.contains(f.value.ty, var))
                }
                Some(Type::List { element, .. }) => self.contains(element.ty, var),
                _ => false,
            }
    }

    fn match_known(&mut self, actual: Type, expected: Type, how: Match) -> bool {
        match (actual, expected) {
            (Type::Identity(a), Type::Identity(b)) => match how {
                Match::Same => a.len() == b.len() && a.iter().all(|kind| b.contains(kind)),
                Match::Pass => a.iter().all(|kind| b.contains(kind)),
                Match::Compare => a.iter().any(|kind| b.contains(kind)),
            },
            (
                Type::List {
                    element: a,
                    order: ao,
                },
                Type::List {
                    element: b,
                    order: bo,
                },
            ) => {
                (ao == bo || ao == ListOrder::Rows || bo == ListOrder::Rows)
                    && self.match_value(a, b, how)
            }
            (Type::Row { fields: a, .. }, Type::Row { fields: b, .. }) => {
                a.len() == b.len()
                    && a.into_iter().all(|a| {
                        b.iter()
                            .find(|b| b.name == a.name)
                            .is_some_and(|b| self.match_value(a.value, b.value, how))
                    })
            }
            (a, b) => a == b,
        }
    }

    fn match_value(&mut self, actual: Value, expected: Value, how: Match) -> bool {
        (how != Match::Pass
            || actual.presence == Presence::Present
            || expected.presence == Presence::MaybeMissing)
            && self.match_types(actual.ty, expected.ty, how)
    }

    pub fn classification_literal(&self, ty: TypeId) -> bool {
        self.classifications.contains(&ty) || self.ambiguous_classification(ty)
    }

    pub fn ambiguous_classification(&self, ty: TypeId) -> bool {
        matches!(&self.nodes[self.root(ty).0], Node::Variable(literals)
            if literals.iter().any(|lit| matches!(lit, LiteralType::Classification(..))))
    }
}

impl LiteralType {
    pub fn number(spelling: &str) -> Self {
        Self::Number(match spelling.parse::<u64>() {
            Ok(value) if usize::try_from(value).is_ok() => NumberRange::Count,
            Ok(_) => NumberRange::Time,
            Err(_) => NumberRange::Other,
        })
    }

    pub fn accepts(&self, ty: &Type) -> bool {
        match (self, ty) {
            (LiteralType::Text, Type::Value(name)) => {
                !matches!(name.as_str(), "Boolean" | "Count" | "Time")
            }
            (LiteralType::Number(range), Type::Value(name)) => match name.as_str() {
                "Boolean" | "Text" => false,
                "Count" => *range == NumberRange::Count,
                "Time" => *range != NumberRange::Other,
                _ => true,
            },
            (LiteralType::Classification(_, choices), Type::Classification { concept, name }) => {
                choices.iter().any(|(c, n)| c == concept && n == name)
            }
            _ => false,
        }
    }
}

fn default_type(literals: &[LiteralType]) -> Option<Type> {
    match literals.first()? {
        LiteralType::Text if literals.iter().all(|lit| *lit == LiteralType::Text) => {
            Some(Type::Value("Text".into()))
        }
        LiteralType::Number(_)
            if literals
                .iter()
                .all(|lit| matches!(lit, LiteralType::Number(_))) =>
        {
            Some(Type::Value("Count".into()))
        }
        LiteralType::Classification(_, choices) => {
            let mut candidates = choices
                .iter()
                .map(|(concept, name)| Type::Classification {
                    concept: concept.clone(),
                    name: name.clone(),
                })
                .filter(|ty| literals.iter().all(|lit| lit.accepts(ty)));
            let ty = candidates.next()?;
            candidates.next().is_none().then_some(ty)
        }
        _ => None,
    }
}

impl Value {
    pub(super) fn present(ty: TypeId) -> Self {
        Self {
            ty,
            presence: Presence::Present,
        }
    }

    pub(super) fn missing(self) -> bool {
        self.presence == Presence::MaybeMissing
    }

    pub(super) fn maybe(self, missing: bool) -> Self {
        Self {
            presence: if missing {
                Presence::MaybeMissing
            } else {
                Presence::Present
            },
            ..self
        }
    }
}
