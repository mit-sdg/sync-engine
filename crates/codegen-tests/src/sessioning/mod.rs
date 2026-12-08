pub mod values;

include!(concat!(env!("OUT_DIR"), "/sessioning.rs"));

use values::Token;

pub struct Sessioning;

impl Actions for Sessioning {
    fn start(&self, tx: &mut Tx<'_>, subject: Subject) -> Token {
        let lifetime = tx.limits().get().session_lifetime().0;
        let started_at = tx.now();
        let expires_at = values::Time(started_at.0.saturating_add(lifetime));
        let token = fresh_token(tx.entropy());
        tx.sessions().add(Session {
            subject,
            token: token.clone(),
            started_at,
            expires_at,
        });
        token
    }

    fn refresh(&self, tx: &mut Tx<'_>, token: Token) -> Result<Token, RefreshRefusal> {
        let now = tx.now();
        let mut sessions = tx.sessions();
        let id = sessions
            .find_by_token(&token)
            .ok_or(RefreshRefusal::UnknownToken)?;
        let row = sessions.get(id).ok_or(RefreshRefusal::UnknownToken)?;
        if now >= *row.expires_at() {
            return Err(RefreshRefusal::Expired);
        }
        let token = fresh_token(tx.entropy());
        tx.sessions().set_token(id, token.clone());
        Ok(token)
    }

    fn reset_limits(&self, tx: &mut Tx<'_>) {
        tx.limits().set(Limits {
            session_lifetime: values::Duration(100),
        });
    }

    fn extend_limits(&self, tx: &mut Tx<'_>) {
        tx.limits().set(Limits {
            session_lifetime: values::Duration(200),
        });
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

fn fresh_token(bytes: [u8; 32]) -> Token {
    Token(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
