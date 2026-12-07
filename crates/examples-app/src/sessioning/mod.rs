pub mod values;

include!(concat!(env!("OUT_DIR"), "/sessioning.rs"));

use values::Token;

pub struct Sessioning;

impl Actions for Sessioning {
    fn start(&self, tx: &mut Tx<'_>, subject: Subject) -> Token {
        let mut limits = tx.limits();
        let Ok(limits) = limits.get() else {
            return Token::default();
        };
        let lifetime = limits.session_lifetime().0;
        let started_at = tx.now();
        let expires_at = values::Time(started_at.0.saturating_add(lifetime));
        let mut sessions = tx.sessions();
        let Ok(id) = sessions.reserve() else {
            return Token::default();
        };
        let token = Token::for_session(id);
        sessions.fill(
            id,
            Session {
                subject,
                token,
                started_at,
                expires_at,
            },
        );
        token
    }

    fn refresh(&self, tx: &mut Tx<'_>, token: Token) -> Token {
        let now = tx.now();
        let mut sessions = tx.sessions();
        let Some(id) = sessions.find_by_token(&token) else {
            return token;
        };
        if !sessions.get(id).is_some_and(|row| now < *row.expires_at()) {
            return token;
        }
        let Some(token) = token.next() else {
            let _ = sessions.remove(id);
            return Token::default();
        };
        sessions.set_token(id, token);
        token
    }

    fn end(&self, tx: &mut Tx<'_>, token: Token) {
        let mut sessions = tx.sessions();
        if let Some(id) = sessions.find_by_token(&token) {
            let _ = sessions.remove(id);
        }
    }
}

impl Queries for Sessioning {
    fn current(&self, tx: &ReadTx<'_>, token: Token) -> Option<Subject> {
        let sessions = tx.sessions();
        let row = sessions.get(sessions.find_by_token(&token)?)?;
        (tx.now() < *row.expires_at()).then(|| *row.subject())
    }
}
