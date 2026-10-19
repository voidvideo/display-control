//! Fixed-length binary transfers, separate from LF-delimited setting replies.
use super::{Catalog, JvcProjector};
use crate::{jvc_codec::Request, CommandEvidence, CommandReceipt, Error, Result};
#[derive(Debug, Clone, Copy)]
pub enum GammaChannel {
    Red,
    Green,
    Blue,
}
impl GammaChannel {
    fn code(self) -> [u8; 2] {
        match self {
            Self::Red => *b"GR",
            Self::Green => *b"GG",
            Self::Blue => *b"GB",
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub enum AlignmentChannel {
    Red,
    Blue,
}
impl AlignmentChannel {
    fn code(self) -> [u8; 2] {
        match self {
            Self::Red => *b"PR",
            Self::Blue => *b"PB",
        }
    }
}
impl JvcProjector {
    fn calibration_supported(&self) -> Result<()> {
        self.check_valid()?;
        match self.information.catalog() {
            Catalog::Commands2015
            | Catalog::Commands2021
            | Catalog::Commands2018
            | Catalog::Commands2024
            | Catalog::Commands2025 => Ok(()),
            Catalog::Unknown => Err(Error::UnsupportedOperation(
                "binary calibration has no acquired catalog definition".into(),
            )),
        }
    }
    /// Read 256 little-endian entries from the currently selected custom gamma bank.
    pub async fn query_gamma(&mut self, channel: GammaChannel) -> Result<[u16; 256]> {
        self.calibration_supported()?;
        let data = self
            .exchange(Request::Binary {
                code: channel.code(),
                payload: None,
                length: 512,
            })
            .await?;
        let mut table = [0; 256];
        for (entry, bytes) in table.iter_mut().zip(data.as_chunks::<2>().0) {
            *entry = u16::from_le_bytes([bytes[0], bytes[1]]);
        }
        self.invalid = false;
        Ok(table)
    }
    /// Writes EEPROM in the currently selected custom gamma bank. Does not select a bank.
    pub async fn set_gamma(
        &mut self,
        channel: GammaChannel,
        table: &[u16; 256],
    ) -> Result<CommandReceipt> {
        self.calibration_supported()?;
        let payload = table.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.exchange(Request::Binary {
            code: channel.code(),
            payload: Some(payload),
            length: 512,
        })
        .await?;
        self.invalid = false;
        Ok(CommandReceipt::new(CommandEvidence::Acknowledged))
    }
    /// Returns the exact 256-byte zone block, including reserved bytes.
    pub async fn query_alignment(&mut self, channel: AlignmentChannel) -> Result<[u8; 256]> {
        self.calibration_supported()?;
        let data = self
            .exchange(Request::Binary {
                code: channel.code(),
                payload: None,
                length: 256,
            })
            .await?;
        let block = data.try_into().map_err(|_| Error::MalformedResponse {
            reason: "alignment block must be 256 bytes".into(),
        })?;
        self.invalid = false;
        Ok(block)
    }
    /// First 242 bytes are 121 horizontal/vertical signed offsets in -31..=31.
    /// Caller preserves the reserved tail from a read; no implicit read/modify/write.
    pub async fn set_alignment(
        &mut self,
        channel: AlignmentChannel,
        block: &[u8; 256],
    ) -> Result<CommandReceipt> {
        self.calibration_supported()?;
        if !block[..242]
            .iter()
            .all(|v| (-31..=31).contains(&(*v as i8)))
        {
            return Err(Error::InvalidArgument(
                "alignment offsets must be -31..=31".into(),
            ));
        }
        self.exchange(Request::Binary {
            code: channel.code(),
            payload: Some(block.to_vec()),
            length: 256,
        })
        .await?;
        self.invalid = false;
        Ok(CommandReceipt::new(CommandEvidence::Acknowledged))
    }
}
