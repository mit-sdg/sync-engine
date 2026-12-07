pub mod values;

include!(concat!(env!("OUT_DIR"), "/profiling.rs"));

use std::collections::HashSet;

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
    ) -> Result<User, CreateProfileRefusal> {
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
        Ok(user)
    }

    fn set_display_name(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        display_name: DisplayName,
    ) -> Result<User, SetDisplayNameRefusal> {
        let mut users = tx.users();
        if !users.contains(user) {
            return Err(SetDisplayNameRefusal::ProfileNotFound);
        }
        users.set_display_name(user, display_name);
        Ok(user)
    }

    fn set_bio(&self, tx: &mut Tx<'_>, user: User, bio: Bio) -> Result<User, SetBioRefusal> {
        let mut users = tx.users();
        if !users.contains(user) {
            return Err(SetBioRefusal::ProfileNotFound);
        }
        users.set_bio(user, bio);
        Ok(user)
    }

    fn set_avatar(
        &self,
        tx: &mut Tx<'_>,
        user: User,
        avatar: Avatar,
    ) -> Result<User, SetAvatarRefusal> {
        let mut users = tx.users();
        if !users.contains(user) {
            return Err(SetAvatarRefusal::ProfileNotFound);
        }
        users.set_avatar(user, avatar);
        Ok(user)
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
}
