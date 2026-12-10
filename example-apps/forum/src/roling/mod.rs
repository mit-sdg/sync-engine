pub mod values;

include!(concat!(env!("OUT_DIR"), "/roling.rs"));

use engine::Sequence;

use values::{Boolean, Capability, Name};

/// Named roles and grants in a context.
pub struct Roling;

impl Actions for Roling {
    fn define_role(
        &self,
        tx: &mut Tx<'_>,
        name: Name,
        capabilities: Vec<Capability>,
    ) -> Result<RoleId, DefineRoleRefusal> {
        let mut roles = tx.roles();
        if roles.find_by_name(&name).is_some() {
            return Err(DefineRoleRefusal::RoleAlreadyExists);
        }
        Ok(roles.append(role_with(name, capabilities)))
    }

    fn ensure_role(&self, tx: &mut Tx<'_>, name: Name, capabilities: Vec<Capability>) -> RoleId {
        let mut roles = tx.roles();
        roles
            .find_by_name(&name)
            .unwrap_or_else(|| roles.append(role_with(name, capabilities)))
    }

    fn grant(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        context: Context,
        role: RoleId,
    ) -> Result<GrantId, GrantRefusal> {
        let mut grants = tx.grants();
        if grants
            .find_by_user_and_context_and_role(&user, &context, &role)
            .is_some()
        {
            return Err(GrantRefusal::GrantAlreadyExists);
        }
        Ok(grants.append(Grant {
            user,
            context,
            role,
        }))
    }

    fn ensure_grant(&self, tx: &mut Tx<'_>, user: User, context: Context, role: RoleId) -> GrantId {
        let mut grants = tx.grants();
        grants
            .find_by_user_and_context_and_role(&user, &context, &role)
            .unwrap_or_else(|| {
                grants.append(Grant {
                    user,
                    context,
                    role,
                })
            })
    }

    fn revoke(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        context: Context,
        role: RoleId,
    ) -> Result<(), RevokeRefusal> {
        let mut grants = tx.grants();
        let grant = grants
            .find_by_user_and_context_and_role(&user, &context, &role)
            .ok_or(RevokeRefusal::GrantNotFound)?;
        let _ = grants.remove(grant);
        Ok(())
    }

    fn require_capability(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        context: Context,
        capability: Capability,
    ) -> Result<Boolean, RequireCapabilityRefusal> {
        let held: Vec<_> = {
            let grants = tx.grants();
            grants
                .by_user(user)
                .filter_map(|id| {
                    let grant = grants.get(id)?;
                    (*grant.context() == context).then(|| *grant.role())
                })
                .collect()
        };
        let roles = tx.roles();
        if held
            .into_iter()
            .any(|id| contains_capability(roles.get(id), &capability))
        {
            Ok(Boolean(true))
        } else {
            Err(RequireCapabilityRefusal::Forbidden)
        }
    }
}

impl Queries for Roling {
    fn get_grant(
        &self,
        tx: &ReadTx<'_>,
        user: User,
        context: Context,
        role: RoleId,
    ) -> Option<GrantId> {
        tx.grants()
            .find_by_user_and_context_and_role(&user, &context, &role)
    }

    fn has_capability(
        &self,
        tx: &ReadTx<'_>,
        user: User,
        context: Context,
        capability: Capability,
    ) -> Boolean {
        let grants = tx.grants();
        let roles = tx.roles();
        Boolean(
            grants
                .by_user(user)
                .filter_map(|id| grants.get(id))
                .filter(|grant| *grant.context() == context)
                .any(|grant| contains_capability(roles.get(*grant.role()), &capability)),
        )
    }

    fn has_capability_holder(
        &self,
        tx: &ReadTx<'_>,
        context: Context,
        capability: Capability,
    ) -> Boolean {
        let grants = tx.grants();
        let roles = tx.roles();
        Boolean(
            grants
                .by_context(context)
                .filter_map(|id| grants.get(id))
                .any(|grant| contains_capability(roles.get(*grant.role()), &capability)),
        )
    }

    fn holds_role_named(
        &self,
        tx: &ReadTx<'_>,
        user: User,
        context: Context,
        name: Name,
    ) -> Boolean {
        Boolean(self.get_role_by_name(tx, name).is_some_and(|role| {
            tx.grants()
                .find_by_user_and_context_and_role(&user, &context, &role)
                .is_some()
        }))
    }

    fn get_roles(&self, tx: &ReadTx<'_>, user: User, context: Context) -> Vec<RoleId> {
        let grants = tx.grants();
        grants
            .iter()
            .filter_map(|id| grants.get(id))
            .filter(|grant| *grant.user() == user && *grant.context() == context)
            .map(|grant| *grant.role())
            .collect()
    }

    fn get_contexts_of_role_named(&self, tx: &ReadTx<'_>, user: User, name: Name) -> Vec<Context> {
        let Some(role) = self.get_role_by_name(tx, name) else {
            return Vec::new();
        };
        let grants = tx.grants();
        grants
            .iter()
            .filter_map(|id| grants.get(id))
            .filter(|grant| *grant.user() == user && *grant.role() == role)
            .map(|grant| *grant.context())
            .collect()
    }

    fn get_holders_of_role_named(
        &self,
        tx: &ReadTx<'_>,
        context: Context,
        name: Name,
    ) -> Vec<User> {
        let Some(role) = self.get_role_by_name(tx, name) else {
            return Vec::new();
        };
        let grants = tx.grants();
        grants
            .iter()
            .filter_map(|id| grants.get(id))
            .filter(|grant| *grant.context() == context && *grant.role() == role)
            .map(|grant| *grant.user())
            .collect()
    }

    fn get_role_by_name(&self, tx: &ReadTx<'_>, name: Name) -> Option<RoleId> {
        tx.roles().find_by_name(&name)
    }

    fn get_role_detail(&self, tx: &ReadTx<'_>, role: RoleId) -> Option<GetRoleDetailRow> {
        let roles = tx.roles();
        let row = roles.get(role)?;
        Some(GetRoleDetailRow {
            name: row.name().clone(),
            capabilities: row.capabilities().iter().cloned().collect(),
        })
    }

    fn list_roles(&self, tx: &ReadTx<'_>) -> Vec<ListRolesRow> {
        let roles = tx.roles();
        roles
            .iter()
            .filter_map(|role| {
                let row = roles.get(role)?;
                Some(ListRolesRow {
                    role,
                    name: row.name().clone(),
                    capabilities: row.capabilities().iter().cloned().collect(),
                })
            })
            .collect()
    }
}

fn role_with(name: Name, capabilities: Vec<Capability>) -> Role {
    let mut seq = Sequence::new();
    for capability in capabilities {
        seq.append(capability);
    }
    Role {
        name,
        capabilities: seq,
    }
}

fn contains_capability(role: Option<RoleView<'_>>, capability: &Capability) -> bool {
    role.is_some_and(|row| row.capabilities().iter().any(|stored| stored == capability))
}
