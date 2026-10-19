use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerTarget {
    On,
    Standby,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerState {
    On,
    Standby,
    Warming,
    Cooling,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandEvidence {
    Sent,
    Acknowledged,
    Confirmed,
}

/// Evidence is not interchangeable with physical completion.
#[must_use = "inspect command evidence before reporting success"]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandReceipt {
    evidence: CommandEvidence,
}
impl CommandReceipt {
    pub fn new(evidence: CommandEvidence) -> Self {
        Self { evidence }
    }
    pub fn evidence(&self) -> CommandEvidence {
        self.evidence
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    Supported,
    Unsupported,
    Unknown,
}

/// Lifecycle is a profile property, not a caller-selected transport optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionLifetime {
    PerExchange,
    Persistent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendStatus {
    Planned,
    Implemented,
}

/// Catalog metadata is not discovery or a hardware support claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackendInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub status: BackendStatus,
}
