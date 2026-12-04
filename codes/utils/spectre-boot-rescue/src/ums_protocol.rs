// SPDX-License-Identifier: GPL-3.0-only
//! Clean-room USB Mass Storage Bulk-Only Transport (BOT 1.0) and SCSI SBC-2/SPC-3 engine.

use std::fmt;
use std::io;

pub const CBW_SIGNATURE: u32 = 0x4342_5355; // "USBC" LE
pub const CSW_SIGNATURE: u32 = 0x5342_5355; // "USBS" LE
pub const CBW_LEN: usize = 31;
pub const CSW_LEN: usize = 13;
pub const CBW_FLAG_DATA_IN: u8 = 0x80;
pub const MAX_USB_CHUNK_BYTES: usize = 64 * 1024;

/// SCSI opcodes handled by [`BotEngine`].
pub mod scsi_op {
    pub const TEST_UNIT_READY: u8 = 0x00;
    pub const REQUEST_SENSE: u8 = 0x03;
    pub const READ_6: u8 = 0x08;
    pub const WRITE_6: u8 = 0x0A;
    pub const INQUIRY: u8 = 0x12;
    pub const MODE_SENSE_6: u8 = 0x1A;
    pub const START_STOP_UNIT: u8 = 0x1B;
    pub const PREVENT_ALLOW_MEDIUM_REMOVAL: u8 = 0x1E;
    pub const READ_FORMAT_CAPACITIES: u8 = 0x23;
    pub const READ_CAPACITY_10: u8 = 0x25;
    pub const READ_10: u8 = 0x28;
    pub const WRITE_10: u8 = 0x2A;
    pub const VERIFY_10: u8 = 0x2F;
    pub const SYNCHRONIZE_CACHE_10: u8 = 0x35;
    pub const MODE_SENSE_10: u8 = 0x5A;
    pub const READ_16: u8 = 0x88;
    pub const WRITE_16: u8 = 0x8A;
    pub const SERVICE_ACTION_IN_16: u8 = 0x9E;
    pub const READ_12: u8 = 0xA8;
    pub const WRITE_12: u8 = 0xAA;
}

/// Service action subcodes for `SERVICE ACTION IN (16)`.
pub const SAI_READ_CAPACITY_16: u8 = 0x10;

/// Data transfer direction declared in a BOT CBW or expected by a SCSI command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataDirection {
    None,
    In,
    Out,
}

/// Error returned when parsing a CBW.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CbwError {
    InvalidLength(usize),
    InvalidSignature(u32),
    NonMeaningful(&'static str),
}

impl fmt::Display for CbwError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength(n) => write!(f, "invalid CBW length {n} (expected {CBW_LEN})"),
            Self::InvalidSignature(sig) => write!(f, "invalid CBW signature 0x{sig:08x}"),
            Self::NonMeaningful(msg) => write!(f, "non-meaningful CBW: {msg}"),
        }
    }
}

impl std::error::Error for CbwError {}

/// Error returned when parsing a CSW.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CswError {
    InvalidLength(usize),
    InvalidSignature(u32),
    InvalidStatus(u8),
}

impl fmt::Display for CswError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength(n) => write!(f, "invalid CSW length {n} (expected {CSW_LEN})"),
            Self::InvalidSignature(sig) => write!(f, "invalid CSW signature 0x{sig:08x}"),
            Self::InvalidStatus(s) => write!(f, "invalid CSW status 0x{s:02x}"),
        }
    }
}

impl std::error::Error for CswError {}

/// USB Mass Storage Bulk-Only Command Block Wrapper (31 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandBlockWrapper {
    pub tag: u32,
    pub data_transfer_len: u32,
    pub flags: u8,
    pub lun: u8,
    pub cb_len: u8,
    pub cdb: [u8; 16],
}

impl CommandBlockWrapper {
    /// Parses a 31-byte BOT Command Block Wrapper with strict validation.
    pub fn parse(buf: &[u8]) -> Result<Self, CbwError> {
        if buf.len() != CBW_LEN {
            return Err(CbwError::InvalidLength(buf.len()));
        }
        let sig = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if sig != CBW_SIGNATURE {
            return Err(CbwError::InvalidSignature(sig));
        }
        let tag = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let data_transfer_len = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let flags = buf[12];
        let lun = buf[13];
        let cb_len = buf[14];

        if (flags & !CBW_FLAG_DATA_IN) != 0 {
            return Err(CbwError::NonMeaningful("reserved flags bits must be zero"));
        }
        if lun >= 16 {
            return Err(CbwError::NonMeaningful("LUN exceeds 4-bit range (0..=15)"));
        }
        if cb_len == 0 || cb_len > 16 {
            return Err(CbwError::NonMeaningful("cb_len must be within 1..=16"));
        }

        let mut cdb = [0u8; 16];
        cdb.copy_from_slice(&buf[15..31]);

        Ok(Self {
            tag,
            data_transfer_len,
            flags,
            lun,
            cb_len,
            cdb,
        })
    }

    /// Encodes the CBW into its 31-byte wire representation.
    pub fn encode(&self) -> [u8; CBW_LEN] {
        let mut out = [0u8; CBW_LEN];
        out[0..4].copy_from_slice(&CBW_SIGNATURE.to_le_bytes());
        out[4..8].copy_from_slice(&self.tag.to_le_bytes());
        out[8..12].copy_from_slice(&self.data_transfer_len.to_le_bytes());
        out[12] = self.flags;
        out[13] = self.lun;
        out[14] = self.cb_len;
        out[15..31].copy_from_slice(&self.cdb);
        out
    }

    /// Returns the host-declared data direction for this CBW.
    pub fn direction(&self) -> DataDirection {
        if self.data_transfer_len == 0 {
            DataDirection::None
        } else if (self.flags & CBW_FLAG_DATA_IN) != 0 {
            DataDirection::In
        } else {
            DataDirection::Out
        }
    }
}

/// BOT Command Status Wrapper status values.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CswStatus {
    Pass = 0,
    Fail = 1,
    PhaseError = 2,
}

impl TryFrom<u8> for CswStatus {
    type Error = CswError;

    fn try_from(val: u8) -> Result<Self, Self::Error> {
        match val {
            0 => Ok(Self::Pass),
            1 => Ok(Self::Fail),
            2 => Ok(Self::PhaseError),
            other => Err(CswError::InvalidStatus(other)),
        }
    }
}

/// USB Mass Storage Bulk-Only Command Status Wrapper (13 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandStatusWrapper {
    pub tag: u32,
    pub data_residue: u32,
    pub status: CswStatus,
}

impl CommandStatusWrapper {
    /// Encodes the CSW into its 13-byte wire representation.
    pub fn encode(&self) -> [u8; CSW_LEN] {
        let mut out = [0u8; CSW_LEN];
        out[0..4].copy_from_slice(&CSW_SIGNATURE.to_le_bytes());
        out[4..8].copy_from_slice(&self.tag.to_le_bytes());
        out[8..12].copy_from_slice(&self.data_residue.to_le_bytes());
        out[12] = self.status as u8;
        out
    }

    /// Parses a 13-byte BOT Command Status Wrapper.
    pub fn parse(buf: &[u8]) -> Result<Self, CswError> {
        if buf.len() != CSW_LEN {
            return Err(CswError::InvalidLength(buf.len()));
        }
        let sig = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if sig != CSW_SIGNATURE {
            return Err(CswError::InvalidSignature(sig));
        }
        let tag = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let data_residue = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let status = CswStatus::try_from(buf[12])?;
        Ok(Self {
            tag,
            data_residue,
            status,
        })
    }
}

/// SCSI fixed-format sense data (18 bytes on wire).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SenseData {
    pub sense_key: u8,
    pub asc: u8,
    pub ascq: u8,
    pub info: Option<u32>,
}

impl SenseData {
    pub const NO_SENSE: Self = Self::new(0x00, 0x00, 0x00);
    pub const NOT_READY: Self = Self::new(0x02, 0x3A, 0x00);
    pub const MEDIUM_ERROR: Self = Self::new(0x03, 0x11, 0x00);
    pub const WRITE_ERROR: Self = Self::new(0x03, 0x0C, 0x02);
    pub const INVALID_COMMAND: Self = Self::new(0x05, 0x20, 0x00);
    pub const LBA_OUT_OF_RANGE: Self = Self::new(0x05, 0x21, 0x00);
    pub const INVALID_FIELD_IN_CDB: Self = Self::new(0x05, 0x24, 0x00);
    pub const LOGICAL_UNIT_NOT_SUPPORTED: Self = Self::new(0x05, 0x25, 0x00);
    pub const MEDIUM_MAY_HAVE_CHANGED: Self = Self::new(0x06, 0x28, 0x00);
    pub const WRITE_PROTECTED: Self = Self::new(0x07, 0x27, 0x00);

    pub const fn new(sense_key: u8, asc: u8, ascq: u8) -> Self {
        Self {
            sense_key,
            asc,
            ascq,
            info: None,
        }
    }

    pub const fn with_info(mut self, info: u32) -> Self {
        self.info = Some(info);
        self
    }

    pub fn is_no_sense(&self) -> bool {
        self.sense_key == 0 && self.asc == 0 && self.ascq == 0
    }

    /// Serializes to standard 18-byte fixed-format SCSI sense data.
    pub fn to_bytes(&self) -> [u8; 18] {
        let mut out = [0u8; 18];
        out[0] = if self.info.is_some() { 0xF0 } else { 0x70 };
        out[2] = self.sense_key & 0x0F;
        if let Some(info) = self.info {
            out[3..7].copy_from_slice(&info.to_be_bytes());
        }
        out[7] = 10; // Additional sense length (18 - 8)
        out[12] = self.asc;
        out[13] = self.ascq;
        out
    }
}

/// Errors produced by a [`LunBackend`].
#[derive(Debug)]
pub enum LunError {
    Io(io::Error),
    OutOfRange,
    ReadOnly,
    NotReady,
    MediumError,
}

impl fmt::Display for LunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "LUN I/O error: {e}"),
            Self::OutOfRange => write!(f, "LBA out of range"),
            Self::ReadOnly => write!(f, "medium is write-protected"),
            Self::NotReady => write!(f, "medium not ready"),
            Self::MediumError => write!(f, "unrecovered medium error"),
        }
    }
}

impl std::error::Error for LunError {}

impl From<io::Error> for LunError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Backing storage abstraction for one SCSI Logical Unit (LUN).
pub trait LunBackend: Send {
    fn block_size(&self) -> u32;
    fn block_count(&self) -> u64;
    fn is_read_only(&self) -> bool;
    fn is_removable(&self) -> bool {
        true
    }
    fn logical_blocks_per_physical_exp(&self) -> u8 {
        0
    }
    fn vendor(&self) -> [u8; 8];
    fn product(&self) -> [u8; 16];
    fn revision(&self) -> [u8; 4];
    fn serial(&self) -> &str {
        "SPECTRE-UMS"
    }
    fn read_blocks(&mut self, lba: u64, buf: &mut [u8]) -> Result<(), LunError>;
    fn write_blocks(&mut self, lba: u64, data: &[u8]) -> Result<(), LunError>;
    fn sync(&mut self) -> Result<(), LunError>;
}

/// Bidirectional USB Bulk-Only transport abstraction.
pub trait UmsTransport {
    fn read_out(&mut self, buf: &mut [u8]) -> io::Result<usize>;
    fn write_in(&mut self, data: &[u8]) -> io::Result<()>;
    fn stall_in(&mut self) -> io::Result<()>;
    fn stall_out(&mut self) -> io::Result<()>;
}

/// Outcome of a single [`BotEngine::step`] invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    Eof,
    Idle,
    Wedged,
    Processed {
        lun: u8,
        opcode: u8,
        status: CswStatus,
        wrote_or_synced: bool,
    },
}

struct LunSlot {
    backend: Box<dyn LunBackend>,
    sense: SenseData,
    unit_attention: Option<SenseData>,
    prevent_removal: bool,
    ejected: bool,
}

impl LunSlot {
    fn new(backend: Box<dyn LunBackend>) -> Self {
        Self {
            backend,
            sense: SenseData::NO_SENSE,
            unit_attention: None,
            prevent_removal: false,
            ejected: false,
        }
    }
}

/// USB Mass Storage Bulk-Only Transport + SCSI SBC-2/SPC-3 state machine.
pub struct BotEngine {
    luns: Vec<LunSlot>,
    wedged_until_reset: bool,
    stall_on_residue: bool,
}

impl BotEngine {
    /// Creates a new BOT engine hosting `luns` (at least 1, at most 16).
    pub fn new(luns: Vec<Box<dyn LunBackend>>) -> Self {
        let slots = luns.into_iter().take(16).map(LunSlot::new).collect();
        Self {
            luns: slots,
            wedged_until_reset: false,
            stall_on_residue: true,
        }
    }

    /// Configures whether short Bulk-IN responses stall the IN endpoint (`true` per BOT 1.0)
    /// or pad remaining host bytes with zeroes (`false`).
    pub fn set_stall_on_residue(&mut self, enable: bool) {
        self.stall_on_residue = enable;
    }

    /// Highest zero-based valid LUN index (`nluns - 1`).
    pub fn max_lun(&self) -> u8 {
        self.luns.len().saturating_sub(1) as u8
    }

    /// Number of configured LUNs.
    pub fn lun_count(&self) -> usize {
        self.luns.len()
    }

    /// Handles USB Mass Storage Bulk-Only Reset (`bRequest = 0xFF`).
    pub fn bulk_only_reset(&mut self) {
        self.wedged_until_reset = false;
        for slot in &mut self.luns {
            slot.sense = SenseData::NO_SENSE;
        }
    }

    /// Sets a pending Unit Attention condition on `lun` (e.g. `MEDIUM_MAY_HAVE_CHANGED`).
    pub fn set_unit_attention(&mut self, lun: usize, sense: SenseData) {
        if let Some(slot) = self.luns.get_mut(lun) {
            slot.unit_attention = Some(sense);
        }
    }

    /// Returns whether the engine is currently wedged awaiting a Bulk-Only Reset.
    pub fn is_wedged(&self) -> bool {
        self.wedged_until_reset
    }

    /// Processes all available commands until `StepOutcome::Eof` or `StepOutcome::Idle`.
    pub fn run_until_eof(&mut self, transport: &mut impl UmsTransport) -> io::Result<usize> {
        let mut count = 0usize;
        loop {
            match self.step(transport)? {
                StepOutcome::Eof | StepOutcome::Idle => break,
                StepOutcome::Wedged => break,
                StepOutcome::Processed { .. } => count += 1,
            }
        }
        Ok(count)
    }

    /// Reads and executes one BOT command transaction from `transport`.
    pub fn step(&mut self, transport: &mut impl UmsTransport) -> io::Result<StepOutcome> {
        let mut cbw_buf = [0u8; CBW_LEN];
        let n = match transport.read_out(&mut cbw_buf) {
            Ok(0) => return Ok(StepOutcome::Eof),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => {
                return Ok(StepOutcome::Idle);
            }
            Err(e) => return Err(e),
        };

        if self.wedged_until_reset {
            return Ok(StepOutcome::Wedged);
        }

        let cbw = match CommandBlockWrapper::parse(&cbw_buf[..n]) {
            Ok(c) => c,
            Err(CbwError::InvalidLength(_)) | Err(CbwError::InvalidSignature(_)) => {
                // BOT 1.0 §6.6.1: stall Bulk-IN and ignore OUT until Bulk-Only Reset.
                self.wedged_until_reset = true;
                let _ = transport.stall_in();
                return Ok(StepOutcome::Wedged);
            }
            Err(CbwError::NonMeaningful(_)) => {
                let _ = transport.stall_in();
                let _ = transport.stall_out();
                return Ok(StepOutcome::Wedged);
            }
        };

        let (status, residue, wrote_or_synced) = self.execute_cbw(&cbw, transport)?;
        let csw = CommandStatusWrapper {
            tag: cbw.tag,
            data_residue: residue,
            status,
        };
        transport.write_in(&csw.encode())?;

        Ok(StepOutcome::Processed {
            lun: cbw.lun,
            opcode: cbw.cdb[0],
            status,
            wrote_or_synced,
        })
    }

    fn execute_cbw(
        &mut self,
        cbw: &CommandBlockWrapper,
        transport: &mut impl UmsTransport,
    ) -> io::Result<(CswStatus, u32, bool)> {
        let lun_idx = cbw.lun as usize;
        let opcode = cbw.cdb[0];
        let h_dir = cbw.direction();
        let h_len = cbw.data_transfer_len;

        if lun_idx >= self.luns.len() {
            return self.handle_unsupported_lun(cbw, transport);
        }

        // Handle pending Unit Attention before non-INQUIRY / non-REQUEST-SENSE commands.
        if opcode != scsi_op::INQUIRY && opcode != scsi_op::REQUEST_SENSE {
            if let Some(ua) = self.luns[lun_idx].unit_attention.take() {
                self.luns[lun_idx].sense = ua;
                let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                return Ok((CswStatus::Fail, residue, false));
            }
        }

        if opcode != scsi_op::REQUEST_SENSE {
            self.luns[lun_idx].sense = SenseData::NO_SENSE;
        }

        match opcode {
            scsi_op::TEST_UNIT_READY => {
                if h_dir != DataDirection::None {
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::PhaseError, residue, false));
                }
                let slot = &mut self.luns[lun_idx];
                if slot.ejected || slot.backend.block_count() == 0 || slot.backend.block_size() == 0 {
                    slot.sense = SenseData::NOT_READY;
                    Ok((CswStatus::Fail, 0, false))
                } else {
                    Ok((CswStatus::Pass, 0, false))
                }
            }

            scsi_op::REQUEST_SENSE => {
                let alloc_len = cbw.cdb[4] as usize;
                let slot = &mut self.luns[lun_idx];
                let sense = if !slot.sense.is_no_sense() {
                    let s = slot.sense;
                    slot.sense = SenseData::NO_SENSE;
                    s
                } else if let Some(ua) = slot.unit_attention.take() {
                    ua
                } else {
                    SenseData::NO_SENSE
                };
                let full = sense.to_bytes();
                let payload = &full[..alloc_len.min(full.len())];
                self.send_in_payload(h_dir, h_len, payload, true, transport)
            }

            scsi_op::INQUIRY => {
                let evpd = (cbw.cdb[1] & 0x01) != 0;
                let page_code = cbw.cdb[2];
                let alloc_len = u16::from_be_bytes([cbw.cdb[3], cbw.cdb[4]]) as usize;
                let slot = &mut self.luns[lun_idx];
                let resp = match build_inquiry_response(slot.backend.as_ref(), evpd, page_code) {
                    Ok(buf) => buf,
                    Err(sense) => {
                        slot.sense = sense;
                        let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                        return Ok((CswStatus::Fail, residue, false));
                    }
                };
                let end = resp.len().min(alloc_len);
                self.send_in_payload(h_dir, h_len, &resp[..end], true, transport)
            }

            scsi_op::MODE_SENSE_6 | scsi_op::MODE_SENSE_10 => {
                let is_10 = opcode == scsi_op::MODE_SENSE_10;
                let pc = (cbw.cdb[2] >> 6) & 0x03;
                let page_code = cbw.cdb[2] & 0x3F;
                let alloc_len = if is_10 {
                    u16::from_be_bytes([cbw.cdb[7], cbw.cdb[8]]) as usize
                } else {
                    cbw.cdb[4] as usize
                };
                let slot = &mut self.luns[lun_idx];
                if pc == 3 {
                    slot.sense = SenseData::INVALID_FIELD_IN_CDB;
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::Fail, residue, false));
                }
                let ro = slot.backend.is_read_only();
                let Some(resp) = build_mode_sense_response(is_10, pc == 1, page_code, ro) else {
                    slot.sense = SenseData::INVALID_FIELD_IN_CDB;
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::Fail, residue, false));
                };
                let end = resp.len().min(alloc_len);
                self.send_in_payload(h_dir, h_len, &resp[..end], true, transport)
            }

            scsi_op::READ_FORMAT_CAPACITIES => {
                let alloc_len = u16::from_be_bytes([cbw.cdb[7], cbw.cdb[8]]) as usize;
                let slot = &self.luns[lun_idx];
                let block_count = slot.backend.block_count().min(u32::MAX as u64) as u32;
                let block_size = slot.backend.block_size();
                let mut resp = [0u8; 12];
                resp[3] = 8;
                resp[4..8].copy_from_slice(&block_count.to_be_bytes());
                let bs_bytes = block_size.to_be_bytes();
                resp[8] = 0x02; // Formatted media
                resp[9] = bs_bytes[1];
                resp[10] = bs_bytes[2];
                resp[11] = bs_bytes[3];
                let end = resp.len().min(alloc_len);
                self.send_in_payload(h_dir, h_len, &resp[..end], true, transport)
            }

            scsi_op::READ_CAPACITY_10 => {
                let lba = u32::from_be_bytes([cbw.cdb[2], cbw.cdb[3], cbw.cdb[4], cbw.cdb[5]]);
                let pmi = cbw.cdb[8];
                let slot = &mut self.luns[lun_idx];
                if pmi > 1 || (pmi == 0 && lba != 0) {
                    slot.sense = SenseData::INVALID_FIELD_IN_CDB;
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::Fail, residue, false));
                }
                let block_count = slot.backend.block_count();
                if block_count == 0 {
                    slot.sense = SenseData::NOT_READY;
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::Fail, residue, false));
                }
                let last_lba = block_count - 1;
                let reported_lba = if block_count > u32::MAX as u64 {
                    u32::MAX
                } else {
                    last_lba as u32
                };
                let mut resp = [0u8; 8];
                resp[0..4].copy_from_slice(&reported_lba.to_be_bytes());
                resp[4..8].copy_from_slice(&slot.backend.block_size().to_be_bytes());
                self.send_in_payload(h_dir, h_len, &resp, true, transport)
            }

            scsi_op::SERVICE_ACTION_IN_16 => {
                let sa = cbw.cdb[1] & 0x1F;
                if sa != SAI_READ_CAPACITY_16 {
                    self.luns[lun_idx].sense = SenseData::INVALID_COMMAND;
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::Fail, residue, false));
                }
                let alloc_len =
                    u32::from_be_bytes([cbw.cdb[10], cbw.cdb[11], cbw.cdb[12], cbw.cdb[13]]) as usize;
                let slot = &mut self.luns[lun_idx];
                let block_count = slot.backend.block_count();
                if block_count == 0 {
                    slot.sense = SenseData::NOT_READY;
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::Fail, residue, false));
                }
                let last_lba = block_count - 1;
                let mut resp = [0u8; 32];
                resp[0..8].copy_from_slice(&last_lba.to_be_bytes());
                resp[8..12].copy_from_slice(&slot.backend.block_size().to_be_bytes());
                resp[13] = slot.backend.logical_blocks_per_physical_exp() & 0x0F;
                let end = resp.len().min(alloc_len);
                self.send_in_payload(h_dir, h_len, &resp[..end], true, transport)
            }

            scsi_op::READ_6 | scsi_op::READ_10 | scsi_op::READ_12 | scsi_op::READ_16 => {
                self.handle_read(lun_idx, &cbw.cdb, h_dir, h_len, transport)
            }

            scsi_op::WRITE_6 | scsi_op::WRITE_10 | scsi_op::WRITE_12 | scsi_op::WRITE_16 => {
                self.handle_write(lun_idx, &cbw.cdb, h_dir, h_len, transport)
            }

            scsi_op::VERIFY_10 => self.handle_verify(lun_idx, &cbw.cdb, h_dir, h_len, transport),

            scsi_op::SYNCHRONIZE_CACHE_10 => {
                if h_dir != DataDirection::None {
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::PhaseError, residue, false));
                }
                let lba = u32::from_be_bytes([cbw.cdb[2], cbw.cdb[3], cbw.cdb[4], cbw.cdb[5]]) as u64;
                let blocks = u16::from_be_bytes([cbw.cdb[7], cbw.cdb[8]]) as u64;
                let slot = &mut self.luns[lun_idx];
                if blocks > 0 && !check_range(lba, blocks, slot.backend.block_count()) {
                    slot.sense = SenseData::LBA_OUT_OF_RANGE;
                    return Ok((CswStatus::Fail, 0, false));
                }
                match slot.backend.sync() {
                    Ok(()) => Ok((CswStatus::Pass, 0, true)),
                    Err(e) => {
                        slot.sense = lun_err_to_sense(&e);
                        Ok((CswStatus::Fail, 0, false))
                    }
                }
            }

            scsi_op::START_STOP_UNIT => {
                if h_dir != DataDirection::None {
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::PhaseError, residue, false));
                }
                let start = (cbw.cdb[4] & 0x01) != 0;
                let loej = (cbw.cdb[4] & 0x02) != 0;
                let slot = &mut self.luns[lun_idx];
                if !start && loej {
                    let _ = slot.backend.sync();
                    if slot.backend.is_removable() {
                        slot.ejected = true;
                    }
                    return Ok((CswStatus::Pass, 0, true));
                }
                if start {
                    slot.ejected = false;
                }
                Ok((CswStatus::Pass, 0, false))
            }

            scsi_op::PREVENT_ALLOW_MEDIUM_REMOVAL => {
                if h_dir != DataDirection::None {
                    let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                    return Ok((CswStatus::PhaseError, residue, false));
                }
                let raw = cbw.cdb[4];
                if (raw & !0x01) != 0 {
                    self.luns[lun_idx].sense = SenseData::INVALID_FIELD_IN_CDB;
                    return Ok((CswStatus::Fail, 0, false));
                }
                let prevent = (raw & 0x01) != 0;
                let slot = &mut self.luns[lun_idx];
                let mut synced = false;
                if !prevent {
                    let _ = slot.backend.sync();
                    synced = true;
                }
                slot.prevent_removal = prevent;
                Ok((CswStatus::Pass, 0, synced))
            }

            _ => {
                self.luns[lun_idx].sense = SenseData::INVALID_COMMAND;
                let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                Ok((CswStatus::Fail, residue, false))
            }
        }
    }

    fn handle_unsupported_lun(
        &mut self,
        cbw: &CommandBlockWrapper,
        transport: &mut impl UmsTransport,
    ) -> io::Result<(CswStatus, u32, bool)> {
        let opcode = cbw.cdb[0];
        let h_dir = cbw.direction();
        let h_len = cbw.data_transfer_len;
        match opcode {
            scsi_op::INQUIRY => {
                let alloc_len = u16::from_be_bytes([cbw.cdb[3], cbw.cdb[4]]) as usize;
                let mut resp = [0u8; 36];
                resp[0] = 0x7F; // Peripheral qualifier 011b (unsupported), device type 1Fh
                resp[2] = 0x05;
                resp[3] = 0x02;
                resp[4] = 31;
                let end = resp.len().min(alloc_len);
                self.send_in_payload(h_dir, h_len, &resp[..end], true, transport)
            }
            scsi_op::REQUEST_SENSE => {
                let alloc_len = cbw.cdb[4] as usize;
                let full = SenseData::LOGICAL_UNIT_NOT_SUPPORTED.to_bytes();
                let end = full.len().min(alloc_len);
                self.send_in_payload(h_dir, h_len, &full[..end], true, transport)
            }
            _ => {
                let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                Ok((CswStatus::Fail, residue, false))
            }
        }
    }

    fn handle_read(
        &mut self,
        lun_idx: usize,
        cdb: &[u8; 16],
        h_dir: DataDirection,
        h_len: u32,
        transport: &mut impl UmsTransport,
    ) -> io::Result<(CswStatus, u32, bool)> {
        let (lba, blocks) = parse_rw_cdb(cdb);
        let slot = &mut self.luns[lun_idx];
        let block_size = slot.backend.block_size() as u64;
        let block_count = slot.backend.block_count();

        if slot.ejected || block_count == 0 || block_size == 0 {
            slot.sense = SenseData::NOT_READY;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        }

        if !check_range(lba, blocks, block_count) || (blocks == 0 && lba >= block_count) {
            slot.sense = SenseData::LBA_OUT_OF_RANGE.with_info(lba.min(u32::MAX as u64) as u32);
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        }

        let Some(total_bytes_u64) = blocks.checked_mul(block_size) else {
            slot.sense = SenseData::LBA_OUT_OF_RANGE;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        };
        if total_bytes_u64 == 0 {
            if h_len == 0 {
                return Ok((CswStatus::Pass, 0, false));
            }
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Pass, residue, false));
        }

        if h_dir == DataDirection::None || h_dir == DataDirection::Out {
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::PhaseError, residue, false));
        }

        let d_len = total_bytes_u64.min(u32::MAX as u64) as u32;
        let phase_error = total_bytes_u64 > h_len as u64;
        let max_bytes = (h_len as u64).min(total_bytes_u64);
        let max_blocks_to_send = max_bytes / block_size;
        let chunk_blocks = (MAX_USB_CHUNK_BYTES as u64 / block_size).max(1);

        let mut sent: u32 = 0;
        let mut cur_lba = lba;
        let mut rem_blocks = max_blocks_to_send;
        let mut scratch = vec![0u8; (chunk_blocks * block_size) as usize];

        while rem_blocks > 0 {
            let n_blocks = rem_blocks.min(chunk_blocks);
            let byte_len = (n_blocks * block_size) as usize;
            if let Err(err) = slot.backend.read_blocks(cur_lba, &mut scratch[..byte_len]) {
                slot.sense = lun_err_to_sense(&err);
                let residue = self.finish_short_in(h_len, sent, transport)?;
                return Ok((CswStatus::Fail, residue, false));
            }
            transport.write_in(&scratch[..byte_len])?;
            sent = sent.saturating_add(byte_len as u32);
            cur_lba += n_blocks;
            rem_blocks -= n_blocks;
        }

        if phase_error {
            // Case 7 (Hi < Di): phase error after transferring host's requested length.
            let _ = d_len;
            return Ok((CswStatus::PhaseError, 0, false));
        }

        if sent < h_len {
            let residue = self.finish_short_in(h_len, sent, transport)?;
            return Ok((CswStatus::Pass, residue, false));
        }
        Ok((CswStatus::Pass, 0, false))
    }

    fn handle_write(
        &mut self,
        lun_idx: usize,
        cdb: &[u8; 16],
        h_dir: DataDirection,
        h_len: u32,
        transport: &mut impl UmsTransport,
    ) -> io::Result<(CswStatus, u32, bool)> {
        let (lba, blocks) = parse_rw_cdb(cdb);
        let fua = cdb[0] != scsi_op::WRITE_6 && (cdb[1] & 0x08) != 0;
        let slot = &mut self.luns[lun_idx];
        let block_size = slot.backend.block_size() as u64;
        let block_count = slot.backend.block_count();

        if slot.ejected || block_count == 0 || block_size == 0 {
            slot.sense = SenseData::NOT_READY;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        }

        if slot.backend.is_read_only() {
            slot.sense = SenseData::WRITE_PROTECTED;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        }

        if !check_range(lba, blocks, block_count) || (blocks == 0 && lba >= block_count) {
            slot.sense = SenseData::LBA_OUT_OF_RANGE.with_info(lba.min(u32::MAX as u64) as u32);
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        }

        let Some(total_bytes_u64) = blocks.checked_mul(block_size) else {
            slot.sense = SenseData::LBA_OUT_OF_RANGE;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        };

        if total_bytes_u64 == 0 {
            if h_len == 0 {
                return Ok((CswStatus::Pass, 0, false));
            }
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Pass, residue, false));
        }

        if h_dir != DataDirection::Out {
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::PhaseError, residue, false));
        }

        if total_bytes_u64 > h_len as u64 {
            // Case 13 (Ho < Do): drain host data and return PhaseError.
            self.drain_out(h_len, transport)?;
            return Ok((CswStatus::PhaseError, 0, false));
        }

        let chunk_blocks = (MAX_USB_CHUNK_BYTES as u64 / block_size).max(1);
        let mut scratch = vec![0u8; (chunk_blocks * block_size) as usize];
        let mut consumed: u32 = 0;
        let mut cur_lba = lba;
        let mut rem_blocks = blocks;

        while rem_blocks > 0 {
            let n_blocks = rem_blocks.min(chunk_blocks);
            let byte_len = (n_blocks * block_size) as usize;
            read_out_exact(transport, &mut scratch[..byte_len])?;
            consumed = consumed.saturating_add(byte_len as u32);
            if let Err(err) = slot.backend.write_blocks(cur_lba, &scratch[..byte_len]) {
                slot.sense = lun_err_to_sense(&err);
                if h_len > consumed {
                    self.drain_out(h_len - consumed, transport)?;
                }
                return Ok((CswStatus::Fail, h_len.saturating_sub(consumed), false));
            }
            cur_lba += n_blocks;
            rem_blocks -= n_blocks;
        }

        if fua {
            let _ = slot.backend.sync();
        }
        if h_len > consumed {
            self.drain_out(h_len - consumed, transport)?;
        }
        Ok((CswStatus::Pass, h_len - consumed, true))
    }

    fn handle_verify(
        &mut self,
        lun_idx: usize,
        cdb: &[u8; 16],
        h_dir: DataDirection,
        h_len: u32,
        transport: &mut impl UmsTransport,
    ) -> io::Result<(CswStatus, u32, bool)> {
        let bytchk = (cdb[1] & 0x02) != 0;
        let lba = u32::from_be_bytes([cdb[2], cdb[3], cdb[4], cdb[5]]) as u64;
        let blocks = u16::from_be_bytes([cdb[7], cdb[8]]) as u64;
        let slot = &mut self.luns[lun_idx];
        let block_size = slot.backend.block_size() as u64;
        let block_count = slot.backend.block_count();

        if slot.ejected || block_count == 0 || block_size == 0 {
            slot.sense = SenseData::NOT_READY;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        }

        if !check_range(lba, blocks, block_count) || (blocks == 0 && lba >= block_count) {
            slot.sense = SenseData::LBA_OUT_OF_RANGE;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        }

        if !bytchk {
            if h_dir != DataDirection::None {
                let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                return Ok((CswStatus::PhaseError, residue, false));
            }
            let chunk_blocks = (MAX_USB_CHUNK_BYTES as u64 / block_size).max(1);
            let mut scratch = vec![0u8; (chunk_blocks * block_size) as usize];
            let mut cur_lba = lba;
            let mut rem = blocks;
            while rem > 0 {
                let n = rem.min(chunk_blocks);
                let byte_len = (n * block_size) as usize;
                if let Err(err) = slot.backend.read_blocks(cur_lba, &mut scratch[..byte_len]) {
                    slot.sense = lun_err_to_sense(&err);
                    return Ok((CswStatus::Fail, 0, false));
                }
                cur_lba += n;
                rem -= n;
            }
            return Ok((CswStatus::Pass, 0, false));
        }

        // BytChk == 1: compare host OUT data against disk.
        let Some(total_bytes) = blocks.checked_mul(block_size) else {
            slot.sense = SenseData::LBA_OUT_OF_RANGE;
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Fail, residue, false));
        };
        if total_bytes == 0 {
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Pass, residue, false));
        }
        if h_dir != DataDirection::Out {
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::PhaseError, residue, false));
        }
        if total_bytes > h_len as u64 {
            self.drain_out(h_len, transport)?;
            return Ok((CswStatus::PhaseError, 0, false));
        }

        let chunk_blocks = (MAX_USB_CHUNK_BYTES as u64 / block_size).max(1);
        let mut disk_buf = vec![0u8; (chunk_blocks * block_size) as usize];
        let mut host_buf = vec![0u8; (chunk_blocks * block_size) as usize];
        let mut consumed: u32 = 0;
        let mut cur_lba = lba;
        let mut rem = blocks;
        let mut mismatch = false;
        while rem > 0 {
            let n = rem.min(chunk_blocks);
            let byte_len = (n * block_size) as usize;
            read_out_exact(transport, &mut host_buf[..byte_len])?;
            consumed = consumed.saturating_add(byte_len as u32);
            if !mismatch {
                if let Err(err) = slot.backend.read_blocks(cur_lba, &mut disk_buf[..byte_len]) {
                    slot.sense = lun_err_to_sense(&err);
                    if h_len > consumed {
                        self.drain_out(h_len - consumed, transport)?;
                    }
                    return Ok((CswStatus::Fail, h_len - consumed, false));
                }
                if disk_buf[..byte_len] != host_buf[..byte_len] {
                    slot.sense = SenseData::new(0x0E, 0x1D, 0x00); // MISCOMPARE
                    mismatch = true;
                }
            }
            cur_lba += n;
            rem -= n;
        }
        if h_len > consumed {
            self.drain_out(h_len - consumed, transport)?;
        }
        if mismatch {
            Ok((CswStatus::Fail, h_len - consumed, false))
        } else {
            Ok((CswStatus::Pass, h_len - consumed, false))
        }
    }

    fn send_in_payload(
        &self,
        h_dir: DataDirection,
        h_len: u32,
        payload: &[u8],
        allow_truncation_to_host: bool,
        transport: &mut impl UmsTransport,
    ) -> io::Result<(CswStatus, u32, bool)> {
        if payload.is_empty() {
            let residue = self.abort_data_phase(h_dir, h_len, transport)?;
            return Ok((CswStatus::Pass, residue, false));
        }
        match h_dir {
            DataDirection::None | DataDirection::Out => {
                let residue = self.abort_data_phase(h_dir, h_len, transport)?;
                Ok((CswStatus::PhaseError, residue, false))
            }
            DataDirection::In => {
                let to_send = payload.len().min(h_len as usize);
                if to_send > 0 {
                    transport.write_in(&payload[..to_send])?;
                }
                let phase_err = !allow_truncation_to_host && payload.len() > h_len as usize;
                let residue = if h_len as usize > to_send {
                    self.finish_short_in(h_len, to_send as u32, transport)?
                } else {
                    0
                };
                let status = if phase_err {
                    CswStatus::PhaseError
                } else {
                    CswStatus::Pass
                };
                Ok((status, residue, false))
            }
        }
    }

    fn finish_short_in(
        &self,
        h_len: u32,
        sent: u32,
        transport: &mut impl UmsTransport,
    ) -> io::Result<u32> {
        let residue = h_len.saturating_sub(sent);
        if residue > 0 {
            if self.stall_on_residue {
                let _ = transport.stall_in();
            } else {
                self.pad_in_zeros(residue, transport)?;
            }
        }
        Ok(residue)
    }

    fn pad_in_zeros(&self, mut rem: u32, transport: &mut impl UmsTransport) -> io::Result<()> {
        let zeros = [0u8; 4096];
        while rem > 0 {
            let chunk = (rem as usize).min(zeros.len());
            transport.write_in(&zeros[..chunk])?;
            rem -= chunk as u32;
        }
        Ok(())
    }

    fn abort_data_phase(
        &self,
        h_dir: DataDirection,
        h_len: u32,
        transport: &mut impl UmsTransport,
    ) -> io::Result<u32> {
        match h_dir {
            DataDirection::None => Ok(0),
            DataDirection::In => {
                if h_len > 0 {
                    if self.stall_on_residue {
                        let _ = transport.stall_in();
                    } else {
                        self.pad_in_zeros(h_len, transport)?;
                    }
                }
                Ok(h_len)
            }
            DataDirection::Out => {
                if h_len > 0 {
                    self.drain_out(h_len, transport)?;
                }
                Ok(h_len)
            }
        }
    }

    fn drain_out(&self, mut rem: u32, transport: &mut impl UmsTransport) -> io::Result<()> {
        let mut discard = [0u8; 4096];
        while rem > 0 {
            let want = (rem as usize).min(discard.len());
            read_out_exact(transport, &mut discard[..want])?;
            rem -= want as u32;
        }
        Ok(())
    }
}

fn read_out_exact(transport: &mut impl UmsTransport, mut buf: &mut [u8]) -> io::Result<()> {
    while !buf.is_empty() {
        let n = transport.read_out(buf)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "unexpected EOF during Bulk-OUT data transfer",
            ));
        }
        buf = &mut buf[n..];
    }
    Ok(())
}

fn parse_rw_cdb(cdb: &[u8; 16]) -> (u64, u64) {
    match cdb[0] {
        scsi_op::READ_6 | scsi_op::WRITE_6 => {
            let lba = (((cdb[1] & 0x1F) as u64) << 16) | ((cdb[2] as u64) << 8) | (cdb[3] as u64);
            let blocks = if cdb[4] == 0 { 256 } else { cdb[4] as u64 };
            (lba, blocks)
        }
        scsi_op::READ_10 | scsi_op::WRITE_10 => {
            let lba = u32::from_be_bytes([cdb[2], cdb[3], cdb[4], cdb[5]]) as u64;
            let blocks = u16::from_be_bytes([cdb[7], cdb[8]]) as u64;
            (lba, blocks)
        }
        scsi_op::READ_12 | scsi_op::WRITE_12 => {
            let lba = u32::from_be_bytes([cdb[2], cdb[3], cdb[4], cdb[5]]) as u64;
            let blocks = u32::from_be_bytes([cdb[6], cdb[7], cdb[8], cdb[9]]) as u64;
            (lba, blocks)
        }
        scsi_op::READ_16 | scsi_op::WRITE_16 => {
            let lba = u64::from_be_bytes([
                cdb[2], cdb[3], cdb[4], cdb[5], cdb[6], cdb[7], cdb[8], cdb[9],
            ]);
            let blocks = u32::from_be_bytes([cdb[10], cdb[11], cdb[12], cdb[13]]) as u64;
            (lba, blocks)
        }
        _ => (0, 0),
    }
}

fn check_range(lba: u64, blocks: u64, total_blocks: u64) -> bool {
    match lba.checked_add(blocks) {
        Some(end) => end <= total_blocks,
        None => false,
    }
}

fn lun_err_to_sense(err: &LunError) -> SenseData {
    match err {
        LunError::OutOfRange => SenseData::LBA_OUT_OF_RANGE,
        LunError::ReadOnly => SenseData::WRITE_PROTECTED,
        LunError::NotReady => SenseData::NOT_READY,
        LunError::MediumError | LunError::Io(_) => SenseData::MEDIUM_ERROR,
    }
}

fn build_inquiry_response(
    lun: &dyn LunBackend,
    evpd: bool,
    page_code: u8,
) -> Result<Vec<u8>, SenseData> {
    if !evpd {
        if page_code != 0 {
            return Err(SenseData::INVALID_FIELD_IN_CDB);
        }
        let mut out = vec![0u8; 36];
        out[0] = 0x00; // Direct-access block device
        out[1] = if lun.is_removable() { 0x80 } else { 0x00 };
        out[2] = 0x05; // SPC-3
        out[3] = 0x02; // Standard response format
        out[4] = 31; // Additional length
        out[8..16].copy_from_slice(&lun.vendor());
        out[16..32].copy_from_slice(&lun.product());
        out[32..36].copy_from_slice(&lun.revision());
        return Ok(out);
    }

    match page_code {
        0x00 => {
            // Supported VPD Pages: 0x00, 0x80, 0x83
            Ok(vec![0x00, 0x00, 0x00, 0x03, 0x00, 0x80, 0x83])
        }
        0x80 => {
            let serial = lun.serial().as_bytes();
            let len = serial.len().min(64);
            let mut out = Vec::with_capacity(4 + len);
            out.extend_from_slice(&[0x00, 0x80, 0x00, len as u8]);
            out.extend_from_slice(&serial[..len]);
            Ok(out)
        }
        0x83 => {
            // Device Identification VPD with T10 Vendor ID designator.
            let mut ident = Vec::new();
            ident.extend_from_slice(&lun.vendor());
            ident.extend_from_slice(&lun.product());
            ident.extend_from_slice(lun.serial().as_bytes());
            if ident.len() > 200 {
                ident.truncate(200);
            }
            let desc_len = ident.len() as u8;
            let page_len = (4 + ident.len()) as u16;
            let mut out = Vec::with_capacity(4 + 4 + ident.len());
            out.push(0x00);
            out.push(0x83);
            out.extend_from_slice(&page_len.to_be_bytes());
            // Designator header: ASCII (2), logical unit (0), T10 vendor ID (1)
            out.push(0x02);
            out.push(0x01);
            out.push(0x00);
            out.push(desc_len);
            out.extend_from_slice(&ident);
            Ok(out)
        }
        _ => Err(SenseData::INVALID_FIELD_IN_CDB),
    }
}

fn build_mode_sense_response(
    is_10: bool,
    changeable: bool,
    page_code: u8,
    read_only: bool,
) -> Option<Vec<u8>> {
    let include_caching = page_code == 0x08 || page_code == 0x3F;
    let valid = page_code == 0x00 || include_caching;
    if !valid {
        return None;
    }

    let wp_byte = if read_only { 0x80 } else { 0x00 };
    let header_len = if is_10 { 8 } else { 4 };
    let mut out = vec![0u8; header_len];
    if is_10 {
        out[3] = wp_byte;
    } else {
        out[2] = wp_byte;
    }

    if include_caching {
        let mut page = [0u8; 12];
        page[0] = 0x08;
        page[1] = 10;
        if !changeable {
            page[2] = 0x04; // WCE=1
            page[4..6].copy_from_slice(&0xFFFFu16.to_be_bytes());
            page[8..10].copy_from_slice(&0xFFFFu16.to_be_bytes());
            page[10..12].copy_from_slice(&0xFFFFu16.to_be_bytes());
        }
        out.extend_from_slice(&page);
    }

    if is_10 {
        let len_field = (out.len() - 2) as u16;
        out[0..2].copy_from_slice(&len_field.to_be_bytes());
    } else {
        out[0] = (out.len() - 1) as u8;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MemLun {
        data: Vec<u8>,
        block_size: u32,
        read_only: bool,
        synced: usize,
        reported_blocks_override: Option<u64>,
    }

    impl MemLun {
        fn new(blocks: usize, block_size: u32, read_only: bool) -> Self {
            Self {
                data: vec![0u8; blocks * block_size as usize],
                block_size,
                read_only,
                synced: 0,
                reported_blocks_override: None,
            }
        }
    }

    impl LunBackend for MemLun {
        fn block_size(&self) -> u32 {
            self.block_size
        }
        fn block_count(&self) -> u64 {
            self.reported_blocks_override
                .unwrap_or_else(|| (self.data.len() / self.block_size as usize) as u64)
        }
        fn is_read_only(&self) -> bool {
            self.read_only
        }
        fn vendor(&self) -> [u8; 8] {
            *b"SPECTRE "
        }
        fn product(&self) -> [u8; 16] {
            *b"MEM_LUN_TEST    "
        }
        fn revision(&self) -> [u8; 4] {
            *b"0100"
        }
        fn read_blocks(&mut self, lba: u64, buf: &mut [u8]) -> Result<(), LunError> {
            let bs = self.block_size as u64;
            let start = (lba * bs) as usize;
            let end = start + buf.len();
            if end > self.data.len() {
                return Err(LunError::OutOfRange);
            }
            buf.copy_from_slice(&self.data[start..end]);
            Ok(())
        }
        fn write_blocks(&mut self, lba: u64, data: &[u8]) -> Result<(), LunError> {
            if self.read_only {
                return Err(LunError::ReadOnly);
            }
            let bs = self.block_size as u64;
            let start = (lba * bs) as usize;
            let end = start + data.len();
            if end > self.data.len() {
                return Err(LunError::OutOfRange);
            }
            self.data[start..end].copy_from_slice(data);
            Ok(())
        }
        fn sync(&mut self) -> Result<(), LunError> {
            self.synced += 1;
            Ok(())
        }
    }

    #[derive(Default)]
    struct MockTransport {
        out_bytes: VecDeque<u8>,
        in_bytes: Vec<u8>,
        in_stalls: usize,
        out_stalls: usize,
    }

    impl MockTransport {
        fn push_cbw(&mut self, cbw: &CommandBlockWrapper) {
            self.out_bytes.extend(cbw.encode());
        }

        fn push_out_data(&mut self, data: &[u8]) {
            self.out_bytes.extend(data);
        }

        fn take_in_and_csw(&mut self) -> (Vec<u8>, CommandStatusWrapper) {
            assert!(
                self.in_bytes.len() >= CSW_LEN,
                "expected at least CSW_LEN bytes, got {}",
                self.in_bytes.len()
            );
            let split = self.in_bytes.len() - CSW_LEN;
            let data = self.in_bytes[..split].to_vec();
            let csw = CommandStatusWrapper::parse(&self.in_bytes[split..]).unwrap();
            self.in_bytes.clear();
            (data, csw)
        }
    }

    impl UmsTransport for MockTransport {
        fn read_out(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.out_bytes.len());
            for b in buf.iter_mut().take(n) {
                *b = self.out_bytes.pop_front().unwrap();
            }
            Ok(n)
        }
        fn write_in(&mut self, data: &[u8]) -> io::Result<()> {
            self.in_bytes.extend_from_slice(data);
            Ok(())
        }
        fn stall_in(&mut self) -> io::Result<()> {
            self.in_stalls += 1;
            Ok(())
        }
        fn stall_out(&mut self) -> io::Result<()> {
            self.out_stalls += 1;
            Ok(())
        }
    }

    fn mk_cbw(tag: u32, len: u32, dir_in: bool, lun: u8, cb_len: u8, cdb: [u8; 16]) -> CommandBlockWrapper {
        CommandBlockWrapper {
            tag,
            data_transfer_len: len,
            flags: if dir_in { CBW_FLAG_DATA_IN } else { 0 },
            lun,
            cb_len,
            cdb,
        }
    }

    #[test]
    fn cbw_csw_roundtrip_and_rejection() {
        let mut cdb = [0u8; 16];
        cdb[0] = scsi_op::TEST_UNIT_READY;
        let cbw = mk_cbw(0xAABB_CCDD, 0, false, 1, 6, cdb);
        let raw = cbw.encode();
        assert_eq!(CommandBlockWrapper::parse(&raw).unwrap(), cbw);

        assert_eq!(CommandBlockWrapper::parse(&raw[..30]), Err(CbwError::InvalidLength(30)));
        let mut bad_sig = raw;
        bad_sig[0] = 0x00;
        assert!(matches!(CommandBlockWrapper::parse(&bad_sig), Err(CbwError::InvalidSignature(_))));
        let mut bad_flags = raw;
        bad_flags[12] = 0x01;
        assert!(matches!(CommandBlockWrapper::parse(&bad_flags), Err(CbwError::NonMeaningful(_))));
        let mut bad_lun = raw;
        bad_lun[13] = 16;
        assert!(matches!(CommandBlockWrapper::parse(&bad_lun), Err(CbwError::NonMeaningful(_))));
        let mut bad_cblen = raw;
        bad_cblen[14] = 17;
        assert!(matches!(CommandBlockWrapper::parse(&bad_cblen), Err(CbwError::NonMeaningful(_))));

        let csw = CommandStatusWrapper {
            tag: 0x1234_5678,
            data_residue: 42,
            status: CswStatus::Fail,
        };
        let csw_raw = csw.encode();
        assert_eq!(CommandStatusWrapper::parse(&csw_raw).unwrap(), csw);
    }

    #[test]
    fn all_scsi_commands_and_4k_saturation() {
        let mut lun0 = MemLun::new(64, 512, false);
        lun0.data[0..4].copy_from_slice(b"BOOT");
        let mut lun1 = MemLun::new(16, 4096, true);
        lun1.reported_blocks_override = Some((u32::MAX as u64) + 100);

        let mut engine = BotEngine::new(vec![Box::new(lun0), Box::new(lun1)]);
        assert_eq!(engine.max_lun(), 1);

        let mut tr = MockTransport::default();

        // TEST UNIT READY
        tr.push_cbw(&mk_cbw(1, 0, false, 0, 6, [0; 16]));
        engine.step(&mut tr).unwrap();
        let (_, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);

        // INQUIRY standard + EVPD 0x00 / 0x80 / 0x83
        let mut inq = [0u8; 16];
        inq[0] = scsi_op::INQUIRY;
        inq[4] = 36;
        tr.push_cbw(&mk_cbw(2, 36, true, 0, 6, inq));
        engine.step(&mut tr).unwrap();
        let (d, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(d.len(), 36);
        assert_eq!(&d[8..16], b"SPECTRE ");

        for page in [0x00u8, 0x80, 0x83] {
            let mut cdb = [0u8; 16];
            cdb[0] = scsi_op::INQUIRY;
            cdb[1] = 0x01;
            cdb[2] = page;
            cdb[4] = 64;
            tr.push_cbw(&mk_cbw(3, 64, true, 0, 6, cdb));
            engine.step(&mut tr).unwrap();
            let (d, csw) = tr.take_in_and_csw();
            assert_eq!(csw.status, CswStatus::Pass);
            assert_eq!(d[1], page);
        }

        // READ CAPACITY (10) saturation on LUN 1 (> u32::MAX) + READ CAPACITY (16)
        let mut rc10 = [0u8; 16];
        rc10[0] = scsi_op::READ_CAPACITY_10;
        tr.push_cbw(&mk_cbw(4, 8, true, 1, 10, rc10));
        engine.step(&mut tr).unwrap();
        let (d, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(&d[0..4], &u32::MAX.to_be_bytes());
        assert_eq!(&d[4..8], &4096u32.to_be_bytes());

        let mut rc16 = [0u8; 16];
        rc16[0] = scsi_op::SERVICE_ACTION_IN_16;
        rc16[1] = SAI_READ_CAPACITY_16;
        rc16[13] = 32;
        tr.push_cbw(&mk_cbw(5, 32, true, 1, 16, rc16));
        engine.step(&mut tr).unwrap();
        let (d, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(u64::from_be_bytes(d[0..8].try_into().unwrap()), (u32::MAX as u64) + 99);
        assert_eq!(u32::from_be_bytes(d[8..12].try_into().unwrap()), 4096);

        // MODE SENSE (6) & (10) check WP bit on LUN 1
        let mut ms6 = [0u8; 16];
        ms6[0] = scsi_op::MODE_SENSE_6;
        ms6[2] = 0x3F;
        ms6[4] = 64;
        tr.push_cbw(&mk_cbw(6, 64, true, 1, 6, ms6));
        engine.step(&mut tr).unwrap();
        let (d, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(d[2] & 0x80, 0x80);

        let mut ms10 = [0u8; 16];
        ms10[0] = scsi_op::MODE_SENSE_10;
        ms10[2] = 0x08;
        ms10[8] = 64;
        tr.push_cbw(&mk_cbw(7, 64, true, 1, 10, ms10));
        engine.step(&mut tr).unwrap();
        let (d, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(d[3] & 0x80, 0x80);

        // READ FORMAT CAPACITIES
        let mut rfc = [0u8; 16];
        rfc[0] = scsi_op::READ_FORMAT_CAPACITIES;
        rfc[8] = 12;
        tr.push_cbw(&mk_cbw(8, 12, true, 0, 10, rfc));
        engine.step(&mut tr).unwrap();
        let (d, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(u32::from_be_bytes([0, d[9], d[10], d[11]]), 512);

        // WRITE(6)/(10)/(12)/(16) & READ(6)/(10)/(12)/(16)
        let mut w10 = [0u8; 16];
        w10[0] = scsi_op::WRITE_10;
        w10[5] = 2; // lba 2
        w10[8] = 1; // 1 block
        let payload = vec![0xA5u8; 512];
        tr.push_cbw(&mk_cbw(9, 512, false, 0, 10, w10));
        tr.push_out_data(&payload);
        engine.step(&mut tr).unwrap();
        let (_, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);

        for (tag, op) in [
            (10, scsi_op::READ_6),
            (11, scsi_op::READ_10),
            (12, scsi_op::READ_12),
            (13, scsi_op::READ_16),
        ] {
            let mut r = [0u8; 16];
            r[0] = op;
            match op {
                scsi_op::READ_6 => {
                    r[3] = 2;
                    r[4] = 1;
                }
                scsi_op::READ_10 => {
                    r[5] = 2;
                    r[8] = 1;
                }
                scsi_op::READ_12 => {
                    r[5] = 2;
                    r[9] = 1;
                }
                scsi_op::READ_16 => {
                    r[9] = 2;
                    r[13] = 1;
                }
                _ => unreachable!(),
            }
            tr.push_cbw(&mk_cbw(tag, 512, true, 0, 16, r));
            engine.step(&mut tr).unwrap();
            let (d, csw) = tr.take_in_and_csw();
            assert_eq!(csw.status, CswStatus::Pass);
            assert_eq!(d, payload);
        }

        // Write protect rejection on LUN 1 + REQUEST SENSE verification
        let mut w16 = [0u8; 16];
        w16[0] = scsi_op::WRITE_16;
        w16[13] = 1;
        tr.push_cbw(&mk_cbw(14, 4096, false, 1, 16, w16));
        tr.push_out_data(&vec![0u8; 4096]);
        engine.step(&mut tr).unwrap();
        let (_, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Fail);
        assert_eq!(csw.data_residue, 4096);

        let mut rs = [0u8; 16];
        rs[0] = scsi_op::REQUEST_SENSE;
        rs[4] = 18;
        tr.push_cbw(&mk_cbw(15, 18, true, 1, 6, rs));
        engine.step(&mut tr).unwrap();
        let (d, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(d[2] & 0x0F, SenseData::WRITE_PROTECTED.sense_key);
        assert_eq!(d[12], SenseData::WRITE_PROTECTED.asc);

        // Out-of-range READ(10)
        let mut oor = [0u8; 16];
        oor[0] = scsi_op::READ_10;
        oor[5] = 100;
        oor[8] = 1;
        tr.push_cbw(&mk_cbw(16, 512, true, 0, 10, oor));
        engine.step(&mut tr).unwrap();
        let (_, csw) = tr.take_in_and_csw();
        assert_eq!(csw.status, CswStatus::Fail);
        assert_eq!(csw.data_residue, 512);

        // VERIFY, SYNCHRONIZE CACHE, PREVENT ALLOW, START STOP, unknown opcode
        let mut ver = [0u8; 16];
        ver[0] = scsi_op::VERIFY_10;
        ver[5] = 2;
        ver[8] = 1;
        tr.push_cbw(&mk_cbw(17, 0, false, 0, 10, ver));
        engine.step(&mut tr).unwrap();
        assert_eq!(tr.take_in_and_csw().1.status, CswStatus::Pass);

        let mut sc = [0u8; 16];
        sc[0] = scsi_op::SYNCHRONIZE_CACHE_10;
        tr.push_cbw(&mk_cbw(18, 0, false, 0, 10, sc));
        assert!(matches!(
            engine.step(&mut tr).unwrap(),
            StepOutcome::Processed { wrote_or_synced: true, .. }
        ));
        assert_eq!(tr.take_in_and_csw().1.status, CswStatus::Pass);

        let mut pa = [0u8; 16];
        pa[0] = scsi_op::PREVENT_ALLOW_MEDIUM_REMOVAL;
        pa[4] = 1;
        tr.push_cbw(&mk_cbw(19, 0, false, 0, 6, pa));
        engine.step(&mut tr).unwrap();
        assert_eq!(tr.take_in_and_csw().1.status, CswStatus::Pass);

        let mut unk = [0u8; 16];
        unk[0] = 0xFE;
        tr.push_cbw(&mk_cbw(20, 0, false, 0, 6, unk));
        engine.step(&mut tr).unwrap();
        assert_eq!(tr.take_in_and_csw().1.status, CswStatus::Fail);

        // Invalid CBW wedges until bulk_only_reset
        tr.push_out_data(&[0u8; 31]);
        assert_eq!(engine.step(&mut tr).unwrap(), StepOutcome::Wedged);
        assert!(engine.is_wedged());
        engine.bulk_only_reset();
        assert!(!engine.is_wedged());
    }

    #[test]
    fn multi_chunk_64k_transfers_and_bot_13_cases_and_unit_attention() {
        struct RecordingTransport {
            out_bytes: VecDeque<u8>,
            in_chunks: Vec<Vec<u8>>,
            stalls_in: usize,
        }
        impl RecordingTransport {
            fn new() -> Self {
                Self {
                    out_bytes: VecDeque::new(),
                    in_chunks: Vec::new(),
                    stalls_in: 0,
                }
            }
            fn take_all_in(&mut self) -> Vec<Vec<u8>> {
                std::mem::take(&mut self.in_chunks)
            }
        }
        impl UmsTransport for RecordingTransport {
            fn read_out(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let n = buf.len().min(self.out_bytes.len());
                for b in buf.iter_mut().take(n) {
                    *b = self.out_bytes.pop_front().unwrap();
                }
                Ok(n)
            }
            fn write_in(&mut self, data: &[u8]) -> io::Result<()> {
                self.in_chunks.push(data.to_vec());
                Ok(())
            }
            fn stall_in(&mut self) -> io::Result<()> {
                self.stalls_in += 1;
                Ok(())
            }
            fn stall_out(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        // 192 KiB transfer over 512B LUN (384 blocks) and 4096B LUN (48 blocks)
        let lun0 = MemLun::new(512, 512, false);
        let lun1 = MemLun::new(64, 4096, false);
        let mut engine = BotEngine::new(vec![Box::new(lun0), Box::new(lun1)]);
        let mut tr = RecordingTransport::new();

        let big_payload: Vec<u8> = (0..(192 * 1024)).map(|i| (i * 13 + 7) as u8).collect();

        // WRITE(10) 48 blocks (192 KiB) to LUN 1 (4096B blocks)
        let mut w10 = [0u8; 16];
        w10[0] = scsi_op::WRITE_10;
        w10[8] = 48;
        tr.out_bytes
            .extend(mk_cbw(100, (192 * 1024) as u32, false, 1, 10, w10).encode());
        tr.out_bytes.extend(&big_payload);
        engine.step(&mut tr).unwrap();
        let chunks = tr.take_all_in();
        assert_eq!(CommandStatusWrapper::parse(chunks.last().unwrap()).unwrap().status, CswStatus::Pass);

        // READ(10) 48 blocks back, verify <= 64 KiB chunks and exact content
        let mut r10 = [0u8; 16];
        r10[0] = scsi_op::READ_10;
        r10[8] = 48;
        tr.out_bytes
            .extend(mk_cbw(101, (192 * 1024) as u32, true, 1, 10, r10).encode());
        engine.step(&mut tr).unwrap();
        let chunks = tr.take_all_in();
        assert!(chunks.len() >= 4); // 3 data chunks of 64 KiB + 1 CSW
        for data_chunk in &chunks[..chunks.len() - 1] {
            assert!(data_chunk.len() <= MAX_USB_CHUNK_BYTES);
        }
        let reassembled: Vec<u8> = chunks[..chunks.len() - 1].concat();
        assert_eq!(reassembled, big_payload);
        assert_eq!(CommandStatusWrapper::parse(chunks.last().unwrap()).unwrap().status, CswStatus::Pass);

        // VERIFY(10) BytChk=1 pass and mismatch
        let mut ver_ok = [0u8; 16];
        ver_ok[0] = scsi_op::VERIFY_10;
        ver_ok[1] = 0x02;
        ver_ok[8] = 1;
        tr.out_bytes.extend(mk_cbw(102, 4096, false, 1, 10, ver_ok).encode());
        tr.out_bytes.extend(&big_payload[..4096]);
        engine.step(&mut tr).unwrap();
        let chunks = tr.take_all_in();
        assert_eq!(CommandStatusWrapper::parse(chunks.last().unwrap()).unwrap().status, CswStatus::Pass);

        let mut bad_block = big_payload[..4096].to_vec();
        bad_block[0] ^= 0xFF;
        tr.out_bytes.extend(mk_cbw(103, 4096, false, 1, 10, ver_ok).encode());
        tr.out_bytes.extend(&bad_block);
        engine.step(&mut tr).unwrap();
        let chunks = tr.take_all_in();
        assert_eq!(CommandStatusWrapper::parse(chunks.last().unwrap()).unwrap().status, CswStatus::Fail);

        // BOT residue Hi > Di (INQUIRY 36B when H_len = 255) with stall and zero-pad modes
        let mut inq = [0u8; 16];
        inq[0] = scsi_op::INQUIRY;
        inq[4] = 36;
        tr.out_bytes.extend(mk_cbw(104, 255, true, 0, 6, inq).encode());
        engine.step(&mut tr).unwrap();
        let chunks = tr.take_all_in();
        assert_eq!(chunks[0].len(), 36);
        assert_eq!(tr.stalls_in, 1);
        let csw = CommandStatusWrapper::parse(chunks.last().unwrap()).unwrap();
        assert_eq!(csw.status, CswStatus::Pass);
        assert_eq!(csw.data_residue, 219);

        engine.set_stall_on_residue(false);
        tr.out_bytes.extend(mk_cbw(105, 255, true, 0, 6, inq).encode());
        engine.step(&mut tr).unwrap();
        let chunks = tr.take_all_in();
        let total_data: usize = chunks[..chunks.len() - 1].iter().map(|c| c.len()).sum();
        assert_eq!(total_data, 255);
        assert_eq!(CommandStatusWrapper::parse(chunks.last().unwrap()).unwrap().data_residue, 219);
        engine.set_stall_on_residue(true);

        // BOT phase errors: Hn < Di, Ho <> Di, Hi <> Do, Hi < Di, Ho < Do
        let mut r10_1 = [0u8; 16];
        r10_1[0] = scsi_op::READ_10;
        r10_1[8] = 1;
        tr.out_bytes.extend(mk_cbw(106, 0, false, 0, 10, r10_1).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::PhaseError
        );

        tr.out_bytes.extend(mk_cbw(107, 16, false, 0, 6, inq).encode());
        tr.out_bytes.extend([0u8; 16]);
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::PhaseError
        );

        let mut w10_1 = [0u8; 16];
        w10_1[0] = scsi_op::WRITE_10;
        w10_1[8] = 1;
        tr.out_bytes.extend(mk_cbw(108, 512, true, 0, 10, w10_1).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::PhaseError
        );

        let mut r10_4 = [0u8; 16];
        r10_4[0] = scsi_op::READ_10;
        r10_4[8] = 4;
        tr.out_bytes.extend(mk_cbw(109, 512, true, 0, 10, r10_4).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::PhaseError
        );

        let mut w10_4 = [0u8; 16];
        w10_4[0] = scsi_op::WRITE_10;
        w10_4[8] = 4;
        tr.out_bytes.extend(mk_cbw(110, 512, false, 0, 10, w10_4).encode());
        tr.out_bytes.extend([0u8; 512]);
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::PhaseError
        );

        // UNIT ATTENTION / MEDIUM_MAY_HAVE_CHANGED
        engine.set_unit_attention(0, SenseData::MEDIUM_MAY_HAVE_CHANGED);
        tr.out_bytes.extend(mk_cbw(111, 36, true, 0, 6, inq).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::Pass
        );
        tr.out_bytes.extend(mk_cbw(112, 0, false, 0, 6, [0; 16]).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::Fail
        );
        let mut rs = [0u8; 16];
        rs[0] = scsi_op::REQUEST_SENSE;
        rs[4] = 18;
        tr.out_bytes.extend(mk_cbw(113, 18, true, 0, 6, rs).encode());
        engine.step(&mut tr).unwrap();
        let chunks = tr.take_all_in();
        assert_eq!(chunks[0][2] & 0x0F, SenseData::MEDIUM_MAY_HAVE_CHANGED.sense_key);
        assert_eq!(chunks[0][12], SenseData::MEDIUM_MAY_HAVE_CHANGED.asc);

        // START STOP UNIT eject/start
        let mut eject = [0u8; 16];
        eject[0] = scsi_op::START_STOP_UNIT;
        eject[4] = 0x02; // loej=1, start=0
        tr.out_bytes.extend(mk_cbw(114, 0, false, 0, 6, eject).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::Pass
        );
        tr.out_bytes.extend(mk_cbw(115, 0, false, 0, 6, [0; 16]).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::Fail
        );
        eject[4] = 0x01; // start=1
        tr.out_bytes.extend(mk_cbw(116, 0, false, 0, 6, eject).encode());
        engine.step(&mut tr).unwrap();
        assert_eq!(
            CommandStatusWrapper::parse(tr.take_all_in().last().unwrap()).unwrap().status,
            CswStatus::Pass
        );
    }
}
