#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Duration(pub u64);

/// A deterministic fixture token, not a production credential.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Token(Option<(super::SessionId, u64)>);

impl Token {
    pub(super) fn for_session(id: super::SessionId) -> Self {
        Self(Some((id, 0)))
    }

    pub(super) fn next(self) -> Option<Self> {
        let (id, generation) = self.0?;
        Some(Self(Some((id, generation.checked_add(1)?))))
    }
}

pub use engine::Time;
