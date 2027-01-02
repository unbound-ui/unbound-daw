use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_NON_REAL_TIME: u8 = 0x7E;
const UNIVERSAL_REAL_TIME: u8 = 0x7F;
const SUB_ID_TUNING: u8 = 0x08;
const SUB_ID_BULK_DUMP: u8 = 0x01;
const SUB_ID_SINGLE_NOTE: u8 = 0x02;
const SUB_ID_SINGLE_NOTE_BANK: u8 = 0x07;
const BULK_NAME_LEN: usize = 16;
const NOTE_COUNT: usize = 128;
const BULK_FREQ_BYTES: usize = NOTE_COUNT * 3;
const BULK_DUMP_LEN: usize = 1 + 1 + 1 + 1 + 1 + 1 + BULK_NAME_LEN + BULK_FREQ_BYTES + 1 + 1;
const DATA_BYTE_MAX: u8 = 0x7F;
const FRACTION_SCALE: f64 = 16384.0;
const FRACTION_MAX: u16 = 16383;
const CENTS_PER_SEMITONE: f64 = 100.0;
const DEFAULT_A4_HZ: f64 = 440.0;
const MIDI_A4: f64 = 69.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtsError {
    InvalidDataByte {
        offset: usize,
        value: u8,
    },
    InvalidSysExFrame {
        length: usize,
    },
    InvalidUniversalHeader {
        byte: u8,
        expected: u8,
    },
    InvalidSubId {
        offset: usize,
        value: u8,
        expected: u8,
    },
    InvalidBulkDumpLength {
        actual: usize,
        expected: usize,
    },
    InvalidSingleNoteLength {
        actual: usize,
        expected: usize,
    },
    InvalidChangeCount {
        count: u8,
    },
    InvalidNameLength {
        actual: usize,
        expected: usize,
    },
    InvalidNameByte {
        index: usize,
        value: u8,
    },
    InvalidSemitoneByte {
        semitone: u8,
        msb: u8,
        lsb: u8,
    },
    CentsOutOfRange {
        cents: String,
    },
    FrequencyOutOfRange {
        hz: String,
    },
    ChecksumMismatch {
        expected: u8,
        actual: u8,
    },
    DuplicateKeyInBatch {
        key: u8,
    },
    KeyOutOfRange {
        key: u8,
    },
    InvalidReferencePitch {
        hz: String,
    },
    ProgramNotFound {
        bank: u8,
        program: u8,
    },
    EmptyChangeSet,
    InvalidBankByte {
        value: u8,
    },
    InvalidProgramByte {
        value: u8,
    },
    InvalidDeviceId {
        value: u8,
    },
}

impl fmt::Display for MtsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MtsError::InvalidDataByte { offset, value } => {
                write!(
                    f,
                    "偏移 {} 处的字节 0x{:02X} 超出 7 位数据范围",
                    offset, value
                )
            }
            MtsError::InvalidSysExFrame { length } => {
                write!(f, "SysEx 帧首尾标识无效，长度 {}", length)
            }
            MtsError::InvalidUniversalHeader { byte, expected } => {
                write!(
                    f,
                    "通用 SysEx 标识无效：实际 0x{:02X}，期望 0x{:02X}",
                    byte, expected
                )
            }
            MtsError::InvalidSubId {
                offset,
                value,
                expected,
            } => {
                write!(
                    f,
                    "偏移 {} 处的子标识无效：实际 0x{:02X}，期望 0x{:02X}",
                    offset, value, expected
                )
            }
            MtsError::InvalidBulkDumpLength { actual, expected } => {
                write!(
                    f,
                    "批量调律转储长度无效：实际 {} 字节，期望 {} 字节",
                    actual, expected
                )
            }
            MtsError::InvalidSingleNoteLength { actual, expected } => {
                write!(
                    f,
                    "实时单音调律长度无效：实际 {} 字节，期望 {} 字节",
                    actual, expected
                )
            }
            MtsError::InvalidChangeCount { count } => {
                write!(f, "单音调律条目数量无效：{}，允许范围为 1..=127", count)
            }
            MtsError::InvalidNameLength { actual, expected } => {
                write!(
                    f,
                    "调律名称长度无效：实际 {} 字节，最大 {} 字节",
                    actual, expected
                )
            }
            MtsError::InvalidNameByte { index, value } => {
                write!(
                    f,
                    "调律名称第 {} 字节 0x{:02X} 不是合法的可打印 ASCII 字符",
                    index, value
                )
            }
            MtsError::InvalidSemitoneByte { semitone, msb, lsb } => {
                write!(
                    f,
                    "三字节音高编码非法：[{:02X}, {:02X}, {:02X}]",
                    semitone, msb, lsb
                )
            }
            MtsError::CentsOutOfRange { cents } => {
                write!(f, "音分值 {} 超出可编码范围 [0, 12799.9939]", cents)
            }
            MtsError::FrequencyOutOfRange { hz } => {
                write!(f, "频率 {} Hz 超出合法 MIDI 音高范围", hz)
            }
            MtsError::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "SysEx 异或校验和不一致：期望 0x{:02X}，实际 0x{:02X}",
                    expected, actual
                )
            }
            MtsError::DuplicateKeyInBatch { key } => {
                write!(f, "单音调律切换批次中存在重复音高键 {}", key)
            }
            MtsError::KeyOutOfRange { key } => {
                write!(f, "MIDI 音高键 {} 超出范围 0..=127", key)
            }
            MtsError::InvalidReferencePitch { hz } => {
                write!(f, "参考基准频率 {} Hz 无效，必须为有限正数", hz)
            }
            MtsError::ProgramNotFound { bank, program } => {
                write!(f, "未找到库 {} 程序 {} 对应的调律表", bank, program)
            }
            MtsError::EmptyChangeSet => {
                write!(f, "单音调律切换变更集合为空")
            }
            MtsError::InvalidBankByte { value } => {
                write!(f, "调律库编号 0x{:02X} 超出 0..=127", value)
            }
            MtsError::InvalidProgramByte { value } => {
                write!(f, "调律程序编号 0x{:02X} 超出 0..=127", value)
            }
            MtsError::InvalidDeviceId { value } => {
                write!(f, "设备编号 0x{:02X} 超出 0..=127", value)
            }
        }
    }
}

impl std::error::Error for MtsError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtsFrequencyWord {
    Pitched { semitone: u8, msb: u8, lsb: u8 },
    NoChange,
}

impl MtsFrequencyWord {
    pub fn from_bytes(bytes: [u8; 3]) -> Result<Self, MtsError> {
        let semitone = bytes[0];
        let msb = bytes[1];
        let lsb = bytes[2];
        if semitone > DATA_BYTE_MAX || msb > DATA_BYTE_MAX || lsb > DATA_BYTE_MAX {
            return Err(MtsError::InvalidSemitoneByte { semitone, msb, lsb });
        }
        if semitone == DATA_BYTE_MAX && msb == DATA_BYTE_MAX && lsb == DATA_BYTE_MAX {
            return Ok(MtsFrequencyWord::NoChange);
        }
        if semitone == DATA_BYTE_MAX {
            return Err(MtsError::InvalidSemitoneByte { semitone, msb, lsb });
        }
        Ok(MtsFrequencyWord::Pitched { semitone, msb, lsb })
    }

    pub fn from_semitone_and_fraction(semitone: u8, fraction_14bit: u16) -> Result<Self, MtsError> {
        if semitone >= DATA_BYTE_MAX {
            return Err(MtsError::KeyOutOfRange { key: semitone });
        }
        if fraction_14bit > FRACTION_MAX {
            return Err(MtsError::InvalidSemitoneByte {
                semitone,
                msb: ((fraction_14bit >> 7) & 0xFF) as u8,
                lsb: (fraction_14bit & 0x7F) as u8,
            });
        }
        let msb = ((fraction_14bit >> 7) & 0x7F) as u8;
        let lsb = (fraction_14bit & 0x7F) as u8;
        Ok(MtsFrequencyWord::Pitched { semitone, msb, lsb })
    }

    pub fn from_cents(total_cents: f64) -> Result<Self, MtsError> {
        if !total_cents.is_finite() || total_cents < 0.0 {
            return Err(MtsError::CentsOutOfRange {
                cents: format!("{:.4}", total_cents),
            });
        }
        let max_semitones = 127.0;
        let semitones = total_cents / CENTS_PER_SEMITONE;
        if semitones >= max_semitones {
            return Err(MtsError::CentsOutOfRange {
                cents: format!("{:.4}", total_cents),
            });
        }
        let whole = semitones.floor();
        let frac = ((semitones - whole) * FRACTION_SCALE).round();
        let (final_whole, final_frac) = if frac >= FRACTION_SCALE {
            (whole + 1.0, 0.0)
        } else {
            (whole, frac)
        };
        if final_whole >= max_semitones {
            return Err(MtsError::CentsOutOfRange {
                cents: format!("{:.4}", total_cents),
            });
        }
        Self::from_semitone_and_fraction(final_whole as u8, final_frac as u16)
    }

    pub fn from_frequency_hz(hz: f64, reference_a4_hz: f64) -> Result<Self, MtsError> {
        if !reference_a4_hz.is_finite() || reference_a4_hz <= 0.0 {
            return Err(MtsError::InvalidReferencePitch {
                hz: format!("{:.4}", reference_a4_hz),
            });
        }
        if !hz.is_finite() || hz <= 0.0 {
            return Err(MtsError::FrequencyOutOfRange {
                hz: format!("{:.4}", hz),
            });
        }
        let midi = MIDI_A4 + 12.0 * (hz / reference_a4_hz).log2();
        let cents = midi * CENTS_PER_SEMITONE;
        Self::from_cents(cents).map_err(|_| MtsError::FrequencyOutOfRange {
            hz: format!("{:.4}", hz),
        })
    }

    pub fn to_bytes(self) -> [u8; 3] {
        match self {
            MtsFrequencyWord::Pitched { semitone, msb, lsb } => [semitone, msb, lsb],
            MtsFrequencyWord::NoChange => [DATA_BYTE_MAX, DATA_BYTE_MAX, DATA_BYTE_MAX],
        }
    }

    pub fn is_no_change(self) -> bool {
        matches!(self, MtsFrequencyWord::NoChange)
    }

    pub fn fraction_14bit(self) -> Option<u16> {
        match self {
            MtsFrequencyWord::Pitched { msb, lsb, .. } => Some(((msb as u16) << 7) | (lsb as u16)),
            MtsFrequencyWord::NoChange => None,
        }
    }

    pub fn to_cents(self) -> Option<f64> {
        match self {
            MtsFrequencyWord::Pitched { semitone, msb, lsb } => {
                let frac = ((msb as u16) << 7) | (lsb as u16);
                let semitones = (semitone as f64) + (frac as f64) / FRACTION_SCALE;
                Some(semitones * CENTS_PER_SEMITONE)
            }
            MtsFrequencyWord::NoChange => None,
        }
    }

    pub fn to_frequency_hz(self, reference_a4_hz: f64) -> Result<Option<f64>, MtsError> {
        if !reference_a4_hz.is_finite() || reference_a4_hz <= 0.0 {
            return Err(MtsError::InvalidReferencePitch {
                hz: format!("{:.4}", reference_a4_hz),
            });
        }
        match self.to_cents() {
            Some(cents) => {
                let midi = cents / CENTS_PER_SEMITONE;
                Ok(Some(
                    reference_a4_hz * 2.0_f64.powf((midi - MIDI_A4) / 12.0),
                ))
            }
            None => Ok(None),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtsNoteChange {
    pub key: u8,
    pub word: MtsFrequencyWord,
}

impl MtsNoteChange {
    pub fn new(key: u8, word: MtsFrequencyWord) -> Result<Self, MtsError> {
        if key > DATA_BYTE_MAX {
            return Err(MtsError::KeyOutOfRange { key });
        }
        Ok(Self { key, word })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtsDuplicatePolicy {
    Reject,
    LastWriteWins,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtsTuningTable {
    entries: BTreeMap<u8, MtsFrequencyWord>,
}

impl MtsTuningTable {
    pub fn equal_temperament() -> Self {
        let mut entries = BTreeMap::new();
        for key in 0u8..127u8 {
            entries.insert(
                key,
                MtsFrequencyWord::Pitched {
                    semitone: key,
                    msb: 0,
                    lsb: 0,
                },
            );
        }
        entries.insert(127, MtsFrequencyWord::NoChange);
        Self { entries }
    }

    pub fn from_words(words: &[MtsFrequencyWord; NOTE_COUNT]) -> Self {
        let mut entries = BTreeMap::new();
        for (idx, word) in words.iter().enumerate() {
            entries.insert(idx as u8, *word);
        }
        Self { entries }
    }

    pub fn get(&self, key: u8) -> Result<MtsFrequencyWord, MtsError> {
        if key > DATA_BYTE_MAX {
            return Err(MtsError::KeyOutOfRange { key });
        }
        match self.entries.get(&key) {
            Some(word) => Ok(*word),
            None => Ok(MtsFrequencyWord::NoChange),
        }
    }

    pub fn set(&mut self, key: u8, word: MtsFrequencyWord) -> Result<(), MtsError> {
        if key > DATA_BYTE_MAX {
            return Err(MtsError::KeyOutOfRange { key });
        }
        self.entries.insert(key, word);
        Ok(())
    }

    pub fn to_words(&self) -> [MtsFrequencyWord; NOTE_COUNT] {
        let mut words = [MtsFrequencyWord::NoChange; NOTE_COUNT];
        for (key, word) in &self.entries {
            if (*key as usize) < NOTE_COUNT {
                words[*key as usize] = *word;
            }
        }
        words
    }

    pub fn apply_changes(
        &mut self,
        changes: &[MtsNoteChange],
        policy: MtsDuplicatePolicy,
    ) -> Result<BTreeSet<u8>, MtsError> {
        let mut seen = BTreeSet::new();
        for change in changes {
            if change.key > DATA_BYTE_MAX {
                return Err(MtsError::KeyOutOfRange { key: change.key });
            }
            if policy == MtsDuplicatePolicy::Reject && !seen.insert(change.key) {
                return Err(MtsError::DuplicateKeyInBatch { key: change.key });
            }
        }
        let mut modified = BTreeSet::new();
        for change in changes {
            if !change.word.is_no_change() {
                let previous = self.get(change.key)?;
                self.entries.insert(change.key, change.word);
                if previous != change.word {
                    modified.insert(change.key);
                }
            }
        }
        Ok(modified)
    }

    pub fn diff(&self, target: &MtsTuningTable) -> Vec<MtsNoteChange> {
        let mut changes = Vec::new();
        for key in 0u8..=DATA_BYTE_MAX {
            let src = self.entries.get(&key).copied();
            let dst = target.entries.get(&key).copied();
            if src != dst
                && let Some(word) = dst
                && !word.is_no_change()
            {
                changes.push(MtsNoteChange { key, word });
            }
        }
        changes
    }

    pub fn max_deviation_cents_from_12tet(&self) -> f64 {
        let mut max_dev = 0.0_f64;
        for key in 0u8..=DATA_BYTE_MAX {
            if let Some(word) = self.entries.get(&key)
                && let Some(cents) = word.to_cents()
            {
                let dev = (cents - (key as f64) * CENTS_PER_SEMITONE).abs();
                if dev > max_dev {
                    max_dev = dev;
                }
            }
        }
        max_dev
    }

    pub fn frequency_for_key_hz(
        &self,
        key: u8,
        reference_a4_hz: f64,
    ) -> Result<Option<f64>, MtsError> {
        let word = self.get(key)?;
        word.to_frequency_hz(reference_a4_hz)
    }
}

pub fn default_reference_a4_hz() -> f64 {
    DEFAULT_A4_HZ
}

pub fn compute_bulk_xor_checksum(payload: &[u8]) -> u8 {
    let mut acc = 0u8;
    for byte in payload {
        acc ^= *byte;
    }
    acc & DATA_BYTE_MAX
}

fn validate_7bit_id(value: u8, kind: &str) -> Result<u8, MtsError> {
    if value > DATA_BYTE_MAX {
        return match kind {
            "device" => Err(MtsError::InvalidDeviceId { value }),
            "bank" => Err(MtsError::InvalidBankByte { value }),
            _ => Err(MtsError::InvalidProgramByte { value }),
        };
    }
    Ok(value)
}

pub fn encode_tuning_name(name: &str) -> Result<[u8; BULK_NAME_LEN], MtsError> {
    let bytes = name.as_bytes();
    if bytes.len() > BULK_NAME_LEN {
        return Err(MtsError::InvalidNameLength {
            actual: bytes.len(),
            expected: BULK_NAME_LEN,
        });
    }
    let mut out = [b' '; BULK_NAME_LEN];
    for (idx, b) in bytes.iter().enumerate() {
        if *b < 0x20 || *b > 0x7E {
            return Err(MtsError::InvalidNameByte {
                index: idx,
                value: *b,
            });
        }
        out[idx] = *b;
    }
    Ok(out)
}

pub fn decode_tuning_name(bytes: &[u8]) -> Result<String, MtsError> {
    if bytes.len() != BULK_NAME_LEN {
        return Err(MtsError::InvalidNameLength {
            actual: bytes.len(),
            expected: BULK_NAME_LEN,
        });
    }
    let mut out = Vec::with_capacity(BULK_NAME_LEN);
    for (idx, b) in bytes.iter().enumerate() {
        if *b > DATA_BYTE_MAX {
            return Err(MtsError::InvalidNameByte {
                index: idx,
                value: *b,
            });
        }
        out.push(*b);
    }
    let text = String::from_utf8(out).map_err(|_| MtsError::InvalidNameByte {
        index: 0,
        value: bytes[0],
    })?;
    Ok(text.trim_end().to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtsBulkDump {
    pub device_id: u8,
    pub program: u8,
    pub name: String,
    pub table: MtsTuningTable,
    pub checksum: u8,
}

impl MtsBulkDump {
    pub fn build(
        device_id: u8,
        program: u8,
        name: &str,
        table: MtsTuningTable,
    ) -> Result<Self, MtsError> {
        validate_7bit_id(device_id, "device")?;
        validate_7bit_id(program, "program")?;
        let name_bytes = encode_tuning_name(name)?;
        let decoded_name = decode_tuning_name(&name_bytes)?;
        let mut dump = Self {
            device_id,
            program,
            name: decoded_name,
            table,
            checksum: 0,
        };
        let encoded = dump.encode_sysex()?;
        dump.checksum = encoded[BULK_DUMP_LEN - 2];
        Ok(dump)
    }

    pub fn encode_sysex(&self) -> Result<Vec<u8>, MtsError> {
        validate_7bit_id(self.device_id, "device")?;
        validate_7bit_id(self.program, "program")?;
        let name_bytes = encode_tuning_name(&self.name)?;
        let mut frame = Vec::with_capacity(BULK_DUMP_LEN);
        frame.push(SYSEX_START);
        frame.push(UNIVERSAL_NON_REAL_TIME);
        frame.push(self.device_id);
        frame.push(SUB_ID_TUNING);
        frame.push(SUB_ID_BULK_DUMP);
        frame.push(self.program);
        frame.extend_from_slice(&name_bytes);
        let words = self.table.to_words();
        for word in words {
            frame.extend_from_slice(&word.to_bytes());
        }
        let checksum = compute_bulk_xor_checksum(&frame[1..]);
        frame.push(checksum);
        frame.push(SYSEX_END);
        Ok(frame)
    }

    pub fn decode_sysex(bytes: &[u8]) -> Result<Self, MtsError> {
        if bytes.len() != BULK_DUMP_LEN {
            return Err(MtsError::InvalidBulkDumpLength {
                actual: bytes.len(),
                expected: BULK_DUMP_LEN,
            });
        }
        if bytes[0] != SYSEX_START || bytes[bytes.len() - 1] != SYSEX_END {
            return Err(MtsError::InvalidSysExFrame {
                length: bytes.len(),
            });
        }
        if bytes[1] != UNIVERSAL_NON_REAL_TIME {
            return Err(MtsError::InvalidUniversalHeader {
                byte: bytes[1],
                expected: UNIVERSAL_NON_REAL_TIME,
            });
        }
        if bytes[3] != SUB_ID_TUNING {
            return Err(MtsError::InvalidSubId {
                offset: 3,
                value: bytes[3],
                expected: SUB_ID_TUNING,
            });
        }
        if bytes[4] != SUB_ID_BULK_DUMP {
            return Err(MtsError::InvalidSubId {
                offset: 4,
                value: bytes[4],
                expected: SUB_ID_BULK_DUMP,
            });
        }
        for (offset, b) in bytes.iter().enumerate().take(bytes.len() - 1).skip(1) {
            if *b > DATA_BYTE_MAX {
                return Err(MtsError::InvalidDataByte { offset, value: *b });
            }
        }
        let checksum_offset = BULK_DUMP_LEN - 2;
        let expected_checksum = compute_bulk_xor_checksum(&bytes[1..checksum_offset]);
        let actual_checksum = bytes[checksum_offset];
        if expected_checksum != actual_checksum {
            return Err(MtsError::ChecksumMismatch {
                expected: expected_checksum,
                actual: actual_checksum,
            });
        }
        let device_id = bytes[2];
        let program = bytes[5];
        let name = decode_tuning_name(&bytes[6..6 + BULK_NAME_LEN])?;
        let mut words = [MtsFrequencyWord::NoChange; NOTE_COUNT];
        let data_start = 6 + BULK_NAME_LEN;
        for (idx, slot) in words.iter_mut().enumerate() {
            let base = data_start + idx * 3;
            *slot = MtsFrequencyWord::from_bytes([bytes[base], bytes[base + 1], bytes[base + 2]])?;
        }
        Ok(Self {
            device_id,
            program,
            name,
            table: MtsTuningTable::from_words(&words),
            checksum: actual_checksum,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtsSingleNoteChangeMessage {
    pub device_id: u8,
    pub bank: Option<u8>,
    pub program: u8,
    pub changes: Vec<MtsNoteChange>,
}

impl MtsSingleNoteChangeMessage {
    pub fn build(
        device_id: u8,
        bank: Option<u8>,
        program: u8,
        changes: Vec<MtsNoteChange>,
        policy: MtsDuplicatePolicy,
    ) -> Result<Self, MtsError> {
        validate_7bit_id(device_id, "device")?;
        if let Some(b) = bank {
            validate_7bit_id(b, "bank")?;
        }
        validate_7bit_id(program, "program")?;
        if changes.is_empty() {
            return Err(MtsError::EmptyChangeSet);
        }
        if changes.len() > DATA_BYTE_MAX as usize {
            return Err(MtsError::InvalidChangeCount {
                count: changes.len().min(u8::MAX as usize) as u8,
            });
        }
        let mut seen = BTreeSet::new();
        for change in &changes {
            if change.key > DATA_BYTE_MAX {
                return Err(MtsError::KeyOutOfRange { key: change.key });
            }
            if policy == MtsDuplicatePolicy::Reject && !seen.insert(change.key) {
                return Err(MtsError::DuplicateKeyInBatch { key: change.key });
            }
        }
        Ok(Self {
            device_id,
            bank,
            program,
            changes,
        })
    }

    pub fn encode_sysex(&self) -> Result<Vec<u8>, MtsError> {
        validate_7bit_id(self.device_id, "device")?;
        validate_7bit_id(self.program, "program")?;
        if self.changes.is_empty() || self.changes.len() > DATA_BYTE_MAX as usize {
            return Err(MtsError::InvalidChangeCount {
                count: self.changes.len().min(u8::MAX as usize) as u8,
            });
        }
        let header_extra = if self.bank.is_some() { 1 } else { 0 };
        let mut frame = Vec::with_capacity(8 + header_extra + self.changes.len() * 4);
        frame.push(SYSEX_START);
        frame.push(UNIVERSAL_REAL_TIME);
        frame.push(self.device_id);
        frame.push(SUB_ID_TUNING);
        match self.bank {
            Some(bank_id) => {
                validate_7bit_id(bank_id, "bank")?;
                frame.push(SUB_ID_SINGLE_NOTE_BANK);
                frame.push(bank_id);
            }
            None => {
                frame.push(SUB_ID_SINGLE_NOTE);
            }
        }
        frame.push(self.program);
        frame.push(self.changes.len() as u8);
        for change in &self.changes {
            if change.key > DATA_BYTE_MAX {
                return Err(MtsError::KeyOutOfRange { key: change.key });
            }
            frame.push(change.key);
            frame.extend_from_slice(&change.word.to_bytes());
        }
        frame.push(SYSEX_END);
        Ok(frame)
    }

    pub fn decode_sysex(bytes: &[u8], policy: MtsDuplicatePolicy) -> Result<Self, MtsError> {
        if bytes.len() < 8 || bytes[0] != SYSEX_START || bytes[bytes.len() - 1] != SYSEX_END {
            return Err(MtsError::InvalidSysExFrame {
                length: bytes.len(),
            });
        }
        if bytes[1] != UNIVERSAL_REAL_TIME {
            return Err(MtsError::InvalidUniversalHeader {
                byte: bytes[1],
                expected: UNIVERSAL_REAL_TIME,
            });
        }
        if bytes[3] != SUB_ID_TUNING {
            return Err(MtsError::InvalidSubId {
                offset: 3,
                value: bytes[3],
                expected: SUB_ID_TUNING,
            });
        }
        let sub_id2 = bytes[4];
        let (bank, program_offset, count_offset, data_offset) = if sub_id2 == SUB_ID_SINGLE_NOTE {
            (None, 5usize, 6usize, 7usize)
        } else if sub_id2 == SUB_ID_SINGLE_NOTE_BANK {
            if bytes.len() < 9 {
                return Err(MtsError::InvalidSysExFrame {
                    length: bytes.len(),
                });
            }
            (Some(bytes[5]), 6usize, 7usize, 8usize)
        } else {
            return Err(MtsError::InvalidSubId {
                offset: 4,
                value: sub_id2,
                expected: SUB_ID_SINGLE_NOTE,
            });
        };
        for (offset, b) in bytes.iter().enumerate().take(bytes.len() - 1).skip(1) {
            if *b > DATA_BYTE_MAX {
                return Err(MtsError::InvalidDataByte { offset, value: *b });
            }
        }
        let count = bytes[count_offset];
        if count == 0 || count > DATA_BYTE_MAX {
            return Err(MtsError::InvalidChangeCount { count });
        }
        let expected_len = data_offset + (count as usize) * 4 + 1;
        if bytes.len() != expected_len {
            return Err(MtsError::InvalidSingleNoteLength {
                actual: bytes.len(),
                expected: expected_len,
            });
        }
        let mut changes = Vec::with_capacity(count as usize);
        for idx in 0..(count as usize) {
            let base = data_offset + idx * 4;
            let key = bytes[base];
            let word =
                MtsFrequencyWord::from_bytes([bytes[base + 1], bytes[base + 2], bytes[base + 3]])?;
            changes.push(MtsNoteChange::new(key, word)?);
        }
        Self::build(bytes[2], bank, bytes[program_offset], changes, policy)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtsProgramBank {
    programs: BTreeMap<(u8, u8), MtsTuningTable>,
}

impl MtsProgramBank {
    pub fn new() -> Self {
        Self {
            programs: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, bank: u8, program: u8, table: MtsTuningTable) -> Result<(), MtsError> {
        validate_7bit_id(bank, "bank")?;
        validate_7bit_id(program, "program")?;
        self.programs.insert((bank, program), table);
        Ok(())
    }

    pub fn get(&self, bank: u8, program: u8) -> Result<&MtsTuningTable, MtsError> {
        validate_7bit_id(bank, "bank")?;
        validate_7bit_id(program, "program")?;
        self.programs
            .get(&(bank, program))
            .ok_or(MtsError::ProgramNotFound { bank, program })
    }

    pub fn apply_single_note_message(
        &mut self,
        msg: &MtsSingleNoteChangeMessage,
        policy: MtsDuplicatePolicy,
    ) -> Result<BTreeSet<u8>, MtsError> {
        let bank_id = match msg.bank {
            Some(id) => id,
            None => 0,
        };
        let table =
            self.programs
                .get_mut(&(bank_id, msg.program))
                .ok_or(MtsError::ProgramNotFound {
                    bank: bank_id,
                    program: msg.program,
                })?;
        table.apply_changes(&msg.changes, policy)
    }

    pub fn program_count(&self) -> usize {
        self.programs.len()
    }
}

impl Default for MtsProgramBank {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
