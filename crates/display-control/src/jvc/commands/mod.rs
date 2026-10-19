//! Named, validated commands selected from the acquired catalog.
mod catalog;
mod common;
mod tone;
use super::{Catalog, JvcProjector};
use crate::{jvc_codec::Request, CommandEvidence, CommandReceipt, Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    Number(i16),
    Choice(String),
}
#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub id: &'static str,
    pub wire: &'static str,
}
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Encoding {
    Choice { choices: Vec<Choice> },
    Signed16,
}
#[derive(Debug, Clone, Serialize)]
pub struct CommandDescriptor {
    pub id: &'static str,
    pub code: &'static str,
    pub readable: bool,
    pub writable: bool,
    pub encoding: Encoding,
    pub catalog: Catalog,
}
impl CommandDescriptor {
    fn limit(&self) -> usize {
        match &self.encoding {
            Encoding::Signed16 => 4,
            Encoding::Choice { choices } => choices.iter().map(|v| v.wire.len()).max().unwrap_or(0),
        }
    }
    fn encode(&self, value: SettingValue) -> Result<Vec<u8>> {
        match (&self.encoding, value) {
            (Encoding::Signed16, SettingValue::Number(n)) => {
                Ok(format!("{:04X}", n as u16).into_bytes())
            }
            (Encoding::Choice { choices }, SettingValue::Choice(id)) => choices
                .iter()
                .find(|v| v.id == id)
                .map(|v| v.wire.as_bytes().to_vec())
                .ok_or_else(|| {
                    Error::InvalidArgument(format!("invalid choice for {}: {id}", self.id))
                }),
            (Encoding::Signed16, SettingValue::Choice(_))
            | (Encoding::Choice { .. }, SettingValue::Number(_)) => Err(Error::InvalidArgument(
                format!("wrong value type for {}", self.id),
            )),
        }
    }
    fn decode(&self, data: &[u8]) -> Result<SettingValue> {
        match &self.encoding {
            Encoding::Signed16 => {
                if data.len() != 4 || !data.iter().all(u8::is_ascii_hexdigit) {
                    return Err(Error::MalformedResponse {
                        reason: "expected four hexadecimal ASCII bytes".into(),
                    });
                }
                let text = std::str::from_utf8(data).map_err(|e| Error::MalformedResponse {
                    reason: e.to_string(),
                })?;
                let n = u16::from_str_radix(text, 16).map_err(|e| Error::MalformedResponse {
                    reason: e.to_string(),
                })?;
                Ok(SettingValue::Number(n as i16))
            }
            Encoding::Choice { choices } => choices
                .iter()
                .find(|v| v.wire.as_bytes() == data)
                .map(|v| SettingValue::Choice(v.id.into()))
                .ok_or_else(|| Error::MalformedResponse {
                    reason: format!("unknown {} response: {data:02X?}", self.id),
                }),
        }
    }
}
impl JvcProjector {
    /// Pass through an explicit 16-bit vendor remote code. Key meanings depend on
    /// the remote-code document; this does not infer a key from a model name.
    pub async fn send_remote_code(&mut self, code: u16) -> Result<CommandReceipt> {
        self.exchange(Request::Command {
            code: *b"RC",
            parameter: Vec::new(),
            data: Some(format!("{code:04X}").into_bytes()),
            limit: 0,
        })
        .await?;
        self.invalid = false;
        Ok(CommandReceipt::new(CommandEvidence::Acknowledged))
    }

    /// Documented choices, not live state or proof that a setting is currently available.
    pub fn commands(&self) -> Result<Vec<CommandDescriptor>> {
        self.check_valid()?;
        Ok(catalog::commands(
            self.information.catalog(),
            self.information.identity(),
        ))
    }
    fn command(&self, id: &str) -> Result<CommandDescriptor> {
        self.commands()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| {
                Error::UnsupportedOperation(format!(
                    "{id}: command encoding is not defined for this identity"
                ))
            })
    }
    pub async fn query_setting(&mut self, id: &str) -> Result<SettingValue> {
        let command = self.command(id)?;
        if !command.readable {
            return Err(Error::UnsupportedOperation(format!("{id} is write-only")));
        }
        let response = self
            .exchange(Request::Command {
                code: [command.code.as_bytes()[0], command.code.as_bytes()[1]],
                parameter: command.code.as_bytes()[2..].to_vec(),
                data: None,
                limit: command.limit(),
            })
            .await?;
        let value = command.decode(&response)?;
        self.invalid = false;
        Ok(value)
    }
    /// Set once, then read once. ACK alone never counts as confirmation.
    /// Mismatch is an observable failure; neither the write nor read is retried.
    pub async fn set_setting_verified(
        &mut self,
        id: &str,
        value: SettingValue,
    ) -> Result<CommandReceipt> {
        let command = self.command(id)?;
        if !command.readable {
            return Err(Error::UnsupportedOperation(format!(
                "{id} cannot be read back"
            )));
        }
        let _acknowledged = self.set_setting(id, value.clone()).await?;
        let observed = self.query_setting(id).await?;
        if observed != value {
            return Err(Error::VerificationFailed {
                setting: id.into(),
                expected: format!("{value:?}"),
                observed: format!("{observed:?}"),
            });
        }
        Ok(CommandReceipt::new(CommandEvidence::Confirmed))
    }

    pub async fn set_setting(&mut self, id: &str, value: SettingValue) -> Result<CommandReceipt> {
        let command = self.command(id)?;
        if !command.writable {
            return Err(Error::UnsupportedOperation(format!("{id} is read-only")));
        }
        let data = command.encode(value)?;
        self.exchange(Request::Command {
            code: [command.code.as_bytes()[0], command.code.as_bytes()[1]],
            parameter: command.code.as_bytes()[2..].to_vec(),
            data: Some(data),
            limit: 0,
        })
        .await?;
        self.invalid = false;
        Ok(CommandReceipt::new(CommandEvidence::Acknowledged))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogs_preserve_conflicting_semantics_and_numeric_wire_values() -> Result<()> {
        let old = catalog::commands(Catalog::Commands2015, "ILAFPJ -- XHP3");
        let new = catalog::commands(Catalog::Commands2024, "ILAFPJ -- D8A1");
        let find = |list: Vec<CommandDescriptor>, id| {
            list.into_iter()
                .find(|c| c.id == id)
                .ok_or_else(|| Error::InvalidArgument("missing test descriptor".into()))
        };
        assert_eq!(
            find(old.clone(), "mask")?.decode(b"1")?,
            SettingValue::Choice("custom_2".into())
        );
        assert_eq!(
            find(new, "mask")?.decode(b"1")?,
            SettingValue::Choice("on".into())
        );
        let contrast = find(old, "contrast")?;
        assert_eq!(contrast.encode(SettingValue::Number(-2))?, b"FFFE");
        assert_eq!(contrast.decode(b"FFFD")?, SettingValue::Number(-3));
        assert!(contrast.decode(b"xyz!").is_err());
        assert!(contrast.encode(SettingValue::Choice("20".into())).is_err());
        let shared = catalog::commands(Catalog::Unknown, "unknown");
        assert_eq!(
            find(shared.clone(), "contrast")?.encode(SettingValue::Number(-2))?,
            b"FFFE"
        );
        assert_eq!(
            find(shared.clone(), "picture_mode")?.encode(SettingValue::Choice("user_1".into()))?,
            b"0C"
        );
        assert!(find(shared.clone(), "mask").is_err());
        assert!(find(shared, "color_temperature").is_err());
        Ok(())
    }

    #[test]
    fn documented_families_have_unique_commands_and_constrained_choices() -> Result<()> {
        for (catalog, identity) in [
            (Catalog::Commands2015, "ILAFPJ -- XHP1"),
            (Catalog::Commands2015, "ILAFPJ -- XHP3"),
            (Catalog::Commands2018, "ILAFPJ -- A2B3"),
            (Catalog::Commands2021, "ILAFPJ -- B5A3"),
            (Catalog::Commands2024, "ILAFPJ -- D8A2"),
            (Catalog::Commands2025, "ILAFPJ -- B8A1"),
        ] {
            let commands = catalog::commands(catalog, identity);
            if matches!(
                catalog,
                Catalog::Commands2018 | Catalog::Commands2021 | Catalog::Commands2025
            ) {
                assert!(!commands.iter().any(|c| c.id == "installation_memory_save"));
            }
            let mut ids = std::collections::HashSet::new();
            for command in commands {
                assert!(ids.insert(command.id));
                assert!(matches!(command.code.len(), 2 | 4));
                if let Encoding::Choice { choices } = &command.encoding {
                    assert!(!choices.is_empty());
                    let mut names = std::collections::HashSet::new();
                    let mut wires = std::collections::HashSet::new();
                    for value in choices {
                        assert!(names.insert(value.id));
                        assert!(wires.insert(value.wire));
                    }
                }
                if command.id == "color_temperature"
                    && matches!(identity, "ILAFPJ -- A2B3" | "ILAFPJ -- B5A3")
                {
                    assert!(command
                        .encode(SettingValue::Choice("custom_1".into()))
                        .is_err());
                    assert_eq!(command.encode(SettingValue::Choice("6500k".into()))?, b"02");
                }
            }
        }
        Ok(())
    }
}
