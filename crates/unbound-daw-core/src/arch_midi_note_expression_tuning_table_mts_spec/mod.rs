use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const A4_MIDI_NOTE: u8 = 69;
const DEFAULT_A4_HZ: f64 = 440.0;
const MIN_REFERENCE_HZ: f64 = 200.0;
const MAX_REFERENCE_HZ: f64 = 1000.0;
const MIN_FREQ_HZ: f64 = 8.175798915643707;
const MAX_FREQ_HZ: f64 = 13289.750134832078;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MTS_TABLE_LEN: usize = 128;
const MTS_NAME_BYTES: usize = 16;
const MTS_BULK_DUMP_LEN: usize = 408;
const MTS_NO_CHANGE: u8 = 0x7F;
const MTS_FRACTION_STEPS: f64 = 16384.0;
const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const SYSEX_NON_REALTIME: u8 = 0x7E;
const SYSEX_REALTIME: u8 = 0x7F;
const MTS_SUB_ID_1: u8 = 0x08;
const MTS_SUB_ID_2_BULK_DUMP: u8 = 0x01;
const MTS_SUB_ID_2_SINGLE_NOTE_RT: u8 = 0x02;
const MTS_SUB_ID_2_OCTAVE_1BYTE: u8 = 0x08;
const MTS_SUB_ID_2_OCTAVE_2BYTE: u8 = 0x09;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuningSpecError {
    InvalidMidiNote(u8),
    InvalidChannel(u8),
    InvalidReferencePitch(String),
    InvalidFrequency(String),
    InvalidCentsOffset(String),
    InvalidMtsBytes { reason: String },
    InvalidMtsChecksum { expected: u8, actual: u8 },
    EmptyScaleName,
    EmptyTableId,
    EmptyExpressionId,
    InvalidExpressionValue(String),
    InvalidExpressionRange(String),
    InvalidPitchBendRange(String),
    DuplicateTuningTable(String),
    TuningTableNotFound(String),
    ActiveTableLocked(String),
    InvalidOctaveRatio(String),
    UnsupportedProgramIndex(u8),
    UnsupportedBankIndex(u8),
    EmptyBatchChange,
    InvalidDeviceId(u8),
    InvalidScaleDegreeCount(usize),
    DuplicateNoteExpression(String),
    NoteExpressionNotFound(String),
    InvariantViolation(String),
}

impl fmt::Display for TuningSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote(note) => {
                write!(f, "无效的 MIDI 音符编号：{}（允许范围 0..=127）", note)
            }
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 通道编号：{}（允许范围 0..=15）", ch)
            }
            Self::InvalidReferencePitch(msg) => write!(f, "无效的基准音高频率：{}", msg),
            Self::InvalidFrequency(msg) => write!(f, "无效的音频频率值：{}", msg),
            Self::InvalidCentsOffset(msg) => write!(f, "无效的音分偏移量：{}", msg),
            Self::InvalidMtsBytes { reason } => write!(f, "MTS 系统专属消息字节非法：{}", reason),
            Self::InvalidMtsChecksum { expected, actual } => write!(
                f,
                "MTS 校验和不匹配：期望 0x{:02X}，实际 0x{:02X}",
                expected, actual
            ),
            Self::EmptyScaleName => write!(f, "律表名称不能为空"),
            Self::EmptyTableId => write!(f, "律表标识不能为空"),
            Self::EmptyExpressionId => write!(f, "音符表情轨道标识不能为空"),
            Self::InvalidExpressionValue(msg) => write!(f, "无效的音符表情数值：{}", msg),
            Self::InvalidExpressionRange(msg) => write!(f, "无效的音符表情取值范围：{}", msg),
            Self::InvalidPitchBendRange(msg) => write!(f, "无效的弯音范围：{}", msg),
            Self::DuplicateTuningTable(id) => write!(f, "律表标识已存在：{}", id),
            Self::TuningTableNotFound(id) => write!(f, "未找到指定律表：{}", id),
            Self::ActiveTableLocked(id) => write!(f, "律表已锁定，禁止修改或删除：{}", id),
            Self::InvalidOctaveRatio(msg) => write!(f, "无效的八度音程比例：{}", msg),
            Self::UnsupportedProgramIndex(prog) => {
                write!(f, "不支持的律表程序号：{}（允许范围 0..=127）", prog)
            }
            Self::UnsupportedBankIndex(bank) => {
                write!(f, "不支持的律表库号：{}（允许范围 0..=127）", bank)
            }
            Self::EmptyBatchChange => write!(f, "批量单音微调变更列表不能为空"),
            Self::InvalidDeviceId(dev) => {
                write!(f, "无效的 MIDI 设备编号：{}（允许范围 0..=127）", dev)
            }
            Self::InvalidScaleDegreeCount(cnt) => {
                write!(f, "无效的音阶级数：{}（必须至少包含 1 个音级）", cnt)
            }
            Self::DuplicateNoteExpression(id) => write!(f, "音符表情轨道已存在：{}", id),
            Self::NoteExpressionNotFound(id) => write!(f, "未找到指定音符表情轨道：{}", id),
            Self::InvariantViolation(msg) => write!(f, "律表映射规范不变量被破坏：{}", msg),
        }
    }
}

impl Error for TuningSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MtsSysExKind {
    BulkDumpNonRealTime,
    SingleNoteRealTime,
    ScaleOctave1Byte,
    ScaleOctave2Byte,
}

impl MtsSysExKind {
    pub fn sub_id_2(self) -> u8 {
        match self {
            Self::BulkDumpNonRealTime => MTS_SUB_ID_2_BULK_DUMP,
            Self::SingleNoteRealTime => MTS_SUB_ID_2_SINGLE_NOTE_RT,
            Self::ScaleOctave1Byte => MTS_SUB_ID_2_OCTAVE_1BYTE,
            Self::ScaleOctave2Byte => MTS_SUB_ID_2_OCTAVE_2BYTE,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BulkDumpNonRealTime => "非实时全量律表转储",
            Self::SingleNoteRealTime => "实时单音微调变更",
            Self::ScaleOctave1Byte => "八度单字节微调映射",
            Self::ScaleOctave2Byte => "八度双字节微调映射",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtsTuningWord {
    semitone: u8,
    msb: u8,
    lsb: u8,
}

impl MtsTuningWord {
    pub fn no_change() -> Self {
        Self {
            semitone: MTS_NO_CHANGE,
            msb: MTS_NO_CHANGE,
            lsb: MTS_NO_CHANGE,
        }
    }

    pub fn is_no_change(self) -> bool {
        self.semitone == MTS_NO_CHANGE && self.msb == MTS_NO_CHANGE && self.lsb == MTS_NO_CHANGE
    }

    pub fn from_bytes(bytes: [u8; 3]) -> Result<Self, TuningSpecError> {
        if bytes[0] > 0x7F || bytes[1] > 0x7F || bytes[2] > 0x7F {
            return Err(TuningSpecError::InvalidMtsBytes {
                reason: "微调字每个字节最高位必须为 0（范围 0x00..=0x7F）".to_string(),
            });
        }
        Ok(Self {
            semitone: bytes[0],
            msb: bytes[1],
            lsb: bytes[2],
        })
    }

    pub fn to_bytes(self) -> [u8; 3] {
        [self.semitone, self.msb, self.lsb]
    }

    pub fn semitone(self) -> u8 {
        self.semitone
    }

    pub fn msb(self) -> u8 {
        self.msb
    }

    pub fn lsb(self) -> u8 {
        self.lsb
    }

    pub fn from_midi_and_cents(midi_note: u8, cents_offset: f64) -> Result<Self, TuningSpecError> {
        validate_midi_note(midi_note)?;
        if !cents_offset.is_finite() {
            return Err(TuningSpecError::InvalidCentsOffset(
                "音分偏移量必须为有限浮点数".to_string(),
            ));
        }
        let total_semitones = f64::from(midi_note) + cents_offset / 100.0;
        Self::from_semitones_f64(total_semitones)
    }

    pub fn from_semitones_f64(semitones: f64) -> Result<Self, TuningSpecError> {
        if !semitones.is_finite() {
            return Err(TuningSpecError::InvalidCentsOffset(
                "半音数值必须为有限浮点数".to_string(),
            ));
        }
        let clamped = semitones.clamp(0.0, f64::from(MAX_MIDI_NOTE));
        let mut base = clamped.floor() as u32;
        let frac = clamped - f64::from(base);
        let mut steps = (frac * MTS_FRACTION_STEPS).round() as u32;
        if steps >= 16384 {
            if base < u32::from(MAX_MIDI_NOTE) {
                base += 1;
                steps = 0;
            } else {
                steps = 16383;
            }
        }
        if base == u32::from(MAX_MIDI_NOTE) && steps == 16383 {
            steps = 16382;
        }
        let msb = ((steps >> 7) & 0x7F) as u8;
        let lsb = (steps & 0x7F) as u8;
        Ok(Self {
            semitone: base as u8,
            msb,
            lsb,
        })
    }

    pub fn from_frequency_hz(freq_hz: f64, reference_hz: f64) -> Result<Self, TuningSpecError> {
        validate_reference_hz(reference_hz)?;
        validate_frequency_hz(freq_hz)?;
        let semitones = f64::from(A4_MIDI_NOTE) + 12.0 * (freq_hz / reference_hz).log2();
        Self::from_semitones_f64(semitones)
    }

    pub fn to_semitones_f64(self) -> Option<f64> {
        if self.is_no_change() {
            return None;
        }
        let steps = (u32::from(self.msb) << 7) | u32::from(self.lsb);
        Some(f64::from(self.semitone) + f64::from(steps) / MTS_FRACTION_STEPS)
    }

    pub fn to_frequency_hz(self, reference_hz: f64) -> Result<Option<f64>, TuningSpecError> {
        validate_reference_hz(reference_hz)?;
        match self.to_semitones_f64() {
            None => Ok(None),
            Some(semi) => Ok(Some(
                reference_hz * 2.0_f64.powf((semi - f64::from(A4_MIDI_NOTE)) / 12.0),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MtsTuningTable {
    table_id: String,
    name: String,
    bank_index: u8,
    program_index: u8,
    reference_note: u8,
    reference_hz: f64,
    locked: bool,
    notes: Vec<MtsTuningWord>,
}

impl MtsTuningTable {
    pub fn new(
        table_id: impl Into<String>,
        name: impl Into<String>,
        bank_index: u8,
        program_index: u8,
        reference_note: u8,
        reference_hz: f64,
        notes: Vec<MtsTuningWord>,
    ) -> Result<Self, TuningSpecError> {
        let table_id = table_id.into();
        let name = name.into();
        if table_id.trim().is_empty() {
            return Err(TuningSpecError::EmptyTableId);
        }
        if name.trim().is_empty() {
            return Err(TuningSpecError::EmptyScaleName);
        }
        if bank_index > MAX_MIDI_NOTE {
            return Err(TuningSpecError::UnsupportedBankIndex(bank_index));
        }
        if program_index > MAX_MIDI_NOTE {
            return Err(TuningSpecError::UnsupportedProgramIndex(program_index));
        }
        validate_midi_note(reference_note)?;
        validate_reference_hz(reference_hz)?;
        if notes.len() != MTS_TABLE_LEN {
            return Err(TuningSpecError::InvalidMtsBytes {
                reason: format!("律表必须包含 128 个音符条目，实际为 {}", notes.len()),
            });
        }
        Ok(Self {
            table_id,
            name,
            bank_index,
            program_index,
            reference_note,
            reference_hz,
            locked: false,
            notes,
        })
    }

    pub fn equal_temperament_12(
        table_id: impl Into<String>,
        reference_hz: f64,
    ) -> Result<Self, TuningSpecError> {
        validate_reference_hz(reference_hz)?;
        let mut notes = Vec::with_capacity(MTS_TABLE_LEN);
        for note in 0..=MAX_MIDI_NOTE {
            notes.push(MtsTuningWord::from_midi_and_cents(note, 0.0)?);
        }
        Self::new(
            table_id,
            "12-TET Equal",
            0,
            0,
            A4_MIDI_NOTE,
            reference_hz,
            notes,
        )
    }

    pub fn from_scale_cents(
        table_id: impl Into<String>,
        name: impl Into<String>,
        program_index: u8,
        root_note: u8,
        reference_hz: f64,
        degree_cents: &[f64],
    ) -> Result<Self, TuningSpecError> {
        validate_midi_note(root_note)?;
        validate_reference_hz(reference_hz)?;
        if degree_cents.is_empty() {
            return Err(TuningSpecError::InvalidScaleDegreeCount(0));
        }
        for &c in degree_cents {
            if !c.is_finite() || !(-1200.0..=2400.0).contains(&c) {
                return Err(TuningSpecError::InvalidOctaveRatio(format!(
                    "音级音分值超出合理范围：{:.3}",
                    c
                )));
            }
        }
        let deg_count = degree_cents.len() as i32;
        let mut notes = Vec::with_capacity(MTS_TABLE_LEN);
        for note in 0..=MAX_MIDI_NOTE {
            let rel = i32::from(note) - i32::from(root_note);
            let octave = rel.div_euclid(deg_count);
            let degree = rel.rem_euclid(deg_count) as usize;
            let semi = f64::from(root_note) + f64::from(octave * 12) + degree_cents[degree] / 100.0;
            notes.push(MtsTuningWord::from_semitones_f64(semi)?);
        }
        Self::new(
            table_id,
            name,
            0,
            program_index,
            A4_MIDI_NOTE,
            reference_hz,
            notes,
        )
    }

    pub fn just_intonation_major(
        table_id: impl Into<String>,
        root_note: u8,
        reference_hz: f64,
    ) -> Result<Self, TuningSpecError> {
        let ratios: [f64; 12] = [
            1.0,
            16.0 / 15.0,
            9.0 / 8.0,
            6.0 / 5.0,
            5.0 / 4.0,
            4.0 / 3.0,
            45.0 / 32.0,
            3.0 / 2.0,
            8.0 / 5.0,
            5.0 / 3.0,
            9.0 / 5.0,
            15.0 / 8.0,
        ];
        let mut cents = Vec::with_capacity(12);
        for r in ratios {
            cents.push(1200.0 * r.log2());
        }
        Self::from_scale_cents(
            table_id,
            "Just Intonation",
            1,
            root_note,
            reference_hz,
            &cents,
        )
    }

    pub fn pythagorean_12(
        table_id: impl Into<String>,
        root_note: u8,
        reference_hz: f64,
    ) -> Result<Self, TuningSpecError> {
        let ratios: [f64; 12] = [
            1.0,
            256.0 / 243.0,
            9.0 / 8.0,
            32.0 / 27.0,
            81.0 / 64.0,
            4.0 / 3.0,
            729.0 / 512.0,
            3.0 / 2.0,
            128.0 / 81.0,
            27.0 / 16.0,
            16.0 / 9.0,
            243.0 / 128.0,
        ];
        let mut cents = Vec::with_capacity(12);
        for r in ratios {
            cents.push(1200.0 * r.log2());
        }
        Self::from_scale_cents(
            table_id,
            "Pythagorean 12",
            2,
            root_note,
            reference_hz,
            &cents,
        )
    }

    pub fn mean_tone_quarter_comma(
        table_id: impl Into<String>,
        root_note: u8,
        reference_hz: f64,
    ) -> Result<Self, TuningSpecError> {
        let cents: [f64; 12] = [
            0.0, 76.049, 193.157, 310.265, 386.314, 503.422, 579.471, 696.578, 772.627, 889.735,
            1006.843, 1082.892,
        ];
        Self::from_scale_cents(
            table_id,
            "Meantone 1/4C",
            3,
            root_note,
            reference_hz,
            &cents,
        )
    }

    pub fn quarter_tone_24_subset(
        table_id: impl Into<String>,
        root_note: u8,
        reference_hz: f64,
    ) -> Result<Self, TuningSpecError> {
        let mut cents = Vec::with_capacity(12);
        for i in 0..12 {
            let offset = if i % 2 == 1 { -50.0 } else { 0.0 };
            cents.push(f64::from(i) * 100.0 + offset);
        }
        Self::from_scale_cents(
            table_id,
            "QuarterTone 24S",
            4,
            root_note,
            reference_hz,
            &cents,
        )
    }

    pub fn table_id(&self) -> &str {
        &self.table_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn bank_index(&self) -> u8 {
        self.bank_index
    }

    pub fn program_index(&self) -> u8 {
        self.program_index
    }

    pub fn reference_note(&self) -> u8 {
        self.reference_note
    }

    pub fn reference_hz(&self) -> f64 {
        self.reference_hz
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn word_for_note(&self, midi_note: u8) -> Result<MtsTuningWord, TuningSpecError> {
        validate_midi_note(midi_note)?;
        Ok(self.notes[usize::from(midi_note)])
    }

    pub fn set_word_for_note(
        &mut self,
        midi_note: u8,
        word: MtsTuningWord,
    ) -> Result<(), TuningSpecError> {
        if self.locked {
            return Err(TuningSpecError::ActiveTableLocked(self.table_id.clone()));
        }
        validate_midi_note(midi_note)?;
        self.notes[usize::from(midi_note)] = word;
        Ok(())
    }

    pub fn semitone_offset_for_note(&self, midi_note: u8) -> Result<f64, TuningSpecError> {
        let word = self.word_for_note(midi_note)?;
        match word.to_semitones_f64() {
            Some(semi) => Ok(semi - f64::from(midi_note)),
            None => Ok(0.0),
        }
    }

    pub fn cents_offset_for_note(&self, midi_note: u8) -> Result<f64, TuningSpecError> {
        Ok(self.semitone_offset_for_note(midi_note)? * 100.0)
    }

    pub fn frequency_for_note(&self, midi_note: u8) -> Result<f64, TuningSpecError> {
        let word = self.word_for_note(midi_note)?;
        match word.to_frequency_hz(self.reference_hz)? {
            Some(hz) => Ok(hz),
            None => Ok(self.reference_hz
                * 2.0_f64.powf((f64::from(midi_note) - f64::from(self.reference_note)) / 12.0)),
        }
    }

    pub fn notes(&self) -> &[MtsTuningWord] {
        &self.notes
    }

    pub fn encode_bulk_dump(&self, device_id: u8) -> Result<Vec<u8>, TuningSpecError> {
        if device_id > MAX_MIDI_NOTE {
            return Err(TuningSpecError::InvalidDeviceId(device_id));
        }
        let mut out = Vec::with_capacity(MTS_BULK_DUMP_LEN);
        out.push(SYSEX_START);
        out.push(SYSEX_NON_REALTIME);
        out.push(device_id);
        out.push(MTS_SUB_ID_1);
        out.push(MTS_SUB_ID_2_BULK_DUMP);
        out.push(self.program_index & 0x7F);

        let mut name_buf = [b' '; MTS_NAME_BYTES];
        for (idx, b) in self.name.bytes().take(MTS_NAME_BYTES).enumerate() {
            name_buf[idx] = if b.is_ascii() && b >= 0x20 && b <= 0x7E {
                b
            } else {
                b'?'
            };
        }
        out.extend_from_slice(&name_buf);

        for word in &self.notes {
            out.extend_from_slice(&word.to_bytes());
        }

        let checksum = xor_checksum(&out[1..]);
        out.push(checksum);
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn decode_bulk_dump(bytes: &[u8]) -> Result<Self, TuningSpecError> {
        if bytes.len() != MTS_BULK_DUMP_LEN {
            return Err(TuningSpecError::InvalidMtsBytes {
                reason: format!(
                    "全量转储长度必须为 {} 字节，实际为 {}",
                    MTS_BULK_DUMP_LEN,
                    bytes.len()
                ),
            });
        }
        if bytes[0] != SYSEX_START || bytes[bytes.len() - 1] != SYSEX_END {
            return Err(TuningSpecError::InvalidMtsBytes {
                reason: "缺少有效的 SysEx 起始 0xF0 或结束 0xF7 标记".to_string(),
            });
        }
        if bytes[1] != SYSEX_NON_REALTIME
            || bytes[3] != MTS_SUB_ID_1
            || bytes[4] != MTS_SUB_ID_2_BULK_DUMP
        {
            return Err(TuningSpecError::InvalidMtsBytes {
                reason: "非法的 MTS 全量转储消息头".to_string(),
            });
        }
        for &b in &bytes[1..bytes.len() - 1] {
            if b > 0x7F {
                return Err(TuningSpecError::InvalidMtsBytes {
                    reason: format!("SysEx 数据区出现非法 8 位字节 0x{:02X}", b),
                });
            }
        }
        let payload_end = bytes.len() - 2;
        let expected_ck = xor_checksum(&bytes[1..payload_end]);
        let actual_ck = bytes[payload_end];
        if expected_ck != actual_ck {
            return Err(TuningSpecError::InvalidMtsChecksum {
                expected: expected_ck,
                actual: actual_ck,
            });
        }
        let program_index = bytes[5];
        let raw_name = &bytes[6..6 + MTS_NAME_BYTES];
        let name = String::from_utf8_lossy(raw_name).trim().to_string();
        let display_name = if name.is_empty() {
            "Imported Scale".to_string()
        } else {
            name
        };

        let mut notes = Vec::with_capacity(MTS_TABLE_LEN);
        let mut cursor = 6 + MTS_NAME_BYTES;
        for _ in 0..MTS_TABLE_LEN {
            let word =
                MtsTuningWord::from_bytes([bytes[cursor], bytes[cursor + 1], bytes[cursor + 2]])?;
            notes.push(word);
            cursor += 3;
        }
        let table_id = format!("mts-prog-{:03}", program_index);
        Self::new(
            table_id,
            display_name,
            0,
            program_index,
            A4_MIDI_NOTE,
            DEFAULT_A4_HZ,
            notes,
        )
    }

    pub fn encode_scale_octave_2byte(
        &self,
        device_id: u8,
        realtime: bool,
        channel_mask: u16,
    ) -> Result<Vec<u8>, TuningSpecError> {
        if device_id > MAX_MIDI_NOTE {
            return Err(TuningSpecError::InvalidDeviceId(device_id));
        }
        let mut out = Vec::with_capacity(33);
        out.push(SYSEX_START);
        out.push(if realtime {
            SYSEX_REALTIME
        } else {
            SYSEX_NON_REALTIME
        });
        out.push(device_id);
        out.push(MTS_SUB_ID_1);
        out.push(MTS_SUB_ID_2_OCTAVE_2BYTE);
        out.push(((channel_mask >> 14) & 0x03) as u8);
        out.push(((channel_mask >> 7) & 0x7F) as u8);
        out.push((channel_mask & 0x7F) as u8);

        for pc in 0..12_u8 {
            let note = 60 + pc;
            let cents = self.cents_offset_for_note(note)?;
            let clamped = cents.clamp(-100.0, 100.0 - 100.0 / 8192.0);
            let raw = (8192.0 + clamped * (8192.0 / 100.0)).round() as u16;
            let val = raw.min(16383);
            out.push(((val >> 7) & 0x7F) as u8);
            out.push((val & 0x7F) as u8);
        }
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_bytes(hash, self.table_id.as_bytes());
        hash = fnv1a_bytes(hash, self.name.as_bytes());
        hash = fnv1a_byte(hash, self.bank_index);
        hash = fnv1a_byte(hash, self.program_index);
        hash = fnv1a_byte(hash, self.reference_note);
        hash = fnv1a_bytes(hash, &self.reference_hz.to_bits().to_le_bytes());
        hash = fnv1a_byte(hash, u8::from(self.locked));
        for word in &self.notes {
            hash = fnv1a_bytes(hash, &word.to_bytes());
        }
        hash
    }
}

pub fn encode_single_note_change(
    device_id: u8,
    program_index: u8,
    changes: &[(u8, MtsTuningWord)],
) -> Result<Vec<u8>, TuningSpecError> {
    if device_id > MAX_MIDI_NOTE {
        return Err(TuningSpecError::InvalidDeviceId(device_id));
    }
    if program_index > MAX_MIDI_NOTE {
        return Err(TuningSpecError::UnsupportedProgramIndex(program_index));
    }
    if changes.is_empty() {
        return Err(TuningSpecError::EmptyBatchChange);
    }
    if changes.len() > 127 {
        return Err(TuningSpecError::InvalidMtsBytes {
            reason: format!("单次实时单音变更数量超出 127 上限：{}", changes.len()),
        });
    }
    let mut out = Vec::with_capacity(8 + changes.len() * 4);
    out.push(SYSEX_START);
    out.push(SYSEX_REALTIME);
    out.push(device_id);
    out.push(MTS_SUB_ID_1);
    out.push(MTS_SUB_ID_2_SINGLE_NOTE_RT);
    out.push(program_index);
    out.push(changes.len() as u8);
    for &(note, word) in changes {
        validate_midi_note(note)?;
        out.push(note);
        out.extend_from_slice(&word.to_bytes());
    }
    out.push(SYSEX_END);
    Ok(out)
}

pub fn decode_single_note_change(
    bytes: &[u8],
) -> Result<(u8, u8, Vec<(u8, MtsTuningWord)>), TuningSpecError> {
    if bytes.len() < 12 {
        return Err(TuningSpecError::InvalidMtsBytes {
            reason: format!("实时单音微调消息长度不足：{}", bytes.len()),
        });
    }
    if bytes[0] != SYSEX_START || bytes[bytes.len() - 1] != SYSEX_END {
        return Err(TuningSpecError::InvalidMtsBytes {
            reason: "缺少有效的 SysEx 起始 0xF0 或结束 0xF7 标记".to_string(),
        });
    }
    if bytes[1] != SYSEX_REALTIME
        || bytes[3] != MTS_SUB_ID_1
        || bytes[4] != MTS_SUB_ID_2_SINGLE_NOTE_RT
    {
        return Err(TuningSpecError::InvalidMtsBytes {
            reason: "非法的 MTS 实时单音变更消息头".to_string(),
        });
    }
    let device_id = bytes[2];
    let program_index = bytes[5];
    let count = usize::from(bytes[6]);
    let expected_len = 8 + count * 4;
    if count == 0 || bytes.len() != expected_len {
        return Err(TuningSpecError::InvalidMtsBytes {
            reason: format!(
                "单音变更条数 {} 与消息总长度 {} 不一致（期望 {}）",
                count,
                bytes.len(),
                expected_len
            ),
        });
    }
    let mut changes = Vec::with_capacity(count);
    let mut cursor = 7;
    for _ in 0..count {
        let note = bytes[cursor];
        validate_midi_note(note)?;
        let word =
            MtsTuningWord::from_bytes([bytes[cursor + 1], bytes[cursor + 2], bytes[cursor + 3]])?;
        changes.push((note, word));
        cursor += 4;
    }
    Ok((device_id, program_index, changes))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExpressionDimension {
    Tuning,
    Volume,
    Pan,
    Brightness,
    Vibrato,
    Breath,
    Pressure,
    Timbre,
    Custom(u32),
}

impl ExpressionDimension {
    pub fn label_zh(self) -> String {
        match self {
            Self::Tuning => "音高微调".to_string(),
            Self::Volume => "音量".to_string(),
            Self::Pan => "声像".to_string(),
            Self::Brightness => "明亮度".to_string(),
            Self::Vibrato => "颤音".to_string(),
            Self::Breath => "气息".to_string(),
            Self::Pressure => "触后压力".to_string(),
            Self::Timbre => "音色".to_string(),
            Self::Custom(id) => format!("自定义维度({})", id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionCurve {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    StepHold,
}

impl ExpressionCurve {
    pub fn interpolate(self, start: f64, end: f64, t: f64) -> f64 {
        let u = t.clamp(0.0, 1.0);
        let shaped = match self {
            Self::Linear => u,
            Self::Exponential => u * u,
            Self::Logarithmic => 1.0 - (1.0 - u) * (1.0 - u),
            Self::SCurve => u * u * (3.0 - 2.0 * u),
            Self::StepHold => {
                if u >= 1.0 - EPSILON {
                    1.0
                } else {
                    0.0
                }
            }
        };
        start + (end - start) * shaped
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteExpressionPoint {
    pub offset_ticks: u64,
    pub value: f64,
    pub curve: ExpressionCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionLane {
    lane_id: String,
    dimension: ExpressionDimension,
    channel: u8,
    note_id: u64,
    base_midi_note: u8,
    range_min: f64,
    range_max: f64,
    points: BTreeMap<u64, NoteExpressionPoint>,
}

impl NoteExpressionLane {
    pub fn new(
        lane_id: impl Into<String>,
        dimension: ExpressionDimension,
        channel: u8,
        note_id: u64,
        base_midi_note: u8,
        range_min: f64,
        range_max: f64,
    ) -> Result<Self, TuningSpecError> {
        let lane_id = lane_id.into();
        if lane_id.trim().is_empty() {
            return Err(TuningSpecError::EmptyExpressionId);
        }
        validate_channel(channel)?;
        validate_midi_note(base_midi_note)?;
        if !range_min.is_finite() || !range_max.is_finite() || range_min >= range_max {
            return Err(TuningSpecError::InvalidExpressionRange(format!(
                "[{:.4}, {:.4}]",
                range_min, range_max
            )));
        }
        Ok(Self {
            lane_id,
            dimension,
            channel,
            note_id,
            base_midi_note,
            range_min,
            range_max,
            points: BTreeMap::new(),
        })
    }

    pub fn lane_id(&self) -> &str {
        &self.lane_id
    }

    pub fn dimension(&self) -> ExpressionDimension {
        self.dimension
    }

    pub fn channel(&self) -> u8 {
        self.channel
    }

    pub fn note_id(&self) -> u64 {
        self.note_id
    }

    pub fn base_midi_note(&self) -> u8 {
        self.base_midi_note
    }

    pub fn range_min(&self) -> f64 {
        self.range_min
    }

    pub fn range_max(&self) -> f64 {
        self.range_max
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn upsert_point(
        &mut self,
        offset_ticks: u64,
        value: f64,
        curve: ExpressionCurve,
    ) -> Result<(), TuningSpecError> {
        if !value.is_finite() {
            return Err(TuningSpecError::InvalidExpressionValue(
                "表情控制点数值必须为有限浮点数".to_string(),
            ));
        }
        if value < self.range_min - EPSILON || value > self.range_max + EPSILON {
            return Err(TuningSpecError::InvalidExpressionValue(format!(
                "数值 {:.4} 超出允许范围 [{:.4}, {:.4}]",
                value, self.range_min, self.range_max
            )));
        }
        let clamped = value.clamp(self.range_min, self.range_max);
        self.points.insert(
            offset_ticks,
            NoteExpressionPoint {
                offset_ticks,
                value: clamped,
                curve,
            },
        );
        Ok(())
    }

    pub fn remove_point(&mut self, offset_ticks: u64) -> Option<NoteExpressionPoint> {
        self.points.remove(&offset_ticks)
    }

    pub fn evaluate_at_tick(&self, tick: u64) -> Option<f64> {
        let prev = self.points.range(..=tick).next_back().map(|(_, p)| *p);
        let next = self.points.range(tick..).next().map(|(_, p)| *p);
        match (prev, next) {
            (None, None) => None,
            (Some(p), None) => Some(p.value),
            (None, Some(n)) => Some(n.value),
            (Some(p), Some(n)) => {
                if p.offset_ticks == n.offset_ticks {
                    return Some(p.value);
                }
                let span = (n.offset_ticks - p.offset_ticks) as f64;
                let elapsed = (tick - p.offset_ticks) as f64;
                Some(p.curve.interpolate(p.value, n.value, elapsed / span))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchBendMapping {
    semitone_range: f64,
}

impl PitchBendMapping {
    pub fn new(semitone_range: f64) -> Result<Self, TuningSpecError> {
        if !semitone_range.is_finite() || !(0.5..=96.0).contains(&semitone_range) {
            return Err(TuningSpecError::InvalidPitchBendRange(format!(
                "弯音范围 {:.3} 超出允许区间 [0.5, 96.0] 半音",
                semitone_range
            )));
        }
        Ok(Self { semitone_range })
    }

    pub fn semitone_range(self) -> f64 {
        self.semitone_range
    }

    pub fn to_14bit(self, semitones: f64) -> (u16, f64) {
        let norm = (semitones / self.semitone_range).clamp(-1.0, 1.0);
        let raw = if norm >= 0.0 {
            f64::from(PITCH_BEND_CENTER) + norm * f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
        } else {
            f64::from(PITCH_BEND_CENTER) + norm * f64::from(PITCH_BEND_CENTER)
        };
        let encoded = raw.round().clamp(0.0, f64::from(PITCH_BEND_MAX)) as u16;
        let decoded_semi = self.from_14bit(encoded);
        let residual_cents = (semitones - decoded_semi) * 100.0;
        (encoded, residual_cents)
    }

    pub fn from_14bit(self, raw: u16) -> f64 {
        let clamped = raw.min(PITCH_BEND_MAX);
        let norm = if clamped >= PITCH_BEND_CENTER {
            f64::from(clamped - PITCH_BEND_CENTER) / f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
        } else {
            (f64::from(clamped) - f64::from(PITCH_BEND_CENTER)) / f64::from(PITCH_BEND_CENTER)
        };
        norm * self.semitone_range
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuningCombineMode {
    Additive,
    ExpressionOverridesTable,
    TableOnly,
    ExpressionOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPitchFrame {
    pub channel: u8,
    pub note_id: u64,
    pub base_midi_note: u8,
    pub tick: u64,
    pub table_semitone_offset: f64,
    pub expression_tuning_offset: f64,
    pub total_cents_offset: f64,
    pub frequency_hz: f64,
    pub mts_word: MtsTuningWord,
    pub pitch_bend_14bit: u16,
    pub residual_cents: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningAuditReport {
    pub table_count: usize,
    pub pinned_count: usize,
    pub lane_count: usize,
    pub active_table_id: Option<String>,
    pub non_monotonic_pairs: usize,
    pub invalid_ranges: usize,
    pub checksum_verified: bool,
    pub warnings: Vec<String>,
}

impl TuningAuditReport {
    pub fn is_healthy(&self) -> bool {
        self.invalid_ranges == 0 && self.checksum_verified && self.warnings.is_empty()
    }

    pub fn render_summary_zh(&self) -> String {
        let active = self.active_table_id.as_deref().unwrap_or("无");
        let status = if self.is_healthy() {
            "正常"
        } else {
            "存在告警"
        };
        format!(
            "微调律表审计状态：{} | 律表数：{} | 置顶数：{} | 表情轨数：{} | 当前激活：{} | 非单调相邻对：{} | 非法范围：{} | 告警数：{}",
            status,
            self.table_count,
            self.pinned_count,
            self.lane_count,
            active,
            self.non_monotonic_pairs,
            self.invalid_ranges,
            self.warnings.len()
        )
    }
}

#[derive(Debug, Clone)]
pub struct MidiNoteExpressionTuningMapper {
    tables: BTreeMap<String, MtsTuningTable>,
    pinned_tables: BTreeSet<String>,
    active_table_id: Option<String>,
    expression_lanes: BTreeMap<String, NoteExpressionLane>,
    pitch_bend_mapping: PitchBendMapping,
    combine_mode: TuningCombineMode,
}

impl MidiNoteExpressionTuningMapper {
    pub fn new(pitch_bend_mapping: PitchBendMapping, combine_mode: TuningCombineMode) -> Self {
        Self {
            tables: BTreeMap::new(),
            pinned_tables: BTreeSet::new(),
            active_table_id: None,
            expression_lanes: BTreeMap::new(),
            pitch_bend_mapping,
            combine_mode,
        }
    }

    pub fn combine_mode(&self) -> TuningCombineMode {
        self.combine_mode
    }

    pub fn set_combine_mode(&mut self, mode: TuningCombineMode) {
        self.combine_mode = mode;
    }

    pub fn pitch_bend_mapping(&self) -> PitchBendMapping {
        self.pitch_bend_mapping
    }

    pub fn set_pitch_bend_mapping(&mut self, mapping: PitchBendMapping) {
        self.pitch_bend_mapping = mapping;
    }

    pub fn register_table(&mut self, table: MtsTuningTable) -> Result<(), TuningSpecError> {
        let id = table.table_id().to_string();
        if self.tables.contains_key(&id) {
            return Err(TuningSpecError::DuplicateTuningTable(id));
        }
        let should_activate = self.active_table_id.is_none();
        self.tables.insert(id.clone(), table);
        if should_activate {
            self.active_table_id = Some(id);
        }
        Ok(())
    }

    pub fn get_table(&self, table_id: &str) -> Option<&MtsTuningTable> {
        self.tables.get(table_id)
    }

    pub fn get_table_mut(&mut self, table_id: &str) -> Option<&mut MtsTuningTable> {
        self.tables.get_mut(table_id)
    }

    pub fn activate_table(&mut self, table_id: &str) -> Result<(), TuningSpecError> {
        if !self.tables.contains_key(table_id) {
            return Err(TuningSpecError::TuningTableNotFound(table_id.to_string()));
        }
        self.active_table_id = Some(table_id.to_string());
        Ok(())
    }

    pub fn active_table_id(&self) -> Option<&str> {
        self.active_table_id.as_deref()
    }

    pub fn pin_table(&mut self, table_id: &str) -> Result<(), TuningSpecError> {
        if !self.tables.contains_key(table_id) {
            return Err(TuningSpecError::TuningTableNotFound(table_id.to_string()));
        }
        self.pinned_tables.insert(table_id.to_string());
        Ok(())
    }

    pub fn unpin_table(&mut self, table_id: &str) -> bool {
        self.pinned_tables.remove(table_id)
    }

    pub fn remove_table(&mut self, table_id: &str) -> Result<MtsTuningTable, TuningSpecError> {
        let table = self
            .tables
            .get(table_id)
            .ok_or_else(|| TuningSpecError::TuningTableNotFound(table_id.to_string()))?;
        if table.is_locked() {
            return Err(TuningSpecError::ActiveTableLocked(table_id.to_string()));
        }
        self.pinned_tables.remove(table_id);
        if self.active_table_id.as_deref() == Some(table_id) {
            self.active_table_id = self.tables.keys().find(|k| k.as_str() != table_id).cloned();
        }
        self.tables
            .remove(table_id)
            .ok_or_else(|| TuningSpecError::TuningTableNotFound(table_id.to_string()))
    }

    pub fn register_expression_lane(
        &mut self,
        lane: NoteExpressionLane,
    ) -> Result<(), TuningSpecError> {
        let id = lane.lane_id().to_string();
        if self.expression_lanes.contains_key(&id) {
            return Err(TuningSpecError::DuplicateNoteExpression(id));
        }
        self.expression_lanes.insert(id, lane);
        Ok(())
    }

    pub fn get_expression_lane_mut(&mut self, lane_id: &str) -> Option<&mut NoteExpressionLane> {
        self.expression_lanes.get_mut(lane_id)
    }

    pub fn remove_expression_lane(
        &mut self,
        lane_id: &str,
    ) -> Result<NoteExpressionLane, TuningSpecError> {
        self.expression_lanes
            .remove(lane_id)
            .ok_or_else(|| TuningSpecError::NoteExpressionNotFound(lane_id.to_string()))
    }

    pub fn resolve_pitch_frame(
        &self,
        channel: u8,
        note_id: u64,
        base_midi_note: u8,
        tick: u64,
    ) -> Result<ResolvedPitchFrame, TuningSpecError> {
        validate_channel(channel)?;
        validate_midi_note(base_midi_note)?;

        let (table_semi, ref_hz) = match self.active_table_id.as_deref() {
            Some(id) => {
                let tbl = self
                    .tables
                    .get(id)
                    .ok_or_else(|| TuningSpecError::TuningTableNotFound(id.to_string()))?;
                (
                    tbl.semitone_offset_for_note(base_midi_note)?,
                    tbl.reference_hz(),
                )
            }
            None => (0.0, DEFAULT_A4_HZ),
        };

        let mut expr_tuning_opt: Option<f64> = None;
        for lane in self.expression_lanes.values() {
            if lane.dimension() == ExpressionDimension::Tuning
                && lane.channel() == channel
                && lane.note_id() == note_id
                && lane.base_midi_note() == base_midi_note
                && let Some(val) = lane.evaluate_at_tick(tick)
            {
                expr_tuning_opt = Some(expr_tuning_opt.unwrap_or(0.0) + val);
            }
        }
        let expr_semi = expr_tuning_opt.unwrap_or(0.0);

        let combined_semi = match self.combine_mode {
            TuningCombineMode::Additive => table_semi + expr_semi,
            TuningCombineMode::ExpressionOverridesTable => {
                if expr_tuning_opt.is_some() {
                    expr_semi
                } else {
                    table_semi
                }
            }
            TuningCombineMode::TableOnly => table_semi,
            TuningCombineMode::ExpressionOnly => expr_semi,
        };

        let total_cents = combined_semi * 100.0;
        let unclamped_target = f64::from(base_midi_note) + combined_semi;
        let clamped_target = unclamped_target.clamp(0.0, f64::from(MAX_MIDI_NOTE));
        let mts_word = MtsTuningWord::from_semitones_f64(clamped_target)?;
        let frequency_hz = ref_hz * 2.0_f64.powf((clamped_target - f64::from(A4_MIDI_NOTE)) / 12.0);
        let (pitch_bend_14bit, residual_cents) = self.pitch_bend_mapping.to_14bit(combined_semi);
        let clamped = (unclamped_target - clamped_target).abs() > EPSILON
            || combined_semi.abs() > self.pitch_bend_mapping.semitone_range() + EPSILON;

        Ok(ResolvedPitchFrame {
            channel,
            note_id,
            base_midi_note,
            tick,
            table_semitone_offset: table_semi,
            expression_tuning_offset: expr_semi,
            total_cents_offset: total_cents,
            frequency_hz,
            mts_word,
            pitch_bend_14bit,
            residual_cents,
            clamped,
        })
    }

    pub fn audit_invariants(&self) -> Result<TuningAuditReport, TuningSpecError> {
        let mut warnings = Vec::new();
        let mut non_monotonic_pairs = 0_usize;
        let mut invalid_ranges = 0_usize;
        let mut checksum_verified = true;

        if let Some(active) = self.active_table_id.as_deref()
            && !self.tables.contains_key(active)
        {
            return Err(TuningSpecError::InvariantViolation(format!(
                "当前激活律表 {} 未在注册表中找到",
                active
            )));
        }

        for (id, table) in &self.tables {
            if table.notes().len() != MTS_TABLE_LEN {
                return Err(TuningSpecError::InvariantViolation(format!(
                    "律表 {} 音符数量异常：{}",
                    id,
                    table.notes().len()
                )));
            }
            let encoded = table.encode_bulk_dump(0)?;
            if MtsTuningTable::decode_bulk_dump(&encoded).is_err() {
                checksum_verified = false;
                warnings.push(format!("律表 {} 全量转储校验往返失败", id));
            }
            let mut prev_hz: Option<f64> = None;
            for note in 0..=MAX_MIDI_NOTE {
                let hz = table.frequency_for_note(note)?;
                if !hz.is_finite() || hz <= 0.0 {
                    invalid_ranges += 1;
                    warnings.push(format!("律表 {} 音符 {} 频率异常：{:.3}", id, note, hz));
                }
                if let Some(prev) = prev_hz
                    && hz + EPSILON < prev
                {
                    non_monotonic_pairs += 1;
                }
                prev_hz = Some(hz);
            }
        }

        if non_monotonic_pairs > 0 {
            warnings.push(format!(
                "检测到 {} 对非单调递增相邻音高",
                non_monotonic_pairs
            ));
        }

        for (id, lane) in &self.expression_lanes {
            if lane.range_min() >= lane.range_max() {
                invalid_ranges += 1;
                warnings.push(format!("音符表情轨道 {} 取值范围非法", id));
            }
        }

        Ok(TuningAuditReport {
            table_count: self.tables.len(),
            pinned_count: self.pinned_tables.len(),
            lane_count: self.expression_lanes.len(),
            active_table_id: self.active_table_id.clone(),
            non_monotonic_pairs,
            invalid_ranges,
            checksum_verified,
            warnings,
        })
    }
}

pub fn xor_checksum(payload: &[u8]) -> u8 {
    let mut acc = 0_u8;
    for &b in payload {
        acc ^= b;
    }
    acc & 0x7F
}

fn validate_midi_note(note: u8) -> Result<(), TuningSpecError> {
    if note > MAX_MIDI_NOTE {
        return Err(TuningSpecError::InvalidMidiNote(note));
    }
    Ok(())
}

fn validate_channel(ch: u8) -> Result<(), TuningSpecError> {
    if ch > MAX_MIDI_CHANNEL {
        return Err(TuningSpecError::InvalidChannel(ch));
    }
    Ok(())
}

fn validate_reference_hz(reference_hz: f64) -> Result<(), TuningSpecError> {
    if !reference_hz.is_finite() || !(MIN_REFERENCE_HZ..=MAX_REFERENCE_HZ).contains(&reference_hz) {
        return Err(TuningSpecError::InvalidReferencePitch(format!(
            "{:.3} Hz（允许区间 [{:.1}, {:.1}] Hz）",
            reference_hz, MIN_REFERENCE_HZ, MAX_REFERENCE_HZ
        )));
    }
    Ok(())
}

fn validate_frequency_hz(freq_hz: f64) -> Result<(), TuningSpecError> {
    if !freq_hz.is_finite() || !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&freq_hz) {
        return Err(TuningSpecError::InvalidFrequency(format!(
            "{:.3} Hz（允许区间 [{:.2}, {:.2}] Hz）",
            freq_hz, MIN_FREQ_HZ, MAX_FREQ_HZ
        )));
    }
    Ok(())
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
