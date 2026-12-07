use super::{Match, Node, TypeId, Types};
use crate::checked::{Identity, Type};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Bounds {
    pub ty: Type,
    lower: Vec<Identity>,
    upper: Option<Vec<Identity>>,
    hints: Vec<Identity>,
}

impl Bounds {
    pub(super) fn new() -> Self {
        Self {
            ty: Type::Identity(Vec::new()),
            lower: Vec::new(),
            upper: None,
            hints: Vec::new(),
        }
    }

    fn restrict(&mut self, kinds: &[Identity]) {
        if let Some(upper) = &mut self.upper {
            upper.retain(|kind| kinds.contains(kind));
        } else {
            self.upper = Some(kinds.to_vec());
        }
    }

    fn solve(&mut self) -> bool {
        if let Some(upper) = &self.upper {
            if upper.is_empty() || !subset(&self.lower, upper) {
                return false;
            }
            self.ty = Type::Identity(upper.clone());
        } else {
            let mut kinds = self.lower.clone();
            extend(&mut kinds, &self.hints);
            self.ty = Type::Identity(kinds);
        }
        true
    }
}

impl Types {
    pub(super) fn identity_constraint(
        &mut self,
        id: TypeId,
        other: TypeId,
        kinds: &[Identity],
        rule: Match,
        actual: bool,
    ) -> bool {
        let mut bounds = match &self.nodes[id.0] {
            Node::InferredIdentity(bounds) => bounds.clone(),
            Node::Variable(literals) if literals.is_empty() => Bounds::new(),
            _ => return false,
        };
        match rule {
            Match::Same => {
                if self.get(id).is_some()
                    && !bounds.hints.is_empty()
                    && bounds.lower.is_empty()
                    && bounds.upper.is_none()
                    && !overlap(kinds, &bounds.hints)
                {
                    return false;
                }
                bounds.restrict(kinds);
                extend(&mut bounds.lower, kinds);
            }
            Match::Pass if actual => bounds.restrict(kinds),
            Match::Pass => extend(&mut bounds.lower, kinds),
            Match::Compare => extend(&mut bounds.hints, kinds),
        }
        if !bounds.solve() {
            return false;
        }
        if rule == Match::Compare
            && !matches!(&bounds.ty, Type::Identity(inferred) if overlap(inferred, kinds))
        {
            return false;
        }
        if rule == Match::Same {
            self.update(id, Node::Link(other));
        } else {
            self.set_bounds(id, bounds);
        }
        true
    }

    pub(super) fn match_identities(
        &mut self,
        actual: TypeId,
        mut a: Bounds,
        expected: TypeId,
        mut b: Bounds,
        how: Match,
    ) -> bool {
        match how {
            Match::Same => {
                if let Some(upper) = &b.upper {
                    a.restrict(upper);
                }
                extend(&mut a.lower, &b.lower);
                extend(&mut a.hints, &b.hints);
                if !a.solve() {
                    return false;
                }
                let (keep, link) = if actual.0 < expected.0 {
                    (actual, expected)
                } else {
                    (expected, actual)
                };
                self.set_bounds(keep, a);
                self.update(link, Node::Link(keep));
                true
            }
            Match::Pass => {
                if let Some(upper) = &b.upper {
                    a.restrict(upper);
                }
                extend(&mut b.lower, &a.lower);
                if a.upper.is_none()
                    && a.lower.is_empty()
                    && a.hints.is_empty()
                    && let Type::Identity(kinds) = &b.ty
                {
                    extend(&mut a.hints, kinds);
                }
                if !a.solve() {
                    return false;
                }
                if let Type::Identity(kinds) = &a.ty {
                    extend(&mut b.hints, kinds);
                }
                if !b.solve() {
                    return false;
                }
                self.set_bounds(actual, a);
                self.set_bounds(expected, b);
                true
            }
            Match::Compare => {
                let (Type::Identity(ak), Type::Identity(bk)) = (&a.ty, &b.ty) else {
                    return false;
                };
                if ak.is_empty() {
                    extend(&mut a.hints, bk);
                } else if bk.is_empty() {
                    extend(&mut b.hints, ak);
                } else {
                    return overlap(ak, bk);
                }
                if !a.solve() || !b.solve() {
                    return false;
                }
                self.set_bounds(actual, a);
                self.set_bounds(expected, b);
                true
            }
        }
    }

    fn set_bounds(&mut self, id: TypeId, bounds: Bounds) {
        if !matches!(&self.nodes[id.0], Node::InferredIdentity(previous) if previous == &bounds) {
            self.update(id, Node::InferredIdentity(bounds));
        }
    }
}

fn extend(target: &mut Vec<Identity>, kinds: &[Identity]) {
    for kind in kinds {
        if !target.contains(kind) {
            target.push(kind.clone());
        }
    }
}

fn subset(a: &[Identity], b: &[Identity]) -> bool {
    a.iter().all(|kind| b.contains(kind))
}

fn overlap(a: &[Identity], b: &[Identity]) -> bool {
    a.iter().any(|kind| b.contains(kind))
}
