pub mod values;

include!(concat!(env!("OUT_DIR"), "/sessioning.rs"));

use std::fmt::Write as _;

use values::{Duration, Time, Token, TokenHash};

pub(crate) const DEFAULT_LIFETIME: Duration = Duration(86_400_000);

/// Sessions identified by secret tokens.
pub struct Sessioning;

impl Actions for Sessioning {
    fn start(&self, tx: &mut Tx<'_>, user: User) -> StartOutput {
        let lifetime = tx.limits().get().session_lifetime().0;
        let expires_at = Time(tx.now().0.saturating_add(lifetime));
        let mut text = String::with_capacity(64);
        for byte in tx.entropy::<32>() {
            let _ = write!(text, "{byte:02x}");
        }
        let token = Token(text);
        let session = tx.sessions().add(Session {
            user,
            token_hash: TokenHash::of(&token.0),
            expires_at,
        });
        StartOutput {
            session,
            token,
            expires_at,
        }
    }

    fn end(&self, tx: &mut Tx<'_>, token: Token) -> Result<(), EndRefusal> {
        let mut sessions = tx.sessions();
        let id = sessions
            .find_by_token_hash(&TokenHash::of(&token.0))
            .ok_or(EndRefusal::SessionNotFound)?;
        let _ = sessions.remove(id);
        Ok(())
    }

    fn expire(&self, tx: &mut Tx<'_>, session: SessionId) -> Result<(), ExpireRefusal> {
        let now = tx.now();
        let mut sessions = tx.sessions();
        let row = sessions
            .get(session)
            .ok_or(ExpireRefusal::SessionNotFound)?;
        if now < *row.expires_at() {
            return Err(ExpireRefusal::SessionNotExpired);
        }
        let _ = sessions.remove(session);
        Ok(())
    }

    fn set_lifetime(&self, tx: &mut Tx<'_>, session_lifetime: Duration) {
        tx.limits().set(Limits { session_lifetime });
    }

    fn end_all_for_user(&self, tx: &mut Tx<'_>, user: User) {
        let mut sessions = tx.sessions();
        let ids: Vec<_> = sessions.by_user(user).collect();
        for id in ids {
            let _ = sessions.remove(id);
        }
    }
}

impl Queries for Sessioning {
    fn get_user(&self, tx: &ReadTx<'_>, token: Token) -> Option<User> {
        let sessions = tx.sessions();
        let row = sessions.get(sessions.find_by_token_hash(&TokenHash::of(&token.0))?)?;
        (tx.now() < *row.expires_at()).then(|| *row.user())
    }

    fn get_expired(&self, tx: &ReadTx<'_>) -> Vec<SessionId> {
        let now = tx.now();
        let sessions = tx.sessions();
        sessions
            .iter()
            .filter(|&id| sessions.get(id).is_some_and(|row| now >= *row.expires_at()))
            .collect()
    }
}
