use crate::{Error, Result};
use serde::{Deserialize, Serialize};

// IDs are opaque to consumers. The scaffold grammar is driver:profile:value.
fn validate(value: &str) -> Result<()> {
    let parts: Vec<_> = value.split(':').collect();
    if parts.len() != 3
        || parts.iter().any(|part| part.is_empty())
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.:".contains(&b))
    {
        return Err(Error::InvalidArgument("ID must be driver:profile:value with nonempty ASCII alphanumeric, _, - or . components".into()));
    }
    Ok(())
}

macro_rules! identifier {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Construct a syntactically valid ID. A backend must also validate ownership.
            pub fn new(value: impl Into<String>) -> Result<Self> {
                let value = value.into();
                validate(&value)?;
                Ok(Self(value))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl TryFrom<String> for $name {
            type Error = Error;
            fn try_from(value: String) -> Result<Self> {
                Self::new(value)
            }
        }
        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}
identifier!(InputId);
identifier!(PictureModeId);
identifier!(LensMemoryId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialization_cannot_bypass_validation() {
        for value in [
            "",
            "cinema",
            "jvc::cinema",
            "jvc:x30:cinema:extra",
            "jvc:x30:bad\n",
        ] {
            assert!(PictureModeId::new(value).is_err());
            let json = serde_json::to_string(value).unwrap_or_else(|e| panic!("{e}"));
            assert!(serde_json::from_str::<PictureModeId>(&json).is_err());
        }
    }
    #[test]
    fn valid_id_survives_serialization() -> Result<()> {
        let id = PictureModeId::new("jvc:x30:cinema")?;
        let json = serde_json::to_string(&id).unwrap_or_else(|e| panic!("{e}"));
        let decoded: PictureModeId = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(decoded, id);
        Ok(())
    }
}
