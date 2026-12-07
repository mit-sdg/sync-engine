include!(concat!(env!("OUT_DIR"), "/hosting.rs"));

use engine::{Failure, Fault, Store};

/// The forum established by startup.
pub struct Hosting(ForumId);

impl Hosting {
    /// Installs Hosting and ensures its required singleton in a startup flow.
    pub fn install(store: &mut Store) -> Result<(State, Self), Fault> {
        let state = State::new(store)?;
        let hosting = store
            .startup(0, 0, |flow| {
                let mut tx = state.tx(flow)?;
                let hosting = Self(tx.forums().reserve());
                hosting.ensure_forum(&mut tx);
                Ok(hosting)
            })
            .map_err(|failure| match failure {
                Failure::Fault(fault) | Failure::Refused(fault) => fault,
            })?;
        Ok((state, hosting))
    }
}

impl Actions for Hosting {
    fn ensure_forum(&self, tx: &mut Tx<'_>) {
        if tx.hosted_forum().get().is_none() {
            tx.forums().fill(self.0);
            tx.hosted_forum().set(self.0);
        }
    }
}

impl Queries for Hosting {
    fn forum(&self, tx: &ReadTx<'_>) -> ForumId {
        tx.hosted_forum().get().unwrap_or(self.0)
    }
}
