pub mod values;

include!(concat!(env!("OUT_DIR"), "/sessioning.rs"));

use std::fmt::Write as _;

use values::{Boolean, Time, Token};

const DAY_MILLIS: u64 = 86_400_000;

/// Sessions identified by secret tokens.
pub struct Sessioning;

impl Actions for Sessioning {
    fn start(&self, tx: &mut Tx<'_>, user: User) -> StartOutput {
        let expires_at = Time(tx.now().0.saturating_add(DAY_MILLIS));
        let mut text = String::with_capacity(64);
        for byte in tx.entropy::<32>() {
            let _ = write!(text, "{byte:02x}");
        }
        let session = Token(text);
        let entry = tx.sessions().add(Session {
            user,
            token: session.clone(),
            expires_at,
        });
        StartOutput {
            entry,
            session,
            expires_at,
        }
    }

    fn end(&self, tx: &mut Tx<'_>, session: Token) -> Result<Token, EndRefusal> {
        let mut sessions = tx.sessions();
        let id = sessions
            .find_by_token(&session)
            .ok_or(EndRefusal::SessionNotFound)?;
        let _ = sessions.remove(id);
        Ok(session)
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

    fn end_all_for_user(&self, tx: &mut Tx<'_>, user: User) -> User {
        let mut sessions = tx.sessions();
        let ids: Vec<_> = sessions.by_user(user).collect();
        for id in ids {
            let _ = sessions.remove(id);
        }
        user
    }
}

impl Queries for Sessioning {
    fn get_user(&self, tx: &ReadTx<'_>, session: Token) -> Option<User> {
        let sessions = tx.sessions();
        let row = sessions.get(sessions.find_by_token(&session)?)?;
        (tx.now() < *row.expires_at()).then(|| *row.user())
    }

    fn is_expired(&self, tx: &ReadTx<'_>, session: Token) -> Boolean {
        let sessions = tx.sessions();
        sessions
            .find_by_token(&session)
            .and_then(|id| sessions.get(id))
            .is_some_and(|row| tx.now() >= *row.expires_at())
    }
}
