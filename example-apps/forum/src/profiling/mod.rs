pub mod values;

include!(concat!(env!("OUT_DIR"), "/profiling.rs"));

use std::collections::HashSet;

use engine::Ref;
use values::{Avatar, Bio, DisplayName, Email, Profile};

/// Profile details keyed by user.
pub struct Profiling;

impl Actions for Profiling {
    fn create_profile(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        display_name: DisplayName,
        email: Email,
    ) -> Result<(), CreateProfileRefusal> {
        let mut users = tx.users();
        if users.contains(user) {
            return Err(CreateProfileRefusal::ProfileAlreadyExists);
        }
        users.set(
            user,
            UserFields {
                display_name,
                bio: Bio(String::new()),
                avatar: Avatar(String::new()),
                email,
            },
        );
        Ok(())
    }

    fn set_display_name(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        display_name: DisplayName,
    ) -> Result<(), SetDisplayNameRefusal> {
        let mut users = tx.users();
        if !users.contains(user) {
            return Err(SetDisplayNameRefusal::ProfileNotFound);
        }
        users.set_display_name(user, display_name);
        Ok(())
    }

    fn set_bio(&self, tx: &mut Tx<'_>, user: User, bio: Bio) -> Result<(), SetBioRefusal> {
        let mut users = tx.users();
        if !users.contains(user) {
            return Err(SetBioRefusal::ProfileNotFound);
        }
        users.set_bio(user, bio);
        Ok(())
    }

    fn set_avatar(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        avatar: Avatar,
    ) -> Result<(), SetAvatarRefusal> {
        let mut users = tx.users();
        if !users.contains(user) {
            return Err(SetAvatarRefusal::ProfileNotFound);
        }
        users.set_avatar(user, avatar);
        Ok(())
    }
}

impl Queries for Profiling {
    fn get_profile(&self, tx: &ReadTx<'_>, user: User) -> Option<Profile> {
        let users = tx.users();
        let row = users.get(user)?;
        Some(Profile {
            display_name: row.display_name().clone(),
            bio: row.bio().clone(),
            avatar: row.avatar().clone(),
            email: row.email().clone(),
        })
    }

    fn get_profile_fields(&self, tx: &ReadTx<'_>, user: User) -> Option<GetProfileFieldsRow> {
        let Profile {
            display_name,
            bio,
            avatar,
            email,
        } = self.get_profile(tx, user)?;
        Some(GetProfileFieldsRow {
            display_name,
            bio,
            avatar,
            email,
        })
    }

    fn get_profiles_of(&self, tx: &ReadTx<'_>, users: Vec<User>) -> Vec<GetProfilesOfRow> {
        let profiles = tx.users();
        let mut seen = HashSet::new();
        users
            .into_iter()
            .filter(|&user| seen.insert(user))
            .filter_map(|user| {
                let row = profiles.get(user)?;
                Some(GetProfilesOfRow {
                    user,
                    display_name: row.display_name().clone(),
                    bio: row.bio().clone(),
                    avatar: row.avatar().clone(),
                })
            })
            .collect()
    }
    fn search_display_names(&self, tx: &ReadTx<'_>, query: DisplayName) -> Vec<User> {
        let prefix = query.0.to_lowercase();
        let users = tx.users();
        let mut matches: Vec<_> = users
            .iter()
            .filter_map(|user| {
                let name = users.get(user)?.display_name().0.to_lowercase();
                name.starts_with(&prefix).then_some((name, user))
            })
            .collect();
        matches.sort_unstable_by(|a, b| (&a.0, Ref::from(a.1)).cmp(&(&b.0, Ref::from(b.1))));
        matches.into_iter().take(10).map(|(_, user)| user).collect()
    }
}
