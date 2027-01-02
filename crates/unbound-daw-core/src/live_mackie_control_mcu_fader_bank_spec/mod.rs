use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const STRIPS_PER_UNIT: usize = 8;
const MASTER_FADER_CHANNEL: u8 = 8;
const PITCH_BEND_MAX: u16 = 16383;
const PITCH_BEND_UNITY_0DB: u16 = 12288;
const PITCH_BEND_STATUS_BASE: u8 = 0xE0;
const NOTE_ON_STATUS: u8 = 0x90;
const TOUCH_NOTE_STRIP_BASE: u8 = 0x68;
const TOUCH_NOTE_MASTER: u8 = 0x70;
const LCD_ROWS: usize = 2;
const LCD_COLS: usize = 56;
const LCD_TOTAL_CELLS: usize = LCD_ROWS * LCD_COLS;
const LCD_STRIP_WIDTH: usize = 7;
const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const MACKIE_MANUF_0: u8 = 0x00;
const MACKIE_MANUF_1: u8 = 0x00;
const MACKIE_MANUF_2: u8 = 0x66;
const MODEL_ID_MAIN: u8 = 0x14;
const MODEL_ID_EXTENDER: u8 = 0x15;
const LCD_WRITE_CMD: u8 = 0x12;
const SYSEX_OVERHEAD_BYTES: usize = 8;
const DEFAULT_RELEASE_GUARD_MS: u64 = 50;
const DEFAULT_GAP_COALESCE_BYTES: usize = 8;
const MIN_FINITE_DB: f64 = -90.0;
const MAX_FINITE_DB: f64 = 10.0;

const FADER_CURVE_KNOTS: [(u16, f64); 9] = [
    (1, -90.0),
    (820, -60.0),
    (2458, -40.0),
    (5734, -20.0),
    (8602, -10.0),
    (10445, -5.0),
    (12288, 0.0),
    (14336, 5.0),
    (16383, 10.0),
];

pub fn strips_per_unit() -> usize {
    STRIPS_PER_UNIT
}

pub fn pitch_bend_max() -> u16 {
    PITCH_BEND_MAX
}

pub fn pitch_bend_unity_0db() -> u16 {
    PITCH_BEND_UNITY_0DB
}

pub fn lcd_rows() -> usize {
    LCD_ROWS
}

pub fn lcd_cols() -> usize {
    LCD_COLS
}

pub fn lcd_strip_width() -> usize {
    LCD_STRIP_WIDTH
}

#[derive(Debug, Clone, PartialEq)]
pub enum McuSpecError {
    EmptyTopology,
    DuplicateUnitId { unit_id: u8 },
    MissingMainUnit,
    MultipleMainUnits { first_id: u8, second_id: u8 },
    UnknownUnitId { unit_id: u8 },
    InvalidStripIndex { strip_index: usize },
    InvalidMasterOnExtender { unit_id: u8 },
    InvalidPitchBendValue { value: u16 },
    InvalidMidiStatus { status: u8 },
    InvalidMidiDataByte { byte: u8 },
    InvalidDbValue { value: f64 },
    InvalidNormalizedValue { value: f64 },
    InvalidTouchNote { note: u8 },
    InvalidLcdCoordinate { row: usize, col: usize },
    InvalidLcdSysex { reason: String },
    NonMonotonicTimestamp { previous_ms: u64, current_ms: u64 },
}

impl fmt::Display for McuSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "MCU 级联拓扑为空，至少需要一台主控单元"),
            Self::DuplicateUnitId { unit_id } => {
                write!(f, "MCU 单元编号重复：{}", unit_id)
            }
            Self::MissingMainUnit => write!(f, "MCU 级联拓扑缺少主控单元"),
            Self::MultipleMainUnits {
                first_id,
                second_id,
            } => write!(
                f,
                "MCU 级联拓扑存在多个主控单元：{} 与 {}",
                first_id, second_id
            ),
            Self::UnknownUnitId { unit_id } => write!(f, "未找到指定的 MCU 单元编号：{}", unit_id),
            Self::InvalidStripIndex { strip_index } => {
                write!(f, "通道条索引越界：{}，合法范围为 0..8", strip_index)
            }
            Self::InvalidMasterOnExtender { unit_id } => {
                write!(f, "扩展单元 {} 不支持主推子通道", unit_id)
            }
            Self::InvalidPitchBendValue { value } => {
                write!(
                    f,
                    "14-bit PitchBend 数值越界：{}，合法范围为 0..=16383",
                    value
                )
            }
            Self::InvalidMidiStatus { status } => {
                write!(f, "无效的 MIDI 状态字节：0x{:02X}", status)
            }
            Self::InvalidMidiDataByte { byte } => {
                write!(f, "无效的 7-bit MIDI 数据字节：0x{:02X}", byte)
            }
            Self::InvalidDbValue { value } => {
                write!(f, "非法的推子分贝数值：{}", value)
            }
            Self::InvalidNormalizedValue { value } => {
                write!(f, "非法的归一化推子位置：{}，合法范围为 0.0..=1.0", value)
            }
            Self::InvalidTouchNote { note } => {
                write!(
                    f,
                    "无效的 MCU 电容触摸音符编号：0x{:02X}，合法范围为 0x68..=0x70",
                    note
                )
            }
            Self::InvalidLcdCoordinate { row, col } => {
                write!(
                    f,
                    "LCD 坐标越界：第 {} 行第 {} 列，合法范围为 2x56",
                    row, col
                )
            }
            Self::InvalidLcdSysex { reason } => {
                write!(f, "无效的 MCU LCD SysEx 数据包：{}", reason)
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "时间戳倒退：上次 {}ms，当前 {}ms",
                previous_ms, current_ms
            ),
        }
    }
}

impl std::error::Error for McuSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum McuUnitRole {
    Main,
    Extender,
}

impl McuUnitRole {
    pub fn sysex_model_id(self) -> u8 {
        match self {
            Self::Main => MODEL_ID_MAIN,
            Self::Extender => MODEL_ID_EXTENDER,
        }
    }

    pub fn from_sysex_model_id(model_id: u8) -> Result<Self, McuSpecError> {
        match model_id {
            MODEL_ID_MAIN => Ok(Self::Main),
            MODEL_ID_EXTENDER => Ok(Self::Extender),
            other => Err(McuSpecError::InvalidLcdSysex {
                reason: format!("未知的 MCU 设备型号字节 0x{:02X}", other),
            }),
        }
    }

    pub fn has_master_fader(self) -> bool {
        matches!(self, Self::Main)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuUnitSpec {
    pub unit_id: u8,
    pub role: McuUnitRole,
    pub label: String,
}

impl McuUnitSpec {
    pub fn main(unit_id: u8, label: impl Into<String>) -> Self {
        Self {
            unit_id,
            role: McuUnitRole::Main,
            label: label.into(),
        }
    }

    pub fn extender(unit_id: u8, label: impl Into<String>) -> Self {
        Self {
            unit_id,
            role: McuUnitRole::Extender,
            label: label.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuPagingPolicy {
    ClampToWindow,
    BankAligned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuCascadeSlot {
    pub unit_id: u8,
    pub role: McuUnitRole,
    pub label: String,
    pub cascade_strip_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuCascadeTopology {
    slots: Vec<McuCascadeSlot>,
    unit_index_by_id: BTreeMap<u8, usize>,
    main_unit_id: u8,
}

impl McuCascadeTopology {
    pub fn new(units_left_to_right: Vec<McuUnitSpec>) -> Result<Self, McuSpecError> {
        if units_left_to_right.is_empty() {
            return Err(McuSpecError::EmptyTopology);
        }
        let mut seen = BTreeSet::new();
        let mut main_unit_id: Option<u8> = None;
        let mut slots = Vec::with_capacity(units_left_to_right.len());
        let mut unit_index_by_id = BTreeMap::new();

        for (idx, spec) in units_left_to_right.into_iter().enumerate() {
            if !seen.insert(spec.unit_id) {
                return Err(McuSpecError::DuplicateUnitId {
                    unit_id: spec.unit_id,
                });
            }
            if spec.role == McuUnitRole::Main {
                if let Some(first_id) = main_unit_id {
                    return Err(McuSpecError::MultipleMainUnits {
                        first_id,
                        second_id: spec.unit_id,
                    });
                }
                main_unit_id = Some(spec.unit_id);
            }
            unit_index_by_id.insert(spec.unit_id, idx);
            slots.push(McuCascadeSlot {
                unit_id: spec.unit_id,
                role: spec.role,
                label: spec.label,
                cascade_strip_offset: idx * STRIPS_PER_UNIT,
            });
        }

        let Some(main_id) = main_unit_id else {
            return Err(McuSpecError::MissingMainUnit);
        };

        Ok(Self {
            slots,
            unit_index_by_id,
            main_unit_id: main_id,
        })
    }

    pub fn single_main(unit_id: u8) -> Result<Self, McuSpecError> {
        Self::new(vec![McuUnitSpec::main(unit_id, "主控台")])
    }

    pub fn unit_count(&self) -> usize {
        self.slots.len()
    }

    pub fn total_visible_strips(&self) -> usize {
        self.slots.len() * STRIPS_PER_UNIT
    }

    pub fn main_unit_id(&self) -> u8 {
        self.main_unit_id
    }

    pub fn slots(&self) -> &[McuCascadeSlot] {
        &self.slots
    }

    pub fn slot_by_id(&self, unit_id: u8) -> Result<&McuCascadeSlot, McuSpecError> {
        let Some(&idx) = self.unit_index_by_id.get(&unit_id) else {
            return Err(McuSpecError::UnknownUnitId { unit_id });
        };
        Ok(&self.slots[idx])
    }

    pub fn resolve_track_index(
        &self,
        unit_id: u8,
        local_strip: usize,
        bank_offset: usize,
        total_tracks: usize,
    ) -> Result<Option<usize>, McuSpecError> {
        if local_strip >= STRIPS_PER_UNIT {
            return Err(McuSpecError::InvalidStripIndex {
                strip_index: local_strip,
            });
        }
        let slot = self.slot_by_id(unit_id)?;
        let global_idx = bank_offset + slot.cascade_strip_offset + local_strip;
        if global_idx < total_tracks {
            Ok(Some(global_idx))
        } else {
            Ok(None)
        }
    }

    pub fn locate_track_strip(
        &self,
        track_index: usize,
        bank_offset: usize,
    ) -> Option<(u8, usize)> {
        if track_index < bank_offset {
            return None;
        }
        let rel = track_index - bank_offset;
        if rel >= self.total_visible_strips() {
            return None;
        }
        let unit_pos = rel / STRIPS_PER_UNIT;
        let local_strip = rel % STRIPS_PER_UNIT;
        Some((self.slots[unit_pos].unit_id, local_strip))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuBankPager {
    window_width: usize,
    total_tracks: usize,
    bank_offset: usize,
    policy: McuPagingPolicy,
}

impl McuBankPager {
    pub fn new(window_width: usize, total_tracks: usize, policy: McuPagingPolicy) -> Self {
        let effective_window = window_width.max(STRIPS_PER_UNIT);
        let mut pager = Self {
            window_width: effective_window,
            total_tracks,
            bank_offset: 0,
            policy,
        };
        pager.clamp_offset();
        pager
    }

    pub fn bank_offset(&self) -> usize {
        self.bank_offset
    }

    pub fn window_width(&self) -> usize {
        self.window_width
    }

    pub fn total_tracks(&self) -> usize {
        self.total_tracks
    }

    pub fn policy(&self) -> McuPagingPolicy {
        self.policy
    }

    pub fn max_offset(&self) -> usize {
        match self.policy {
            McuPagingPolicy::ClampToWindow => self.total_tracks.saturating_sub(self.window_width),
            McuPagingPolicy::BankAligned => {
                if self.total_tracks <= self.window_width {
                    0
                } else {
                    let tail = self.total_tracks - 1;
                    (tail / STRIPS_PER_UNIT) * STRIPS_PER_UNIT
                }
            }
        }
    }

    pub fn set_total_tracks(&mut self, total_tracks: usize) -> bool {
        let prev = self.bank_offset;
        self.total_tracks = total_tracks;
        self.clamp_offset();
        self.bank_offset != prev
    }

    pub fn bank_left(&mut self) -> bool {
        let prev = self.bank_offset;
        self.bank_offset = self.bank_offset.saturating_sub(STRIPS_PER_UNIT);
        self.clamp_offset();
        self.bank_offset != prev
    }

    pub fn bank_right(&mut self) -> bool {
        let prev = self.bank_offset;
        let max_off = self.max_offset();
        self.bank_offset = self
            .bank_offset
            .saturating_add(STRIPS_PER_UNIT)
            .min(max_off);
        self.clamp_offset();
        self.bank_offset != prev
    }

    pub fn channel_left(&mut self) -> bool {
        let prev = self.bank_offset;
        self.bank_offset = self.bank_offset.saturating_sub(1);
        self.clamp_offset();
        self.bank_offset != prev
    }

    pub fn channel_right(&mut self) -> bool {
        let prev = self.bank_offset;
        let max_off = self.max_offset();
        self.bank_offset = self.bank_offset.saturating_add(1).min(max_off);
        self.clamp_offset();
        self.bank_offset != prev
    }

    pub fn focus_track(&mut self, track_index: usize) -> bool {
        if track_index >= self.total_tracks {
            return false;
        }
        let prev = self.bank_offset;
        if track_index < self.bank_offset {
            self.bank_offset = match self.policy {
                McuPagingPolicy::ClampToWindow => track_index,
                McuPagingPolicy::BankAligned => (track_index / STRIPS_PER_UNIT) * STRIPS_PER_UNIT,
            };
        } else if track_index >= self.bank_offset + self.window_width {
            self.bank_offset = match self.policy {
                McuPagingPolicy::ClampToWindow => {
                    track_index.saturating_sub(self.window_width.saturating_sub(1))
                }
                McuPagingPolicy::BankAligned => (track_index / STRIPS_PER_UNIT) * STRIPS_PER_UNIT,
            };
        }
        self.clamp_offset();
        self.bank_offset != prev
    }

    fn clamp_offset(&mut self) {
        let max_off = self.max_offset();
        if self.bank_offset > max_off {
            self.bank_offset = max_off;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum McuFaderDb {
    NegInf,
    Finite(f64),
}

impl McuFaderDb {
    pub fn from_f64(value: f64) -> Result<Self, McuSpecError> {
        if value.is_nan() || (value.is_infinite() && value.is_sign_positive()) {
            return Err(McuSpecError::InvalidDbValue { value });
        }
        if value.is_infinite() && value.is_sign_negative() {
            return Ok(Self::NegInf);
        }
        Ok(Self::Finite(value))
    }

    pub fn as_f64(self) -> f64 {
        match self {
            Self::NegInf => f64::NEG_INFINITY,
            Self::Finite(v) => v,
        }
    }

    pub fn format_lcd_label(self) -> String {
        match self {
            Self::NegInf => "-inf dB".to_string(),
            Self::Finite(db) => {
                if db <= MIN_FINITE_DB {
                    "-inf dB".to_string()
                } else if db.abs() < 0.05 {
                    " 0.0 dB".to_string()
                } else if db > 0.0 {
                    format!("+{:4.1}dB", db)
                } else if db <= -10.0 {
                    format!("{:5.1}dB", db)
                } else {
                    format!("{:5.1}dB", db)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuFaderTarget {
    Strip(usize),
    Master,
}

impl McuFaderTarget {
    pub fn midi_channel(self) -> Result<u8, McuSpecError> {
        match self {
            Self::Strip(idx) => {
                if idx >= STRIPS_PER_UNIT {
                    return Err(McuSpecError::InvalidStripIndex { strip_index: idx });
                }
                Ok(idx as u8)
            }
            Self::Master => Ok(MASTER_FADER_CHANNEL),
        }
    }

    pub fn from_midi_channel(channel: u8) -> Result<Self, McuSpecError> {
        if (channel as usize) < STRIPS_PER_UNIT {
            Ok(Self::Strip(channel as usize))
        } else if channel == MASTER_FADER_CHANNEL {
            Ok(Self::Master)
        } else {
            Err(McuSpecError::InvalidMidiStatus {
                status: PITCH_BEND_STATUS_BASE | (channel & 0x0F),
            })
        }
    }

    pub fn touch_note(self) -> Result<u8, McuSpecError> {
        match self {
            Self::Strip(idx) => {
                if idx >= STRIPS_PER_UNIT {
                    return Err(McuSpecError::InvalidStripIndex { strip_index: idx });
                }
                Ok(TOUCH_NOTE_STRIP_BASE + idx as u8)
            }
            Self::Master => Ok(TOUCH_NOTE_MASTER),
        }
    }

    pub fn from_touch_note(note: u8) -> Result<Self, McuSpecError> {
        if (TOUCH_NOTE_STRIP_BASE..TOUCH_NOTE_MASTER).contains(&note) {
            Ok(Self::Strip((note - TOUCH_NOTE_STRIP_BASE) as usize))
        } else if note == TOUCH_NOTE_MASTER {
            Ok(Self::Master)
        } else {
            Err(McuSpecError::InvalidTouchNote { note })
        }
    }
}

pub fn encode_pitch_bend_midi(
    target: McuFaderTarget,
    value_14bit: u16,
) -> Result<[u8; 3], McuSpecError> {
    if value_14bit > PITCH_BEND_MAX {
        return Err(McuSpecError::InvalidPitchBendValue { value: value_14bit });
    }
    let ch = target.midi_channel()?;
    let lsb = (value_14bit & 0x7F) as u8;
    let msb = ((value_14bit >> 7) & 0x7F) as u8;
    Ok([PITCH_BEND_STATUS_BASE | ch, lsb, msb])
}

pub fn decode_pitch_bend_midi(bytes: [u8; 3]) -> Result<(McuFaderTarget, u16), McuSpecError> {
    let status = bytes[0];
    if (status & 0xF0) != PITCH_BEND_STATUS_BASE {
        return Err(McuSpecError::InvalidMidiStatus { status });
    }
    let channel = status & 0x0F;
    let target = McuFaderTarget::from_midi_channel(channel)?;
    if bytes[1] > 0x7F {
        return Err(McuSpecError::InvalidMidiDataByte { byte: bytes[1] });
    }
    if bytes[2] > 0x7F {
        return Err(McuSpecError::InvalidMidiDataByte { byte: bytes[2] });
    }
    let value = ((bytes[2] as u16) << 7) | (bytes[1] as u16);
    Ok((target, value))
}

pub fn pitch_bend_to_db(value_14bit: u16) -> Result<McuFaderDb, McuSpecError> {
    if value_14bit > PITCH_BEND_MAX {
        return Err(McuSpecError::InvalidPitchBendValue { value: value_14bit });
    }
    if value_14bit == 0 {
        return Ok(McuFaderDb::NegInf);
    }
    for window in FADER_CURVE_KNOTS.windows(2) {
        let (x0, y0) = window[0];
        let (x1, y1) = window[1];
        if value_14bit >= x0 && value_14bit <= x1 {
            if value_14bit == x0 {
                return Ok(McuFaderDb::Finite(y0));
            }
            if value_14bit == x1 {
                return Ok(McuFaderDb::Finite(y1));
            }
            let ratio = (value_14bit - x0) as f64 / (x1 - x0) as f64;
            return Ok(McuFaderDb::Finite(y0 + ratio * (y1 - y0)));
        }
    }
    Ok(McuFaderDb::Finite(MAX_FINITE_DB))
}

pub fn db_to_pitch_bend(db: McuFaderDb) -> Result<u16, McuSpecError> {
    let raw_db = match db {
        McuFaderDb::NegInf => return Ok(0),
        McuFaderDb::Finite(v) => {
            if v.is_nan() || v.is_infinite() {
                return Err(McuSpecError::InvalidDbValue { value: v });
            }
            v
        }
    };
    if raw_db < MIN_FINITE_DB {
        return Ok(0);
    }
    if raw_db >= MAX_FINITE_DB {
        return Ok(PITCH_BEND_MAX);
    }
    for window in FADER_CURVE_KNOTS.windows(2) {
        let (x0, y0) = window[0];
        let (x1, y1) = window[1];
        if raw_db >= y0 && raw_db <= y1 {
            let ratio = (raw_db - y0) / (y1 - y0);
            let interpolated = x0 as f64 + ratio * (x1 - x0) as f64;
            let rounded = interpolated.round().clamp(1.0, PITCH_BEND_MAX as f64) as u16;
            return Ok(rounded);
        }
    }
    Ok(PITCH_BEND_MAX)
}

pub fn pitch_bend_to_normalized(value_14bit: u16) -> Result<f64, McuSpecError> {
    if value_14bit > PITCH_BEND_MAX {
        return Err(McuSpecError::InvalidPitchBendValue { value: value_14bit });
    }
    Ok(value_14bit as f64 / PITCH_BEND_MAX as f64)
}

pub fn normalized_to_pitch_bend(norm: f64) -> Result<u16, McuSpecError> {
    if norm.is_nan() || norm.is_infinite() || !(0.0..=1.0).contains(&norm) {
        return Err(McuSpecError::InvalidNormalizedValue { value: norm });
    }
    Ok((norm * PITCH_BEND_MAX as f64).round() as u16)
}

pub fn encode_touch_midi(target: McuFaderTarget, touched: bool) -> Result<[u8; 3], McuSpecError> {
    let note = target.touch_note()?;
    let velocity = if touched { 0x7F } else { 0x00 };
    Ok([NOTE_ON_STATUS, note, velocity])
}

pub fn decode_touch_midi(bytes: [u8; 3]) -> Result<(McuFaderTarget, bool), McuSpecError> {
    let status = bytes[0];
    if status != NOTE_ON_STATUS && status != 0x80 {
        return Err(McuSpecError::InvalidMidiStatus { status });
    }
    if bytes[1] > 0x7F {
        return Err(McuSpecError::InvalidMidiDataByte { byte: bytes[1] });
    }
    if bytes[2] > 0x7F {
        return Err(McuSpecError::InvalidMidiDataByte { byte: bytes[2] });
    }
    let target = McuFaderTarget::from_touch_note(bytes[1])?;
    let touched = status == NOTE_ON_STATUS && bytes[2] > 0;
    Ok((target, touched))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchLatchMode {
    TouchSuppress,
    LatchHold,
    ReadOnlyPassThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripTouchPhase {
    Idle,
    Touched { since_ms: u64 },
    Latched { since_ms: u64 },
    ReleaseGuard { released_at_ms: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MotorWritebackDecision {
    SendPitchBend {
        target: McuFaderTarget,
        value_14bit: u16,
        midi_bytes: [u8; 3],
    },
    SuppressFeedbackLoop {
        target: McuFaderTarget,
        held_value_14bit: u16,
        reason: String,
    },
    NoOpUnchanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchStripState {
    pub phase: StripTouchPhase,
    pub last_hw_value: u16,
    pub pending_daw_value: Option<u16>,
    pub suppressed_writeback_count: u64,
    pub motor_flush_count: u64,
}

impl TouchStripState {
    fn new(initial_value: u16) -> Self {
        Self {
            phase: StripTouchPhase::Idle,
            last_hw_value: initial_value,
            pending_daw_value: None,
            suppressed_writeback_count: 0,
            motor_flush_count: 0,
        }
    }

    pub fn is_writeback_blocked(&self) -> bool {
        !matches!(self.phase, StripTouchPhase::Idle)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchLatchGuard {
    mode: TouchLatchMode,
    release_guard_ms: u64,
    last_timestamp_ms: u64,
    strips: BTreeMap<u8, TouchStripState>,
}

impl TouchLatchGuard {
    pub fn new(mode: TouchLatchMode, release_guard_ms: u64, has_master: bool) -> Self {
        let mut strips = BTreeMap::new();
        for ch in 0..STRIPS_PER_UNIT as u8 {
            strips.insert(ch, TouchStripState::new(0));
        }
        if has_master {
            strips.insert(
                MASTER_FADER_CHANNEL,
                TouchStripState::new(PITCH_BEND_UNITY_0DB),
            );
        }
        Self {
            mode,
            release_guard_ms,
            last_timestamp_ms: 0,
            strips,
        }
    }

    pub fn mode(&self) -> TouchLatchMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: TouchLatchMode) {
        self.mode = mode;
    }

    pub fn release_guard_ms(&self) -> u64 {
        self.release_guard_ms
    }

    pub fn strip_state(&self, target: McuFaderTarget) -> Result<&TouchStripState, McuSpecError> {
        let ch = target.midi_channel()?;
        self.strips.get(&ch).ok_or(McuSpecError::InvalidMidiStatus {
            status: PITCH_BEND_STATUS_BASE | ch,
        })
    }

    fn validate_timestamp(&mut self, now_ms: u64) -> Result<(), McuSpecError> {
        if now_ms < self.last_timestamp_ms {
            return Err(McuSpecError::NonMonotonicTimestamp {
                previous_ms: self.last_timestamp_ms,
                current_ms: now_ms,
            });
        }
        self.last_timestamp_ms = now_ms;
        Ok(())
    }

    pub fn on_touch_event(
        &mut self,
        target: McuFaderTarget,
        touched: bool,
        now_ms: u64,
    ) -> Result<Option<MotorWritebackDecision>, McuSpecError> {
        self.validate_timestamp(now_ms)?;
        let ch = target.midi_channel()?;
        let Some(state) = self.strips.get_mut(&ch) else {
            return Err(McuSpecError::InvalidMidiStatus {
                status: PITCH_BEND_STATUS_BASE | ch,
            });
        };

        if touched {
            state.phase = match self.mode {
                TouchLatchMode::LatchHold => StripTouchPhase::Latched { since_ms: now_ms },
                TouchLatchMode::TouchSuppress | TouchLatchMode::ReadOnlyPassThrough => {
                    StripTouchPhase::Touched { since_ms: now_ms }
                }
            };
            return Ok(None);
        }

        match self.mode {
            TouchLatchMode::LatchHold => Ok(None),
            TouchLatchMode::TouchSuppress | TouchLatchMode::ReadOnlyPassThrough => {
                if self.release_guard_ms > 0 {
                    state.phase = StripTouchPhase::ReleaseGuard {
                        released_at_ms: now_ms,
                    };
                    Ok(None)
                } else {
                    state.phase = StripTouchPhase::Idle;
                    Self::flush_pending_for_strip(target, state)
                }
            }
        }
    }

    pub fn release_latch(
        &mut self,
        target: McuFaderTarget,
        now_ms: u64,
    ) -> Result<Option<MotorWritebackDecision>, McuSpecError> {
        self.validate_timestamp(now_ms)?;
        let ch = target.midi_channel()?;
        let Some(state) = self.strips.get_mut(&ch) else {
            return Err(McuSpecError::InvalidMidiStatus {
                status: PITCH_BEND_STATUS_BASE | ch,
            });
        };
        if self.release_guard_ms > 0 {
            state.phase = StripTouchPhase::ReleaseGuard {
                released_at_ms: now_ms,
            };
            Ok(None)
        } else {
            state.phase = StripTouchPhase::Idle;
            Self::flush_pending_for_strip(target, state)
        }
    }

    pub fn on_hardware_fader_move(
        &mut self,
        target: McuFaderTarget,
        value_14bit: u16,
        now_ms: u64,
    ) -> Result<(), McuSpecError> {
        self.validate_timestamp(now_ms)?;
        if value_14bit > PITCH_BEND_MAX {
            return Err(McuSpecError::InvalidPitchBendValue { value: value_14bit });
        }
        let ch = target.midi_channel()?;
        let Some(state) = self.strips.get_mut(&ch) else {
            return Err(McuSpecError::InvalidMidiStatus {
                status: PITCH_BEND_STATUS_BASE | ch,
            });
        };
        state.last_hw_value = value_14bit;
        Ok(())
    }

    pub fn on_daw_fader_update(
        &mut self,
        target: McuFaderTarget,
        value_14bit: u16,
        now_ms: u64,
    ) -> Result<MotorWritebackDecision, McuSpecError> {
        self.validate_timestamp(now_ms)?;
        if value_14bit > PITCH_BEND_MAX {
            return Err(McuSpecError::InvalidPitchBendValue { value: value_14bit });
        }
        let ch = target.midi_channel()?;
        let Some(state) = self.strips.get_mut(&ch) else {
            return Err(McuSpecError::InvalidMidiStatus {
                status: PITCH_BEND_STATUS_BASE | ch,
            });
        };

        if let StripTouchPhase::ReleaseGuard { released_at_ms } = state.phase
            && now_ms.saturating_sub(released_at_ms) >= self.release_guard_ms
        {
            state.phase = StripTouchPhase::Idle;
        }

        let blocked = match self.mode {
            TouchLatchMode::ReadOnlyPassThrough => false,
            TouchLatchMode::TouchSuppress | TouchLatchMode::LatchHold => {
                state.is_writeback_blocked()
            }
        };

        if blocked {
            state.pending_daw_value = Some(value_14bit);
            state.suppressed_writeback_count = state.suppressed_writeback_count.saturating_add(1);
            let reason = match state.phase {
                StripTouchPhase::Touched { .. } => {
                    "推子正被电容触摸按住，已拦截电机回写以防反馈震荡".to_string()
                }
                StripTouchPhase::Latched { .. } => {
                    "推子处于触摸锁定写入态，已拦截电机回写".to_string()
                }
                StripTouchPhase::ReleaseGuard { .. } => {
                    "推子处于松手防抖保护窗口内，暂缓电机回写".to_string()
                }
                StripTouchPhase::Idle => "通道空闲".to_string(),
            };
            return Ok(MotorWritebackDecision::SuppressFeedbackLoop {
                target,
                held_value_14bit: value_14bit,
                reason,
            });
        }

        if state.last_hw_value == value_14bit {
            state.pending_daw_value = None;
            return Ok(MotorWritebackDecision::NoOpUnchanged);
        }

        state.last_hw_value = value_14bit;
        state.pending_daw_value = None;
        state.motor_flush_count = state.motor_flush_count.saturating_add(1);
        let midi_bytes = encode_pitch_bend_midi(target, value_14bit)?;
        Ok(MotorWritebackDecision::SendPitchBend {
            target,
            value_14bit,
            midi_bytes,
        })
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<Vec<MotorWritebackDecision>, McuSpecError> {
        self.validate_timestamp(now_ms)?;
        let mut decisions = Vec::new();
        for (&ch, state) in &mut self.strips {
            if let StripTouchPhase::ReleaseGuard { released_at_ms } = state.phase
                && now_ms.saturating_sub(released_at_ms) >= self.release_guard_ms
            {
                state.phase = StripTouchPhase::Idle;
                let target = McuFaderTarget::from_midi_channel(ch)?;
                if let Some(decision) = Self::flush_pending_for_strip(target, state)? {
                    decisions.push(decision);
                }
            }
        }
        Ok(decisions)
    }

    pub fn total_suppressed_writebacks(&self) -> u64 {
        self.strips
            .values()
            .map(|s| s.suppressed_writeback_count)
            .sum()
    }

    fn flush_pending_for_strip(
        target: McuFaderTarget,
        state: &mut TouchStripState,
    ) -> Result<Option<MotorWritebackDecision>, McuSpecError> {
        let Some(pending) = state.pending_daw_value.take() else {
            return Ok(None);
        };
        if pending == state.last_hw_value {
            return Ok(None);
        }
        state.last_hw_value = pending;
        state.motor_flush_count = state.motor_flush_count.saturating_add(1);
        let midi_bytes = encode_pitch_bend_midi(target, pending)?;
        Ok(Some(MotorWritebackDecision::SendPitchBend {
            target,
            value_14bit: pending,
            midi_bytes,
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LcdTextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuLcdDirtySpan {
    pub offset: u8,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuLcdDiffPacket {
    pub offset: u8,
    pub payload_len: usize,
    pub sysex_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuLcdDiffStats {
    pub dirty_cell_count: usize,
    pub packet_count: usize,
    pub total_wire_bytes: usize,
    pub full_refresh_wire_bytes: usize,
    pub saved_wire_bytes: usize,
}

pub fn sanitize_lcd_ascii_byte(ch: char) -> u8 {
    if ch.is_ascii() {
        let b = ch as u8;
        if (0x20..=0x7E).contains(&b) { b } else { b' ' }
    } else {
        b'?'
    }
}

pub fn format_strip_cell_7(text: &str, align: LcdTextAlign) -> [u8; LCD_STRIP_WIDTH] {
    let mut sanitized: Vec<u8> = text
        .chars()
        .take(LCD_STRIP_WIDTH)
        .map(sanitize_lcd_ascii_byte)
        .collect();
    let len = sanitized.len();
    let mut cell = [b' '; LCD_STRIP_WIDTH];
    if len == 0 {
        return cell;
    }
    let pad = LCD_STRIP_WIDTH - len;
    let start = match align {
        LcdTextAlign::Left => 0,
        LcdTextAlign::Center => pad / 2,
        LcdTextAlign::Right => pad,
    };
    cell[start..start + len].copy_from_slice(&sanitized[..len]);
    sanitized.clear();
    cell
}

pub fn encode_lcd_sysex(
    role: McuUnitRole,
    offset: u8,
    ascii_bytes: &[u8],
) -> Result<Vec<u8>, McuSpecError> {
    if (offset as usize) >= LCD_TOTAL_CELLS {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: format!("偏移量 {} 超出 56x2 范围", offset),
        });
    }
    if ascii_bytes.is_empty() {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: "LCD 写入载荷不能为空".to_string(),
        });
    }
    if (offset as usize) + ascii_bytes.len() > LCD_TOTAL_CELLS {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: format!(
                "写入区间 {}..{} 超出 112 字符上限",
                offset,
                (offset as usize) + ascii_bytes.len()
            ),
        });
    }
    for &b in ascii_bytes {
        if !(0x20..=0x7E).contains(&b) {
            return Err(McuSpecError::InvalidLcdSysex {
                reason: format!("包含非法非可见 ASCII 字节 0x{:02X}", b),
            });
        }
    }
    let mut packet = Vec::with_capacity(SYSEX_OVERHEAD_BYTES + ascii_bytes.len());
    packet.push(SYSEX_START);
    packet.push(MACKIE_MANUF_0);
    packet.push(MACKIE_MANUF_1);
    packet.push(MACKIE_MANUF_2);
    packet.push(role.sysex_model_id());
    packet.push(LCD_WRITE_CMD);
    packet.push(offset);
    packet.extend_from_slice(ascii_bytes);
    packet.push(SYSEX_END);
    Ok(packet)
}

pub fn decode_lcd_sysex(packet: &[u8]) -> Result<(McuUnitRole, u8, Vec<u8>), McuSpecError> {
    if packet.len() < SYSEX_OVERHEAD_BYTES + 1 {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: format!("数据包长度 {} 过短", packet.len()),
        });
    }
    if packet[0] != SYSEX_START || packet[packet.len() - 1] != SYSEX_END {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: "缺少 SysEx 起始字节 0xF0 或结束字节 0xF7".to_string(),
        });
    }
    if packet[1] != MACKIE_MANUF_0 || packet[2] != MACKIE_MANUF_1 || packet[3] != MACKIE_MANUF_2 {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: "厂商标识不是 Mackie 00 00 66".to_string(),
        });
    }
    let role = McuUnitRole::from_sysex_model_id(packet[4])?;
    if packet[5] != LCD_WRITE_CMD {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: format!("指令字节 0x{:02X} 不是 LCD 写入指令 0x12", packet[5]),
        });
    }
    let offset = packet[6];
    let payload = &packet[7..packet.len() - 1];
    if (offset as usize) + payload.len() > LCD_TOTAL_CELLS {
        return Err(McuSpecError::InvalidLcdSysex {
            reason: "解码区间超出 56x2 显示缓冲区".to_string(),
        });
    }
    for &b in payload {
        if b > 0x7F {
            return Err(McuSpecError::InvalidLcdSysex {
                reason: format!("SysEx 数据区包含高位字节 0x{:02X}", b),
            });
        }
    }
    Ok((role, offset, payload.to_vec()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuLcdDiffEngine {
    role: McuUnitRole,
    gap_coalesce_bytes: usize,
    shadow: [u8; LCD_TOTAL_CELLS],
    target: [u8; LCD_TOTAL_CELLS],
    force_full_sync: bool,
}

impl McuLcdDiffEngine {
    pub fn new(role: McuUnitRole, gap_coalesce_bytes: usize) -> Self {
        Self {
            role,
            gap_coalesce_bytes,
            shadow: [b' '; LCD_TOTAL_CELLS],
            target: [b' '; LCD_TOTAL_CELLS],
            force_full_sync: false,
        }
    }

    pub fn role(&self) -> McuUnitRole {
        self.role
    }

    pub fn invalidate_all(&mut self) {
        self.force_full_sync = true;
    }

    pub fn clear_target(&mut self) {
        self.target = [b' '; LCD_TOTAL_CELLS];
    }

    pub fn write_strip_cell(
        &mut self,
        row: usize,
        strip_index: usize,
        text: &str,
        align: LcdTextAlign,
    ) -> Result<(), McuSpecError> {
        if row >= LCD_ROWS {
            return Err(McuSpecError::InvalidLcdCoordinate {
                row,
                col: strip_index * LCD_STRIP_WIDTH,
            });
        }
        if strip_index >= STRIPS_PER_UNIT {
            return Err(McuSpecError::InvalidStripIndex { strip_index });
        }
        let formatted = format_strip_cell_7(text, align);
        let start = row * LCD_COLS + strip_index * LCD_STRIP_WIDTH;
        self.target[start..start + LCD_STRIP_WIDTH].copy_from_slice(&formatted);
        Ok(())
    }

    pub fn write_at(&mut self, row: usize, col: usize, text: &str) -> Result<(), McuSpecError> {
        if row >= LCD_ROWS || col >= LCD_COLS {
            return Err(McuSpecError::InvalidLcdCoordinate { row, col });
        }
        let row_base = row * LCD_COLS;
        for (idx, ch) in text.chars().enumerate() {
            if col + idx >= LCD_COLS {
                break;
            }
            self.target[row_base + col + idx] = sanitize_lcd_ascii_byte(ch);
        }
        Ok(())
    }

    pub fn read_target_row(&self, row: usize) -> Result<String, McuSpecError> {
        if row >= LCD_ROWS {
            return Err(McuSpecError::InvalidLcdCoordinate { row, col: 0 });
        }
        let start = row * LCD_COLS;
        let slice = &self.target[start..start + LCD_COLS];
        Ok(slice.iter().map(|&b| b as char).collect())
    }

    pub fn read_shadow_row(&self, row: usize) -> Result<String, McuSpecError> {
        if row >= LCD_ROWS {
            return Err(McuSpecError::InvalidLcdCoordinate { row, col: 0 });
        }
        let start = row * LCD_COLS;
        let slice = &self.shadow[start..start + LCD_COLS];
        Ok(slice.iter().map(|&b| b as char).collect())
    }

    pub fn compute_dirty_spans(&self) -> Vec<McuLcdDirtySpan> {
        if self.force_full_sync {
            return vec![McuLcdDirtySpan {
                offset: 0,
                bytes: self.target.to_vec(),
            }];
        }
        let mut raw_ranges: Vec<(usize, usize)> = Vec::new();
        let mut cursor = 0usize;
        while cursor < LCD_TOTAL_CELLS {
            if self.target[cursor] != self.shadow[cursor] {
                let start = cursor;
                cursor += 1;
                while cursor < LCD_TOTAL_CELLS && self.target[cursor] != self.shadow[cursor] {
                    cursor += 1;
                }
                raw_ranges.push((start, cursor));
            } else {
                cursor += 1;
            }
        }
        if raw_ranges.is_empty() {
            return Vec::new();
        }
        let mut merged: Vec<(usize, usize)> = Vec::with_capacity(raw_ranges.len());
        let mut current = raw_ranges[0];
        for next in raw_ranges.into_iter().skip(1) {
            let gap = next.0.saturating_sub(current.1);
            if gap <= self.gap_coalesce_bytes {
                current.1 = next.1;
            } else {
                merged.push(current);
                current = next;
            }
        }
        merged.push(current);

        merged
            .into_iter()
            .map(|(start, end)| McuLcdDirtySpan {
                offset: start as u8,
                bytes: self.target[start..end].to_vec(),
            })
            .collect()
    }

    pub fn flush_diff(&mut self) -> Result<(Vec<McuLcdDiffPacket>, McuLcdDiffStats), McuSpecError> {
        let dirty_cells = if self.force_full_sync {
            LCD_TOTAL_CELLS
        } else {
            self.target
                .iter()
                .zip(self.shadow.iter())
                .filter(|(a, b)| a != b)
                .count()
        };
        let spans = self.compute_dirty_spans();
        let mut packets = Vec::with_capacity(spans.len());
        let mut total_wire_bytes = 0usize;

        for span in spans {
            let sysex_bytes = encode_lcd_sysex(self.role, span.offset, &span.bytes)?;
            total_wire_bytes += sysex_bytes.len();
            packets.push(McuLcdDiffPacket {
                offset: span.offset,
                payload_len: span.bytes.len(),
                sysex_bytes,
            });
        }

        self.shadow = self.target;
        self.force_full_sync = false;

        let full_refresh_wire_bytes = SYSEX_OVERHEAD_BYTES + LCD_TOTAL_CELLS;
        let saved_wire_bytes = full_refresh_wire_bytes.saturating_sub(total_wire_bytes);
        let stats = McuLcdDiffStats {
            dirty_cell_count: dirty_cells,
            packet_count: packets.len(),
            total_wire_bytes,
            full_refresh_wire_bytes,
            saved_wire_bytes,
        };
        Ok((packets, stats))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct McuTrackStripModel {
    pub track_id: usize,
    pub name: String,
    pub fader_db: McuFaderDb,
    pub pan_label: Option<String>,
}

impl McuTrackStripModel {
    pub fn new(track_id: usize, name: impl Into<String>, fader_db: McuFaderDb) -> Self {
        Self {
            track_id,
            name: name.into(),
            fader_db,
            pan_label: None,
        }
    }

    pub fn with_pan_label(mut self, pan_label: impl Into<String>) -> Self {
        self.pan_label = Some(pan_label.into());
        self
    }

    pub fn lcd_bottom_text(&self) -> String {
        if let Some(pan) = &self.pan_label {
            pan.clone()
        } else {
            self.fader_db.format_lcd_label()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuOutboundMessage {
    MotorPitchBend {
        unit_id: u8,
        target: McuFaderTarget,
        value_14bit: u16,
        midi_bytes: [u8; 3],
    },
    LcdSysEx {
        unit_id: u8,
        offset: u8,
        sysex_bytes: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuInboundEvent {
    HardwareFaderMove {
        unit_id: u8,
        midi_bytes: [u8; 3],
        now_ms: u64,
    },
    HardwareTouch {
        unit_id: u8,
        midi_bytes: [u8; 3],
        now_ms: u64,
    },
    BankLeft {
        now_ms: u64,
    },
    BankRight {
        now_ms: u64,
    },
    ChannelLeft {
        now_ms: u64,
    },
    ChannelRight {
        now_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum McuControllerAction {
    TrackFaderChanged {
        track_index: usize,
        fader_db: McuFaderDb,
        value_14bit: u16,
    },
    MasterFaderChanged {
        fader_db: McuFaderDb,
        value_14bit: u16,
    },
    BankOffsetChanged {
        previous_offset: usize,
        new_offset: usize,
    },
    UnmappedStripIgnored {
        unit_id: u8,
        local_strip: usize,
    },
    TouchStateUpdated {
        unit_id: u8,
        target: McuFaderTarget,
        touched: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuBankDiagnostics {
    pub unit_count: usize,
    pub total_visible_strips: usize,
    pub total_tracks: usize,
    pub bank_offset: usize,
    pub total_suppressed_writebacks: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
struct McuUnitRuntime {
    touch_guard: TouchLatchGuard,
    lcd: McuLcdDiffEngine,
}

#[derive(Debug, Clone)]
pub struct McuFaderBankController {
    topology: McuCascadeTopology,
    pager: McuBankPager,
    tracks: Vec<McuTrackStripModel>,
    master_db: McuFaderDb,
    units: BTreeMap<u8, McuUnitRuntime>,
}

impl McuFaderBankController {
    pub fn new(
        topology: McuCascadeTopology,
        tracks: Vec<McuTrackStripModel>,
        paging_policy: McuPagingPolicy,
        touch_mode: TouchLatchMode,
    ) -> Self {
        let pager = McuBankPager::new(topology.total_visible_strips(), tracks.len(), paging_policy);
        let mut units = BTreeMap::new();
        for slot in topology.slots() {
            let touch_guard = TouchLatchGuard::new(
                touch_mode,
                DEFAULT_RELEASE_GUARD_MS,
                slot.role.has_master_fader(),
            );
            let lcd = McuLcdDiffEngine::new(slot.role, DEFAULT_GAP_COALESCE_BYTES);
            units.insert(slot.unit_id, McuUnitRuntime { touch_guard, lcd });
        }
        Self {
            topology,
            pager,
            tracks,
            master_db: McuFaderDb::Finite(0.0),
            units,
        }
    }

    pub fn topology(&self) -> &McuCascadeTopology {
        &self.topology
    }

    pub fn bank_offset(&self) -> usize {
        self.pager.bank_offset()
    }

    pub fn tracks(&self) -> &[McuTrackStripModel] {
        &self.tracks
    }

    pub fn master_db(&self) -> McuFaderDb {
        self.master_db
    }

    pub fn unit_lcd(&self, unit_id: u8) -> Result<&McuLcdDiffEngine, McuSpecError> {
        self.units
            .get(&unit_id)
            .map(|u| &u.lcd)
            .ok_or(McuSpecError::UnknownUnitId { unit_id })
    }

    pub fn unit_touch_guard(&self, unit_id: u8) -> Result<&TouchLatchGuard, McuSpecError> {
        self.units
            .get(&unit_id)
            .map(|u| &u.touch_guard)
            .ok_or(McuSpecError::UnknownUnitId { unit_id })
    }

    pub fn sync_visible_bank(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<McuOutboundMessage>, McuSpecError> {
        let mut outbound = Vec::new();
        let offset = self.pager.bank_offset();

        for slot in self.topology.slots() {
            let Some(runtime) = self.units.get_mut(&slot.unit_id) else {
                return Err(McuSpecError::UnknownUnitId {
                    unit_id: slot.unit_id,
                });
            };
            for local_strip in 0..STRIPS_PER_UNIT {
                let global_track = offset + slot.cascade_strip_offset + local_strip;
                let (top_text, bottom_text, target_pb) =
                    if let Some(track) = self.tracks.get(global_track) {
                        let pb = db_to_pitch_bend(track.fader_db)?;
                        (track.name.as_str(), track.lcd_bottom_text(), pb)
                    } else {
                        ("", "       ".to_string(), 0)
                    };

                runtime
                    .lcd
                    .write_strip_cell(0, local_strip, top_text, LcdTextAlign::Left)?;
                runtime
                    .lcd
                    .write_strip_cell(1, local_strip, &bottom_text, LcdTextAlign::Right)?;

                let decision = runtime.touch_guard.on_daw_fader_update(
                    McuFaderTarget::Strip(local_strip),
                    target_pb,
                    now_ms,
                )?;
                if let MotorWritebackDecision::SendPitchBend {
                    target,
                    value_14bit,
                    midi_bytes,
                } = decision
                {
                    outbound.push(McuOutboundMessage::MotorPitchBend {
                        unit_id: slot.unit_id,
                        target,
                        value_14bit,
                        midi_bytes,
                    });
                }
            }

            if slot.role.has_master_fader() {
                let master_pb = db_to_pitch_bend(self.master_db)?;
                let decision = runtime.touch_guard.on_daw_fader_update(
                    McuFaderTarget::Master,
                    master_pb,
                    now_ms,
                )?;
                if let MotorWritebackDecision::SendPitchBend {
                    target,
                    value_14bit,
                    midi_bytes,
                } = decision
                {
                    outbound.push(McuOutboundMessage::MotorPitchBend {
                        unit_id: slot.unit_id,
                        target,
                        value_14bit,
                        midi_bytes,
                    });
                }
            }

            let (lcd_packets, _) = runtime.lcd.flush_diff()?;
            for pkt in lcd_packets {
                outbound.push(McuOutboundMessage::LcdSysEx {
                    unit_id: slot.unit_id,
                    offset: pkt.offset,
                    sysex_bytes: pkt.sysex_bytes,
                });
            }
        }

        Ok(outbound)
    }

    pub fn apply_daw_track_db(
        &mut self,
        track_index: usize,
        fader_db: McuFaderDb,
        now_ms: u64,
    ) -> Result<(MotorWritebackDecision, Vec<McuOutboundMessage>), McuSpecError> {
        let value_14bit = db_to_pitch_bend(fader_db)?;
        let Some(track) = self.tracks.get_mut(track_index) else {
            return Err(McuSpecError::InvalidStripIndex {
                strip_index: track_index,
            });
        };
        track.fader_db = fader_db;
        let bottom_text = track.lcd_bottom_text();

        let Some((unit_id, local_strip)) = self
            .topology
            .locate_track_strip(track_index, self.pager.bank_offset())
        else {
            return Ok((MotorWritebackDecision::NoOpUnchanged, Vec::new()));
        };

        let Some(runtime) = self.units.get_mut(&unit_id) else {
            return Err(McuSpecError::UnknownUnitId { unit_id });
        };

        let mut outbound = Vec::new();
        let decision = runtime.touch_guard.on_daw_fader_update(
            McuFaderTarget::Strip(local_strip),
            value_14bit,
            now_ms,
        )?;
        if let MotorWritebackDecision::SendPitchBend {
            target,
            value_14bit: val,
            midi_bytes,
        } = &decision
        {
            outbound.push(McuOutboundMessage::MotorPitchBend {
                unit_id,
                target: *target,
                value_14bit: *val,
                midi_bytes: *midi_bytes,
            });
        }

        runtime
            .lcd
            .write_strip_cell(1, local_strip, &bottom_text, LcdTextAlign::Right)?;
        let (lcd_packets, _) = runtime.lcd.flush_diff()?;
        for pkt in lcd_packets {
            outbound.push(McuOutboundMessage::LcdSysEx {
                unit_id,
                offset: pkt.offset,
                sysex_bytes: pkt.sysex_bytes,
            });
        }

        Ok((decision, outbound))
    }

    pub fn handle_inbound(
        &mut self,
        event: McuInboundEvent,
    ) -> Result<(Vec<McuControllerAction>, Vec<McuOutboundMessage>), McuSpecError> {
        match event {
            McuInboundEvent::HardwareFaderMove {
                unit_id,
                midi_bytes,
                now_ms,
            } => {
                let slot = self.topology.slot_by_id(unit_id)?.clone();
                let (target, value_14bit) = decode_pitch_bend_midi(midi_bytes)?;
                if target == McuFaderTarget::Master && !slot.role.has_master_fader() {
                    return Err(McuSpecError::InvalidMasterOnExtender { unit_id });
                }
                let Some(runtime) = self.units.get_mut(&unit_id) else {
                    return Err(McuSpecError::UnknownUnitId { unit_id });
                };
                runtime
                    .touch_guard
                    .on_hardware_fader_move(target, value_14bit, now_ms)?;
                let fader_db = pitch_bend_to_db(value_14bit)?;

                match target {
                    McuFaderTarget::Master => {
                        self.master_db = fader_db;
                        Ok((
                            vec![McuControllerAction::MasterFaderChanged {
                                fader_db,
                                value_14bit,
                            }],
                            Vec::new(),
                        ))
                    }
                    McuFaderTarget::Strip(local_strip) => {
                        let mapped = self.topology.resolve_track_index(
                            unit_id,
                            local_strip,
                            self.pager.bank_offset(),
                            self.tracks.len(),
                        )?;
                        let Some(track_index) = mapped else {
                            return Ok((
                                vec![McuControllerAction::UnmappedStripIgnored {
                                    unit_id,
                                    local_strip,
                                }],
                                Vec::new(),
                            ));
                        };
                        self.tracks[track_index].fader_db = fader_db;
                        let bottom_text = self.tracks[track_index].lcd_bottom_text();
                        runtime.lcd.write_strip_cell(
                            1,
                            local_strip,
                            &bottom_text,
                            LcdTextAlign::Right,
                        )?;
                        let (lcd_packets, _) = runtime.lcd.flush_diff()?;
                        let outbound = lcd_packets
                            .into_iter()
                            .map(|pkt| McuOutboundMessage::LcdSysEx {
                                unit_id,
                                offset: pkt.offset,
                                sysex_bytes: pkt.sysex_bytes,
                            })
                            .collect();
                        Ok((
                            vec![McuControllerAction::TrackFaderChanged {
                                track_index,
                                fader_db,
                                value_14bit,
                            }],
                            outbound,
                        ))
                    }
                }
            }
            McuInboundEvent::HardwareTouch {
                unit_id,
                midi_bytes,
                now_ms,
            } => {
                let slot = self.topology.slot_by_id(unit_id)?.clone();
                let (target, touched) = decode_touch_midi(midi_bytes)?;
                if target == McuFaderTarget::Master && !slot.role.has_master_fader() {
                    return Err(McuSpecError::InvalidMasterOnExtender { unit_id });
                }
                let Some(runtime) = self.units.get_mut(&unit_id) else {
                    return Err(McuSpecError::UnknownUnitId { unit_id });
                };
                let maybe_decision = runtime
                    .touch_guard
                    .on_touch_event(target, touched, now_ms)?;
                let mut outbound = Vec::new();
                if let Some(MotorWritebackDecision::SendPitchBend {
                    target: t,
                    value_14bit,
                    midi_bytes: pb_bytes,
                }) = maybe_decision
                {
                    outbound.push(McuOutboundMessage::MotorPitchBend {
                        unit_id,
                        target: t,
                        value_14bit,
                        midi_bytes: pb_bytes,
                    });
                }
                Ok((
                    vec![McuControllerAction::TouchStateUpdated {
                        unit_id,
                        target,
                        touched,
                    }],
                    outbound,
                ))
            }
            McuInboundEvent::BankLeft { now_ms } => {
                let prev = self.pager.bank_offset();
                if self.pager.bank_left() {
                    let outbound = self.sync_visible_bank(now_ms)?;
                    Ok((
                        vec![McuControllerAction::BankOffsetChanged {
                            previous_offset: prev,
                            new_offset: self.pager.bank_offset(),
                        }],
                        outbound,
                    ))
                } else {
                    Ok((Vec::new(), Vec::new()))
                }
            }
            McuInboundEvent::BankRight { now_ms } => {
                let prev = self.pager.bank_offset();
                if self.pager.bank_right() {
                    let outbound = self.sync_visible_bank(now_ms)?;
                    Ok((
                        vec![McuControllerAction::BankOffsetChanged {
                            previous_offset: prev,
                            new_offset: self.pager.bank_offset(),
                        }],
                        outbound,
                    ))
                } else {
                    Ok((Vec::new(), Vec::new()))
                }
            }
            McuInboundEvent::ChannelLeft { now_ms } => {
                let prev = self.pager.bank_offset();
                if self.pager.channel_left() {
                    let outbound = self.sync_visible_bank(now_ms)?;
                    Ok((
                        vec![McuControllerAction::BankOffsetChanged {
                            previous_offset: prev,
                            new_offset: self.pager.bank_offset(),
                        }],
                        outbound,
                    ))
                } else {
                    Ok((Vec::new(), Vec::new()))
                }
            }
            McuInboundEvent::ChannelRight { now_ms } => {
                let prev = self.pager.bank_offset();
                if self.pager.channel_right() {
                    let outbound = self.sync_visible_bank(now_ms)?;
                    Ok((
                        vec![McuControllerAction::BankOffsetChanged {
                            previous_offset: prev,
                            new_offset: self.pager.bank_offset(),
                        }],
                        outbound,
                    ))
                } else {
                    Ok((Vec::new(), Vec::new()))
                }
            }
        }
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<Vec<McuOutboundMessage>, McuSpecError> {
        let mut outbound = Vec::new();
        for (&unit_id, runtime) in &mut self.units {
            let decisions = runtime.touch_guard.tick(now_ms)?;
            for decision in decisions {
                if let MotorWritebackDecision::SendPitchBend {
                    target,
                    value_14bit,
                    midi_bytes,
                } = decision
                {
                    outbound.push(McuOutboundMessage::MotorPitchBend {
                        unit_id,
                        target,
                        value_14bit,
                        midi_bytes,
                    });
                }
            }
        }
        Ok(outbound)
    }

    pub fn diagnostics(&self) -> McuBankDiagnostics {
        let total_suppressed_writebacks: u64 = self
            .units
            .values()
            .map(|u| u.touch_guard.total_suppressed_writebacks())
            .sum();
        let unit_count = self.topology.unit_count();
        let total_visible_strips = self.topology.total_visible_strips();
        let total_tracks = self.tracks.len();
        let bank_offset = self.pager.bank_offset();
        let summary_zh = format!(
            "MCU 级联 {} 台设备（共 {} 路物理推子），当前视图偏移 {} / 总轨数 {}，累计防回写拦截 {} 次",
            unit_count,
            total_visible_strips,
            bank_offset,
            total_tracks,
            total_suppressed_writebacks
        );
        McuBankDiagnostics {
            unit_count,
            total_visible_strips,
            total_tracks,
            bank_offset,
            total_suppressed_writebacks,
            summary_zh,
        }
    }
}

#[cfg(test)]
mod tests;
