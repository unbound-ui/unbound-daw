use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_REALTIME_ID: u8 = 0x7F;
const ALL_CALL_DEVICE_ID: u8 = 0x7F;
const SUB_ID_TUNING_STANDARD: u8 = 0x08;
const SUB_ID_REALTIME_SINGLE_NOTE: u8 = 0x02;
const SUB_ID_REALTIME_SINGLE_NOTE_WITH_BANK: u8 = 0x07;
const MAX_DATA_BYTE: u8 = 0x7F;
const MAX_ENTRIES_PER_MESSAGE: usize = 127;
const FRACTION_STEPS_PER_SEMITONE: u32 = 16_384;
const FRACTION_STEPS_PER_SEMITONE_F64: f64 = 16_384.0;
const MAX_ENCODABLE_SCALED_PITCH: u32 = 128 * FRACTION_STEPS_PER_SEMITONE - 1;
const DEFAULT_A4_HZ: f64 = 440.0;
const A4_MIDI_KEY: f64 = 69.0;
const SEMITONES_PER_OCTAVE: f64 = 12.0;
const CENTS_PER_SEMITONE: f64 = 100.0;
const MIN_REF_A4_HZ: f64 = 200.0;
const MAX_REF_A4_HZ: f64 = 880.0;

#[derive(Debug, Clone, PartialEq)]
pub enum TuningSpecError {
    MessageTooShort {
        actual: usize,
        expected_min: usize,
    },
    InvalidSysExFraming {
        start: u8,
        end: u8,
    },
    InvalidUniversalRealtimeId {
        actual: u8,
    },
    InvalidTuningSubId1 {
        actual: u8,
    },
    UnsupportedTuningSubId2 {
        actual: u8,
    },
    DataByteOutOfRange {
        field: &'static str,
        value: u8,
    },
    InvalidEntryCount {
        count: u8,
    },
    LengthMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidSemitones {
        value: f64,
    },
    InvalidFrequencyHz {
        value: f64,
    },
    InvalidReferenceA4Hz {
        value: f64,
    },
    ReservedSentinelValue,
    InvalidMidiKey {
        key: u8,
    },
    DuplicateMidiKey {
        key: u8,
    },
    NoChangeWordNotAllowed,
    DeviceIdMismatch {
        message_device: u8,
        local_device: u8,
    },
    EmptyDiff,
    SlotNotFound {
        bank: u8,
        program: u8,
    },
}

impl fmt::Display for TuningSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MessageTooShort {
                actual,
                expected_min,
            } => write!(
                f,
                "系统独占调音报文长度过短：实际 {actual} 字节，至少需要 {expected_min} 字节"
            ),
            Self::InvalidSysExFraming { start, end } => {
                write!(
                    f,
                    "无效的系统独占首尾字节：起始 {start:#04X}，结束 {end:#04X}，应为 0xF0 与 0xF7"
                )
            }
            Self::InvalidUniversalRealtimeId { actual } => {
                write!(f, "无效的通用实时标识：{actual:#04X}，应为 0x7F")
            }
            Self::InvalidTuningSubId1 { actual } => {
                write!(f, "无效的调音标准子标识一：{actual:#04X}，应为 0x08")
            }
            Self::UnsupportedTuningSubId2 { actual } => {
                write!(
                    f,
                    "不支持的实时单音调音子标识二：{actual:#04X}，仅支持 0x02 或 0x07"
                )
            }
            Self::DataByteOutOfRange { field, value } => {
                write!(f, "字段 {field} 超出 7 位数据范围：{value:#04X}")
            }
            Self::InvalidEntryCount { count } => {
                write!(f, "调音变更条目数量无效：{count}，有效范围为 1..=127")
            }
            Self::LengthMismatch { expected, actual } => {
                write!(
                    f,
                    "报文长度与声明的条目数量不一致：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidSemitones { value } => {
                write!(f, "半音数值无效或超出范围：{value}")
            }
            Self::InvalidFrequencyHz { value } => {
                write!(f, "目标频率无效或非有限正数：{value}")
            }
            Self::InvalidReferenceA4Hz { value } => {
                write!(
                    f,
                    "参考标准音高 A4 频率超出合理范围：{value} Hz，有效范围为 {MIN_REF_A4_HZ}..={MAX_REF_A4_HZ} Hz"
                )
            }
            Self::ReservedSentinelValue => {
                write!(
                    f,
                    "频率值命中保留哨兵 0x7F 0x7F 0x7F（表示保持不变），无法编码为有效音高"
                )
            }
            Self::InvalidMidiKey { key } => {
                write!(f, "MIDI 键号超出范围：{key}，有效范围为 0..=127")
            }
            Self::DuplicateMidiKey { key } => {
                write!(f, "单音调音报文中出现重复的 MIDI 键号：{key}")
            }
            Self::NoChangeWordNotAllowed => {
                write!(f, "当前操作不允许使用保持不变哨兵字")
            }
            Self::DeviceIdMismatch {
                message_device,
                local_device,
            } => write!(
                f,
                "设备标识不匹配：报文设备 {message_device:#04X}，本地设备 {local_device:#04X}"
            ),
            Self::EmptyDiff => {
                write!(f, "两份调音快照之间不存在任何音高差异")
            }
            Self::SlotNotFound { bank, program } => {
                write!(f, "未找到对应的调音库槽位：库 {bank}，程序 {program}")
            }
        }
    }
}

impl std::error::Error for TuningSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceId(u8);

impl DeviceId {
    pub fn new(raw: u8) -> Result<Self, TuningSpecError> {
        ensure_data_byte("设备标识", raw)?;
        Ok(Self(raw))
    }

    pub fn all_call() -> Self {
        Self(ALL_CALL_DEVICE_ID)
    }

    pub fn raw(self) -> u8 {
        self.0
    }

    pub fn is_all_call(self) -> bool {
        self.0 == ALL_CALL_DEVICE_ID
    }

    pub fn matches_target(self, local: Self) -> bool {
        self.is_all_call() || self.0 == local.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TuningAddress {
    ProgramOnly { program: u8 },
    BankAndProgram { bank: u8, program: u8 },
}

impl TuningAddress {
    pub fn program_only(program: u8) -> Result<Self, TuningSpecError> {
        ensure_data_byte("调音程序号", program)?;
        Ok(Self::ProgramOnly { program })
    }

    pub fn bank_and_program(bank: u8, program: u8) -> Result<Self, TuningSpecError> {
        ensure_data_byte("调音库号", bank)?;
        ensure_data_byte("调音程序号", program)?;
        Ok(Self::BankAndProgram { bank, program })
    }

    pub fn sub_id2(self) -> u8 {
        match self {
            Self::ProgramOnly { .. } => SUB_ID_REALTIME_SINGLE_NOTE,
            Self::BankAndProgram { .. } => SUB_ID_REALTIME_SINGLE_NOTE_WITH_BANK,
        }
    }

    pub fn bank(self) -> Option<u8> {
        match self {
            Self::ProgramOnly { .. } => None,
            Self::BankAndProgram { bank, .. } => Some(bank),
        }
    }

    pub fn program(self) -> u8 {
        match self {
            Self::ProgramOnly { program } | Self::BankAndProgram { program, .. } => program,
        }
    }

    pub fn slot_key(self) -> (u8, u8) {
        (self.bank().unwrap_or(0), self.program())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtsFrequencyWord {
    Pitch {
        semitone: u8,
        frac_msb: u8,
        frac_lsb: u8,
    },
    NoChange,
}

impl MtsFrequencyWord {
    pub fn from_bytes(bytes: [u8; 3]) -> Result<Self, TuningSpecError> {
        ensure_data_byte("半音字节", bytes[0])?;
        ensure_data_byte("小数高字节", bytes[1])?;
        ensure_data_byte("小数低字节", bytes[2])?;
        if bytes == [MAX_DATA_BYTE, MAX_DATA_BYTE, MAX_DATA_BYTE] {
            return Ok(Self::NoChange);
        }
        Ok(Self::Pitch {
            semitone: bytes[0],
            frac_msb: bytes[1],
            frac_lsb: bytes[2],
        })
    }

    pub fn to_bytes(self) -> [u8; 3] {
        match self {
            Self::NoChange => [MAX_DATA_BYTE, MAX_DATA_BYTE, MAX_DATA_BYTE],
            Self::Pitch {
                semitone,
                frac_msb,
                frac_lsb,
            } => [semitone, frac_msb, frac_lsb],
        }
    }

    pub fn from_semitones(semitones: f64) -> Result<Self, TuningSpecError> {
        if !semitones.is_finite() || semitones < 0.0 {
            return Err(TuningSpecError::InvalidSemitones { value: semitones });
        }
        let max_semitones =
            f64::from(MAX_ENCODABLE_SCALED_PITCH - 1) / FRACTION_STEPS_PER_SEMITONE_F64;
        if semitones > max_semitones + 0.5 / FRACTION_STEPS_PER_SEMITONE_F64 {
            return Err(TuningSpecError::InvalidSemitones { value: semitones });
        }
        let scaled = (semitones * FRACTION_STEPS_PER_SEMITONE_F64).round() as u32;
        if scaled >= MAX_ENCODABLE_SCALED_PITCH {
            return Err(TuningSpecError::ReservedSentinelValue);
        }
        let semitone = (scaled / FRACTION_STEPS_PER_SEMITONE) as u8;
        let fraction = scaled % FRACTION_STEPS_PER_SEMITONE;
        let frac_msb = ((fraction >> 7) & MAX_DATA_BYTE as u32) as u8;
        let frac_lsb = (fraction & MAX_DATA_BYTE as u32) as u8;
        Ok(Self::Pitch {
            semitone,
            frac_msb,
            frac_lsb,
        })
    }

    pub fn to_semitones(self) -> Option<f64> {
        match self {
            Self::NoChange => None,
            Self::Pitch {
                semitone,
                frac_msb,
                frac_lsb,
            } => {
                let fraction = (u32::from(frac_msb) << 7) | u32::from(frac_lsb);
                Some(f64::from(semitone) + f64::from(fraction) / FRACTION_STEPS_PER_SEMITONE_F64)
            }
        }
    }

    pub fn from_hz(hz: f64, ref_a4_hz: f64) -> Result<Self, TuningSpecError> {
        validate_ref_a4_hz(ref_a4_hz)?;
        if !hz.is_finite() || hz <= 0.0 {
            return Err(TuningSpecError::InvalidFrequencyHz { value: hz });
        }
        let semitones = A4_MIDI_KEY + SEMITONES_PER_OCTAVE * (hz / ref_a4_hz).log2();
        Self::from_semitones(semitones)
    }

    pub fn to_hz(self, ref_a4_hz: f64) -> Result<Option<f64>, TuningSpecError> {
        validate_ref_a4_hz(ref_a4_hz)?;
        Ok(self.to_semitones().map(|semitones| {
            ref_a4_hz * 2.0_f64.powf((semitones - A4_MIDI_KEY) / SEMITONES_PER_OCTAVE)
        }))
    }

    pub fn from_key_cents(midi_key: u8, cents_offset: f64) -> Result<Self, TuningSpecError> {
        ensure_midi_key(midi_key)?;
        if !cents_offset.is_finite() {
            return Err(TuningSpecError::InvalidSemitones {
                value: cents_offset / CENTS_PER_SEMITONE,
            });
        }
        let target = f64::from(midi_key) + cents_offset / CENTS_PER_SEMITONE;
        Self::from_semitones(target)
    }

    pub fn cents_offset_from_key(self, midi_key: u8) -> Result<Option<f64>, TuningSpecError> {
        ensure_midi_key(midi_key)?;
        Ok(self
            .to_semitones()
            .map(|semitones| (semitones - f64::from(midi_key)) * CENTS_PER_SEMITONE))
    }

    pub fn is_no_change(self) -> bool {
        matches!(self, Self::NoChange)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SingleNoteTuningEntry {
    pub key: u8,
    pub word: MtsFrequencyWord,
}

impl SingleNoteTuningEntry {
    pub fn new(key: u8, word: MtsFrequencyWord) -> Result<Self, TuningSpecError> {
        ensure_midi_key(key)?;
        Ok(Self { key, word })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateKeyPolicy {
    RejectDuplicate,
    LastWriteWins,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniversalRealtimeTuningMessage {
    device_id: DeviceId,
    address: TuningAddress,
    entries: Vec<SingleNoteTuningEntry>,
}

impl UniversalRealtimeTuningMessage {
    pub fn new(
        device_id: DeviceId,
        address: TuningAddress,
        entries: Vec<SingleNoteTuningEntry>,
        duplicate_policy: DuplicateKeyPolicy,
    ) -> Result<Self, TuningSpecError> {
        if entries.is_empty() || entries.len() > MAX_ENTRIES_PER_MESSAGE {
            return Err(TuningSpecError::InvalidEntryCount {
                count: entries.len().min(u8::MAX as usize) as u8,
            });
        }
        let mut normalized = Vec::with_capacity(entries.len());
        let mut seen = BTreeSet::new();
        for entry in entries {
            ensure_midi_key(entry.key)?;
            if let MtsFrequencyWord::Pitch {
                semitone,
                frac_msb,
                frac_lsb,
            } = entry.word
            {
                ensure_data_byte("半音字节", semitone)?;
                ensure_data_byte("小数高字节", frac_msb)?;
                ensure_data_byte("小数低字节", frac_lsb)?;
            }
            if !seen.insert(entry.key) {
                match duplicate_policy {
                    DuplicateKeyPolicy::RejectDuplicate => {
                        return Err(TuningSpecError::DuplicateMidiKey { key: entry.key });
                    }
                    DuplicateKeyPolicy::LastWriteWins => {
                        normalized
                            .retain(|existing: &SingleNoteTuningEntry| existing.key != entry.key);
                    }
                }
            }
            normalized.push(entry);
        }
        Ok(Self {
            device_id,
            address,
            entries: normalized,
        })
    }

    pub fn device_id(&self) -> DeviceId {
        self.device_id
    }

    pub fn address(&self) -> TuningAddress {
        self.address
    }

    pub fn entries(&self) -> &[SingleNoteTuningEntry] {
        &self.entries
    }

    pub fn active_entry_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| !entry.word.is_no_change())
            .count()
    }

    pub fn has_no_change_entries(&self) -> bool {
        self.entries.iter().any(|entry| entry.word.is_no_change())
    }

    pub fn encode(&self) -> Result<Vec<u8>, TuningSpecError> {
        let count = self.entries.len();
        if count == 0 || count > MAX_ENTRIES_PER_MESSAGE {
            return Err(TuningSpecError::InvalidEntryCount {
                count: count.min(u8::MAX as usize) as u8,
            });
        }
        let mut out = Vec::with_capacity(9 + count * 4);
        out.push(SYSEX_START);
        out.push(UNIVERSAL_REALTIME_ID);
        out.push(self.device_id.raw());
        out.push(SUB_ID_TUNING_STANDARD);
        match self.address {
            TuningAddress::ProgramOnly { program } => {
                out.push(SUB_ID_REALTIME_SINGLE_NOTE);
                out.push(program);
            }
            TuningAddress::BankAndProgram { bank, program } => {
                out.push(SUB_ID_REALTIME_SINGLE_NOTE_WITH_BANK);
                out.push(bank);
                out.push(program);
            }
        }
        out.push(count as u8);
        for entry in &self.entries {
            ensure_midi_key(entry.key)?;
            let word_bytes = entry.word.to_bytes();
            out.push(entry.key);
            out.push(word_bytes[0]);
            out.push(word_bytes[1]);
            out.push(word_bytes[2]);
        }
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn decode(
        bytes: &[u8],
        duplicate_policy: DuplicateKeyPolicy,
    ) -> Result<Self, TuningSpecError> {
        let expected_min = 12;
        if bytes.len() < expected_min {
            return Err(TuningSpecError::MessageTooShort {
                actual: bytes.len(),
                expected_min,
            });
        }
        let start = bytes[0];
        let end = bytes[bytes.len() - 1];
        if start != SYSEX_START || end != SYSEX_END {
            return Err(TuningSpecError::InvalidSysExFraming { start, end });
        }
        if bytes[1] != UNIVERSAL_REALTIME_ID {
            return Err(TuningSpecError::InvalidUniversalRealtimeId { actual: bytes[1] });
        }
        let device_id = DeviceId::new(bytes[2])?;
        if bytes[3] != SUB_ID_TUNING_STANDARD {
            return Err(TuningSpecError::InvalidTuningSubId1 { actual: bytes[3] });
        }
        let (address, count_idx) = match bytes[4] {
            SUB_ID_REALTIME_SINGLE_NOTE => (TuningAddress::program_only(bytes[5])?, 6),
            SUB_ID_REALTIME_SINGLE_NOTE_WITH_BANK => {
                (TuningAddress::bank_and_program(bytes[5], bytes[6])?, 7)
            }
            other => {
                return Err(TuningSpecError::UnsupportedTuningSubId2 { actual: other });
            }
        };
        let count_raw = bytes[count_idx];
        ensure_data_byte("条目数量", count_raw)?;
        let count = usize::from(count_raw);
        if count == 0 || count > MAX_ENTRIES_PER_MESSAGE {
            return Err(TuningSpecError::InvalidEntryCount { count: count_raw });
        }
        let payload_start = count_idx + 1;
        let expected_len = payload_start + count * 4 + 1;
        if bytes.len() != expected_len {
            return Err(TuningSpecError::LengthMismatch {
                expected: expected_len,
                actual: bytes.len(),
            });
        }
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let base = payload_start + index * 4;
            let key = bytes[base];
            let word =
                MtsFrequencyWord::from_bytes([bytes[base + 1], bytes[base + 2], bytes[base + 3]])?;
            entries.push(SingleNoteTuningEntry::new(key, word)?);
        }
        Self::new(device_id, address, entries, duplicate_policy)
    }

    pub fn audit(&self, ref_a4_hz: f64) -> Result<SysExAuditReport, TuningSpecError> {
        validate_ref_a4_hz(ref_a4_hz)?;
        let mut unique_keys = BTreeSet::new();
        let mut no_change_count = 0usize;
        let mut min_hz: Option<f64> = None;
        let mut max_hz: Option<f64> = None;
        for entry in &self.entries {
            unique_keys.insert(entry.key);
            match entry.word.to_hz(ref_a4_hz)? {
                None => {
                    no_change_count += 1;
                }
                Some(hz) => {
                    min_hz = Some(match min_hz {
                        Some(current) => current.min(hz),
                        None => hz,
                    });
                    max_hz = Some(match max_hz {
                        Some(current) => current.max(hz),
                        None => hz,
                    });
                }
            }
        }
        Ok(SysExAuditReport {
            sub_id2: self.address.sub_id2(),
            device_id: self.device_id.raw(),
            is_all_call: self.device_id.is_all_call(),
            bank: self.address.bank(),
            program: self.address.program(),
            entry_count: self.entries.len(),
            unique_key_count: unique_keys.len(),
            no_change_count,
            min_hz,
            max_hz,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SysExAuditReport {
    pub sub_id2: u8,
    pub device_id: u8,
    pub is_all_call: bool,
    pub bank: Option<u8>,
    pub program: u8,
    pub entry_count: usize,
    pub unique_key_count: usize,
    pub no_change_count: usize,
    pub min_hz: Option<f64>,
    pub max_hz: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApplyReport {
    pub updated_keys: BTreeSet<u8>,
    pub skipped_no_change_keys: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningTableSnapshot {
    ref_a4_hz: f64,
    keys: BTreeMap<u8, MtsFrequencyWord>,
}

impl TuningTableSnapshot {
    pub fn equal_temperament(ref_a4_hz: f64) -> Result<Self, TuningSpecError> {
        validate_ref_a4_hz(ref_a4_hz)?;
        let mut keys = BTreeMap::new();
        for key in 0..=MAX_DATA_BYTE {
            let word = MtsFrequencyWord::Pitch {
                semitone: key,
                frac_msb: 0,
                frac_lsb: 0,
            };
            keys.insert(key, word);
        }
        Ok(Self { ref_a4_hz, keys })
    }

    pub fn standard_440() -> Self {
        let mut keys = BTreeMap::new();
        for key in 0..=MAX_DATA_BYTE {
            keys.insert(
                key,
                MtsFrequencyWord::Pitch {
                    semitone: key,
                    frac_msb: 0,
                    frac_lsb: 0,
                },
            );
        }
        Self {
            ref_a4_hz: DEFAULT_A4_HZ,
            keys,
        }
    }

    pub fn ref_a4_hz(&self) -> f64 {
        self.ref_a4_hz
    }

    pub fn word_for_key(&self, key: u8) -> Result<MtsFrequencyWord, TuningSpecError> {
        ensure_midi_key(key)?;
        Ok(self
            .keys
            .get(&key)
            .copied()
            .unwrap_or(MtsFrequencyWord::Pitch {
                semitone: key,
                frac_msb: 0,
                frac_lsb: 0,
            }))
    }

    pub fn set_key_word(&mut self, key: u8, word: MtsFrequencyWord) -> Result<(), TuningSpecError> {
        ensure_midi_key(key)?;
        if word.is_no_change() {
            return Err(TuningSpecError::NoChangeWordNotAllowed);
        }
        self.keys.insert(key, word);
        Ok(())
    }

    pub fn apply_message(
        &mut self,
        message: &UniversalRealtimeTuningMessage,
        local_device: DeviceId,
    ) -> Result<ApplyReport, TuningSpecError> {
        if !message.device_id().matches_target(local_device) {
            return Err(TuningSpecError::DeviceIdMismatch {
                message_device: message.device_id().raw(),
                local_device: local_device.raw(),
            });
        }
        let mut updated_keys = BTreeSet::new();
        let mut skipped_no_change_keys = BTreeSet::new();
        for entry in message.entries() {
            if entry.word.is_no_change() {
                skipped_no_change_keys.insert(entry.key);
            } else {
                self.keys.insert(entry.key, entry.word);
                updated_keys.insert(entry.key);
            }
        }
        Ok(ApplyReport {
            updated_keys,
            skipped_no_change_keys,
        })
    }

    pub fn frequency_hz(&self, key: u8) -> Result<f64, TuningSpecError> {
        let word = self.word_for_key(key)?;
        word.to_hz(self.ref_a4_hz)?
            .ok_or(TuningSpecError::NoChangeWordNotAllowed)
    }

    pub fn cents_deviation(&self, key: u8) -> Result<f64, TuningSpecError> {
        let word = self.word_for_key(key)?;
        word.cents_offset_from_key(key)?
            .ok_or(TuningSpecError::NoChangeWordNotAllowed)
    }

    pub fn diff_to_message(
        &self,
        target: &Self,
        device_id: DeviceId,
        address: TuningAddress,
    ) -> Result<UniversalRealtimeTuningMessage, TuningSpecError> {
        let mut entries = Vec::new();
        for key in 0..=MAX_DATA_BYTE {
            let current = self.word_for_key(key)?;
            let desired = target.word_for_key(key)?;
            if current != desired {
                entries.push(SingleNoteTuningEntry::new(key, desired)?);
            }
        }
        if entries.is_empty() {
            return Err(TuningSpecError::EmptyDiff);
        }
        UniversalRealtimeTuningMessage::new(
            device_id,
            address,
            entries,
            DuplicateKeyPolicy::RejectDuplicate,
        )
    }
}

#[derive(Debug, Clone)]
pub struct TuningBankRegistry {
    local_device: DeviceId,
    default_ref_a4_hz: f64,
    slots: BTreeMap<(u8, u8), TuningTableSnapshot>,
    active_banks: BTreeSet<u8>,
}

impl TuningBankRegistry {
    pub fn new(local_device: DeviceId, default_ref_a4_hz: f64) -> Result<Self, TuningSpecError> {
        validate_ref_a4_hz(default_ref_a4_hz)?;
        Ok(Self {
            local_device,
            default_ref_a4_hz,
            slots: BTreeMap::new(),
            active_banks: BTreeSet::new(),
        })
    }

    pub fn apply_realtime_bytes(&mut self, bytes: &[u8]) -> Result<ApplyReport, TuningSpecError> {
        let message =
            UniversalRealtimeTuningMessage::decode(bytes, DuplicateKeyPolicy::LastWriteWins)?;
        let slot_key = message.address().slot_key();
        let entry = self
            .slots
            .entry(slot_key)
            .or_insert_with(|| TuningTableSnapshot {
                ref_a4_hz: self.default_ref_a4_hz,
                keys: build_equal_temperament_map(),
            });
        let report = entry.apply_message(&message, self.local_device)?;
        self.active_banks.insert(slot_key.0);
        Ok(report)
    }

    pub fn snapshot(&self, bank: u8, program: u8) -> Result<&TuningTableSnapshot, TuningSpecError> {
        ensure_data_byte("调音库号", bank)?;
        ensure_data_byte("调音程序号", program)?;
        self.slots
            .get(&(bank, program))
            .ok_or(TuningSpecError::SlotNotFound { bank, program })
    }

    pub fn active_banks(&self) -> &BTreeSet<u8> {
        &self.active_banks
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }
}

fn build_equal_temperament_map() -> BTreeMap<u8, MtsFrequencyWord> {
    let mut keys = BTreeMap::new();
    for key in 0..=MAX_DATA_BYTE {
        keys.insert(
            key,
            MtsFrequencyWord::Pitch {
                semitone: key,
                frac_msb: 0,
                frac_lsb: 0,
            },
        );
    }
    keys
}

fn ensure_data_byte(field: &'static str, value: u8) -> Result<(), TuningSpecError> {
    if value > MAX_DATA_BYTE {
        return Err(TuningSpecError::DataByteOutOfRange { field, value });
    }
    Ok(())
}

fn ensure_midi_key(key: u8) -> Result<(), TuningSpecError> {
    if key > MAX_DATA_BYTE {
        return Err(TuningSpecError::InvalidMidiKey { key });
    }
    Ok(())
}

fn validate_ref_a4_hz(value: f64) -> Result<(), TuningSpecError> {
    if !value.is_finite() || !(MIN_REF_A4_HZ..=MAX_REF_A4_HZ).contains(&value) {
        return Err(TuningSpecError::InvalidReferenceA4Hz { value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
