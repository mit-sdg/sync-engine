use engine::wire::{BadInput, Shape, Value, Wire, WireCx};
use scrypt::{
    Params, Scrypt,
    password_hash::{PasswordHasher, PasswordVerifier as Verify, phc::PasswordHash},
};

text_values!(Username, Email, Ref);

pub type Count = usize;

#[derive(Clone, Eq, Hash, PartialEq)]
pub struct Password(pub String);

#[derive(Clone, Eq, Hash, PartialEq)]
pub struct PasswordVerifier(String);

impl std::fmt::Debug for Password {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Password([redacted])")
    }
}

impl std::fmt::Debug for PasswordVerifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PasswordVerifier([redacted])")
    }
}

const SALT_BYTES: usize = 16;
const DUMMY: &str =
    "$scrypt$ln=14,r=8,p=1$Zm9ydW0tZHVtbXktc2FsdA$Eja84oAImpyqrT2VolxYPe6yteVhvTDIZ2rWy3S5Xr0";

impl Password {
    pub(super) fn valid_length(&self) -> bool {
        (8..=128).contains(&self.0.encode_utf16().count())
    }

    pub(super) fn derive_verifier(&self, salt: [u8; SALT_BYTES]) -> Option<PasswordVerifier> {
        let scrypt = Scrypt::new_with_params(Params::new(14, 8, 1).ok()?);
        let hash: PasswordHash = scrypt
            .hash_password_with_salt(self.0.as_bytes(), &salt)
            .ok()?;
        Some(PasswordVerifier(hash.to_string()))
    }

    pub(crate) fn matches(&self, verifier: Option<&PasswordVerifier>) -> bool {
        let candidate = verifier.map_or(DUMMY, |verifier| verifier.0.as_str());
        let verified = PasswordHash::new(candidate).is_ok_and(|hash| {
            Scrypt::new()
                .verify_password(self.0.as_bytes(), &hash)
                .is_ok()
        });
        verified && verifier.is_some()
    }
}

impl Wire for Password {
    fn shape() -> Shape {
        Shape::Text
    }

    fn encode(&self, cx: &WireCx) -> Value {
        self.0.encode(cx)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        String::decode(value, cx).map(Self)
    }
}

impl Wire for PasswordVerifier {
    fn shape() -> Shape {
        Shape::Text
    }

    fn encode(&self, cx: &WireCx) -> Value {
        self.0.encode(cx)
    }

    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        let text = String::decode(value, cx)?;
        let invalid = BadInput::Expected("forum password verifier");
        let hash = PasswordHash::new(&text).map_err(|_| invalid.clone())?;
        // Bound verifier cost even when loading a verifier through Wire.
        if hash.algorithm != scrypt::phc::ALG_ID
            || hash.version.is_some()
            || hash.params.as_str() != "ln=14,r=8,p=1"
            || !hash
                .salt
                .is_some_and(|salt| salt.as_ref().len() == SALT_BYTES)
            || !hash.hash.is_some_and(|key| key.len() == 32)
        {
            return Err(invalid);
        }
        Ok(Self(text))
    }
}
