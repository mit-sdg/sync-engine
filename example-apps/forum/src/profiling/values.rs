use engine::wire::{BadInput, Value, Wire, WireCx};

pub use crate::authenticating::values::Email;

text_values!(DisplayName, Bio, Avatar);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Profile {
    pub display_name: DisplayName,
    pub bio: Bio,
    pub avatar: Avatar,
    pub email: Email,
}

impl Wire for Profile {
    fn encode(&self, cx: &WireCx) -> Value {
        Value::Object(vec![
            ("displayName".into(), self.display_name.encode(cx)),
            ("bio".into(), self.bio.encode(cx)),
            ("avatar".into(), self.avatar.encode(cx)),
            ("email".into(), self.email.encode(cx)),
        ])
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        Ok(Self {
            display_name: DisplayName::decode(value.required_field("displayName")?, cx)?,
            bio: Bio::decode(value.required_field("bio")?, cx)?,
            avatar: Avatar::decode(value.required_field("avatar")?, cx)?,
            email: Email::decode(value.required_field("email")?, cx)?,
        })
    }
}
