use crate::checked as c;

#[derive(Clone, Default)]
pub(super) struct Env {
    pub locals: Vec<c::Local>,
    pub unbound: Vec<(c::BindingId, c::Site)>,
    proofs: Vec<(Place, Proof)>,
}

#[derive(Clone, PartialEq, Eq)]
struct Place(c::BindingId, Vec<String>);

#[derive(Clone, PartialEq, Eq)]
enum Proof {
    Present,
    Kind(c::Identity),
    NotKind(c::Identity),
    Member(c::Identity),
}

impl Place {
    fn of(expr: &c::Expr) -> Option<Self> {
        match &expr.form {
            c::Expression::Binding(id) => Some(Self(*id, Vec::new())),
            c::Expression::Fields { row, path } => {
                let mut place = Self::of(row)?;
                place.1.extend(path.iter().map(|field| field.name.clone()));
                Some(place)
            }
            _ => None,
        }
    }
}

impl Env {
    pub fn find(&self, name: &str) -> Option<&c::Local> {
        self.locals.iter().find(|local| local.name == name)
    }

    pub fn present(&self, expr: &c::Expr) -> bool {
        self.has(expr, &Proof::Present)
    }

    pub fn member(&self, expr: &c::Expr, identity: &c::Identity) -> bool {
        self.has(expr, &Proof::Member(identity.clone()))
    }

    fn has(&self, expr: &c::Expr, proof: &Proof) -> bool {
        Place::of(expr).is_some_and(|place| self.proofs.contains(&(place, proof.clone())))
    }

    pub fn known_kind(&self, expr: &c::Expr) -> Option<&c::Identity> {
        let place = Place::of(expr)?;
        self.proofs.iter().find_map(|(key, proof)| match proof {
            Proof::Kind(kind) if *key == place => Some(kind),
            _ => None,
        })
    }

    pub fn kinds(&self, expr: &c::Expr, kinds: &mut Vec<c::Identity>) {
        let Some(place) = Place::of(expr) else { return };
        for (key, proof) in &self.proofs {
            if *key == place {
                match proof {
                    Proof::Kind(kind) => kinds.retain(|k| k == kind),
                    Proof::NotKind(kind) => kinds.retain(|k| k != kind),
                    _ => {}
                }
            }
        }
    }

    fn add(&mut self, expr: &c::Expr, proof: Proof) {
        if let Some(mut place) = Place::of(expr) {
            let fact = (place.clone(), proof.clone());
            if !self.proofs.contains(&fact) {
                self.proofs.push(fact);
            }
            if matches!(proof, Proof::Present | Proof::Kind(_) | Proof::Member(_)) {
                loop {
                    let fact = (place.clone(), Proof::Present);
                    if !self.proofs.contains(&fact) {
                        self.proofs.push(fact);
                    }
                    if place.1.pop().is_none() {
                        break;
                    }
                }
            }
        }
    }

    pub fn branch(&mut self, condition: &c::Expr, holds: bool) {
        use c::Expression::*;
        match &condition.form {
            And(parts) if holds => {
                for part in parts {
                    self.branch(part, true);
                }
            }
            Or(parts) if !holds => {
                for part in parts {
                    self.branch(part, false);
                }
            }
            And(parts) | Or(parts) => {
                let mut path = self.clone();
                let mut joined: Option<Self> = None;
                for part in parts {
                    let mut branch = path.clone();
                    branch.branch(part, holds);
                    if let Some(joined) = &mut joined {
                        joined.intersect(&branch);
                    } else {
                        joined = Some(branch);
                    }
                    path.branch(part, !holds);
                }
                if let Some(joined) = joined {
                    self.proofs = joined.proofs;
                }
            }
            Not { count, operand } => self.branch(operand, holds == count.is_multiple_of(2)),
            Presence(op, operand) if holds == (*op == c::PresenceTest::Exists) => {
                self.add(operand, Proof::Present)
            }
            Compare(_, left, right) if holds => {
                self.add(left, Proof::Present);
                self.add(right, Proof::Present);
            }
            Member(value, identity) if holds => self.add(value, Proof::Member(identity.clone())),
            IsKind(value, kind) if holds => self.add(value, Proof::Kind(kind.clone())),
            IsKind(value, kind) => self.add(value, Proof::NotKind(kind.clone())),
            Binding(_) | Fields { .. } if holds => self.add(condition, Proof::Present),
            _ => {}
        }
    }

    pub fn intersect(&mut self, other: &Self) {
        self.proofs.retain(|proof| other.proofs.contains(proof));
    }

    pub fn retain_proofs_from(&mut self, other: &Self) {
        self.proofs = other.proofs.clone();
    }

    pub fn action(&mut self) {
        // An action and its reactions may change any membership fact.
        self.proofs
            .retain(|(_, proof)| !matches!(proof, Proof::Member(_)));
    }
}
