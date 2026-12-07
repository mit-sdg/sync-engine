pub mod values;

include!(concat!(env!("OUT_DIR"), "/authenticating.rs"));

use engine::wire::{Value, Wire, WireCx};

use values::{Count, Email, Password, Ref, Username};

/// Accounts and password authentication.
pub struct Authenticating {
    wire: WireCx,
}

impl Authenticating {
    /// Uses the application's registered user origins to resolve textual references.
    pub fn new(wire: WireCx) -> Self {
        Self { wire }
    }
}

impl Actions for Authenticating {
    fn register(
        &self,
        tx: &mut Tx<'_>,
        username: Username,
        password: Password,
        email: Email,
    ) -> Result<UserId, RegisterRefusal> {
        if !email.0.contains('@') {
            return Err(RegisterRefusal::InvalidBody);
        }
        if !(3..=32).contains(&username.0.encode_utf16().count()) {
            return Err(RegisterRefusal::UsernameInvalidLength);
        }
        if !well_formed(&username) {
            return Err(RegisterRefusal::UsernameInvalidChars);
        }
        if !password.valid_length() {
            return Err(RegisterRefusal::PasswordInvalidLength);
        }
        if tx.users().find_by_username(&username).is_some() {
            return Err(RegisterRefusal::UsernameTaken);
        }
        let password_verifier = password
            .derive_verifier(tx.entropy())
            .ok_or(RegisterRefusal::VerifierUnavailable)?;
        Ok(tx.users().add(User {
            username,
            password_verifier,
            email,
        }))
    }

    fn authenticate(
        &self,
        tx: &mut Tx<'_>,
        username: Username,
        password: Password,
    ) -> Result<UserId, AuthenticateRefusal> {
        let mut users = tx.users();
        let id = users.find_by_username(&username);
        let row = id.and_then(|id| users.get(id));
        if password.matches(row.as_ref().map(UserView::password_verifier)) {
            return id.ok_or(AuthenticateRefusal::InvalidCredentials);
        }
        Err(AuthenticateRefusal::InvalidCredentials)
    }

    fn change_password(
        &self,
        tx: &mut Tx<'_>,
        user: UserId,
        old_password: Password,
        new_password: Password,
    ) -> Result<UserId, ChangePasswordRefusal> {
        let users = tx.users();
        let row = users.get(user);
        if !old_password.matches(row.as_ref().map(UserView::password_verifier)) {
            return Err(ChangePasswordRefusal::InvalidCredentials);
        }
        if !new_password.valid_length() {
            return Err(ChangePasswordRefusal::PasswordInvalidLength);
        }
        let verifier = new_password
            .derive_verifier(tx.entropy())
            .ok_or(ChangePasswordRefusal::VerifierUnavailable)?;
        tx.users().set_password_verifier(user, verifier);
        Ok(user)
    }
}

impl Queries for Authenticating {
    fn get_by_id(&self, tx: &ReadTx<'_>, user: UserId) -> Option<GetByIdRow> {
        let users = tx.users();
        let row = users.get(user)?;
        Some(GetByIdRow {
            username: row.username().clone(),
            email: row.email().clone(),
        })
    }

    fn get_by_username(&self, tx: &ReadTx<'_>, username: Username) -> Option<UserId> {
        tx.users().find_by_username(&username)
    }

    fn get_user_count(&self, tx: &ReadTx<'_>) -> Count {
        tx.users().iter().count()
    }

    fn search(&self, tx: &ReadTx<'_>, query: Username) -> Vec<SearchRow> {
        let needle = query.0.to_lowercase();
        let users = tx.users();
        let mut rows: Vec<_> = users
            .iter()
            .filter_map(|user| {
                let row = users.get(user)?;
                let username = row.username();
                username
                    .0
                    .to_lowercase()
                    .starts_with(&needle)
                    .then(|| SearchRow {
                        user,
                        username: username.clone(),
                    })
            })
            .collect();
        rows.sort_unstable_by(|a, b| a.username.0.cmp(&b.username.0));
        rows.truncate(10);
        rows
    }

    fn resolve_identity(&self, tx: &ReadTx<'_>, reference: Ref) -> Option<ResolveIdentityRow> {
        let users = tx.users();
        let as_id = UserId::decode(&Value::String(reference.0.clone()), &self.wire).ok();
        let by_id = as_id.filter(|&id| users.contains(id));
        let user = if let Some(user) =
            by_id.or_else(|| users.find_by_username(&Username(reference.0.clone())))
        {
            user
        } else {
            let folded = reference.0.to_lowercase();
            let mut matches = users.iter().filter(|&user| {
                users
                    .get(user)
                    .is_some_and(|row| row.username().0.eq_ignore_ascii_case(&folded))
            });
            let only = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
            only
        };
        Some(ResolveIdentityRow {
            user,
            username: users.get(user)?.username().clone(),
        })
    }
}

fn well_formed(username: &Username) -> bool {
    let mut bytes = username.0.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
