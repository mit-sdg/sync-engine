text_values!(DisplayName, Bio, Avatar, Email);

engine::wire_fields! {
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct Profile {
        display_name: DisplayName => required("displayName"),
        bio: Bio => required("bio"),
        avatar: Avatar => required("avatar"),
        email: Email => required("email"),
    }
}
