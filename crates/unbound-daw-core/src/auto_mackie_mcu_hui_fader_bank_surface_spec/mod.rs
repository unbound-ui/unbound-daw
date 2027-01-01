use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_DATA_BYTE: u8 = 0x7F;
const MAX_FADER_RAW: u16 = 16_383;
const DEFAULT_UNITY_RAW: u16 = 12_608;
const FADER_MIN_DB: f64 = -90.0;
const FADER_MAX_DB: f64 = 10.0;
const MCU_SCRIBBLE_COLS: usize = 56;
const MCU_SCRIBBLE_ROWS: usize = 2;
const MCU_SCRIBBLE_TOTAL: usize = MCU_SCRIBBLE_COLS * MCU_SCRIBBLE_ROWS;
const MCU_STRIP_WIDTH: usize = 7;
const HUI_STRIP_WIDTH: usize = 4;
const HUI_CHANNELS_PER_UNIT: usize = 8;
const MCU_SYSEX_GAP_MERGE_LIMIT: usize = 6;
const DEFAULT_HUI_HALF_PACKET_TIMEOUT_MS: u64 = 50;
const TIMECODE_DIGITS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfaceError {
    EmptyTopology,
    InvalidChannelWidth { width: usize },
    DuplicateUnitId { unit_id: u8 },
    InvalidSlotIndex { slot: usize, total_slots: usize },
    InvalidTrackId { track_id: u32 },
    DuplicateTrackId { track_id: u32 },
    InvalidMidiDataByte { byte: u8 },
    InvalidFaderRawValue { value: u16 },
    InvalidDecibelValue { millidb: i32 },
    InvalidHuiZone { zone: u8 },
    InvalidMeterChannel { channel: u8 },
    InvalidMeterLevel { level: u8 },
    InvalidVpotChannel { channel: u8 },
    InvalidVpotPosition { position: u8 },
    InvalidTimecodeLength { actual: usize },
    InvalidTimecodeChar { ch: char },
    PinSlotConflict { slot: usize, existing_track: u32 },
    InvalidCooldownMs { ms: u64 },
    InvalidDeadband { deadband: u16 },
    InvalidMeterThrottleMs { ms: u64 },
    InvalidUnityCalibration { raw: u16 },
    InvalidMidiStatus { status: u8 },
    UnknownUnitId { unit_id: u8 },
}

impl fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "控台拓扑至少需要包含一个控台单元"),
            Self::InvalidChannelWidth { width } => {
                write!(f, "通道条宽度无效：{}，有效范围为一至六十四", width)
            }
            Self::DuplicateUnitId { unit_id } => {
                write!(f, "控台单元编号重复：{}", unit_id)
            }
            Self::InvalidSlotIndex { slot, total_slots } => {
                write!(
                    f,
                    "物理槽位索引越界：请求槽位 {}，当前总槽位数 {}",
                    slot, total_slots
                )
            }
            Self::InvalidTrackId { track_id } => {
                write!(f, "指定的轨道编号不存在：{}", track_id)
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道编号重复注册：{}", track_id)
            }
            Self::InvalidMidiDataByte { byte } => {
                write!(f, "非法七位数据字节：{}，取值不得超过一百二十七", byte)
            }
            Self::InvalidFaderRawValue { value } => {
                write!(
                    f,
                    "十四位电动推子原始值越界：{}，允许范围为零至一万六千三百八十三",
                    value
                )
            }
            Self::InvalidDecibelValue { millidb } => {
                write!(f, "分贝数值无效或超出物理映射范围：千分贝值 {}", millidb)
            }
            Self::InvalidHuiZone { zone } => {
                write!(f, "非法的分区通道编号：{}，有效范围为零至七", zone)
            }
            Self::InvalidMeterChannel { channel } => {
                write!(
                    f,
                    "电平表通道索引越界：{}，单单元仅支持零至七号通道",
                    channel
                )
            }
            Self::InvalidMeterLevel { level } => {
                write!(f, "电平表分段值越界：{}，有效范围为零至十二", level)
            }
            Self::InvalidVpotChannel { channel } => {
                write!(f, "旋转编码器通道索引越界：{}，有效范围为零至七", channel)
            }
            Self::InvalidVpotPosition { position } => {
                write!(
                    f,
                    "旋转编码器灯环位置越界：{}，有效范围为零至十一",
                    position
                )
            }
            Self::InvalidTimecodeLength { actual } => {
                write!(
                    f,
                    "时间码字符长度无效：{}，有效范围为一至十个显示位",
                    actual
                )
            }
            Self::InvalidTimecodeChar { ch } => {
                write!(f, "时间码包含不支持的字符：{}", ch)
            }
            Self::PinSlotConflict {
                slot,
                existing_track,
            } => {
                write!(
                    f,
                    "物理槽位 {} 已被固定轨道 {} 占用，请先解除原固定绑定",
                    slot, existing_track
                )
            }
            Self::InvalidCooldownMs { ms } => {
                write!(f, "防回环冷却时长无效：{} 毫秒，上限为十秒", ms)
            }
            Self::InvalidDeadband { deadband } => {
                write!(f, "迟滞死区阈值越界：{}，不得超过四千零九十六", deadband)
            }
            Self::InvalidMeterThrottleMs { ms } => {
                write!(f, "电平表限频间隔无效：{} 毫秒，上限为五秒", ms)
            }
            Self::InvalidUnityCalibration { raw } => {
                write!(f, "零分贝刻度校准点无效：{}，需位于一千至一万五千之间", raw)
            }
            Self::InvalidMidiStatus { status } => {
                write!(f, "非法的消息状态字节：{}", status)
            }
            Self::UnknownUnitId { unit_id } => {
                write!(f, "未找到指定的控台单元编号：{}", unit_id)
            }
        }
    }
}

impl Error for SurfaceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceProtocol {
    Mcu,
    Hui,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitRole {
    Main,
    Extender,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceUnitConfig {
    pub unit_id: u8,
    pub role: UnitRole,
    pub sysex_device_id: u8,
    pub channel_count: usize,
    pub has_master_fader: bool,
}

impl SurfaceUnitConfig {
    pub fn mcu_main(unit_id: u8) -> Self {
        Self {
            unit_id,
            role: UnitRole::Main,
            sysex_device_id: 0x14,
            channel_count: 8,
            has_master_fader: true,
        }
    }

    pub fn mcu_extender(unit_id: u8) -> Self {
        Self {
            unit_id,
            role: UnitRole::Extender,
            sysex_device_id: 0x15,
            channel_count: 8,
            has_master_fader: false,
        }
    }

    pub fn hui_main(unit_id: u8) -> Self {
        Self {
            unit_id,
            role: UnitRole::Main,
            sysex_device_id: 0x05,
            channel_count: 8,
            has_master_fader: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankStepMode {
    Bank,
    Channel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpotAccelProfile {
    Linear,
    Medium,
    Aggressive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpotRingMode {
    SingleDot,
    BoostCut,
    Wrap,
    Spread,
}

impl VpotRingMode {
    fn mode_bits(self) -> u8 {
        match self {
            Self::SingleDot => 0x00,
            Self::BoostCut => 0x10,
            Self::Wrap => 0x20,
            Self::Spread => 0x30,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceConfig {
    pub protocol: SurfaceProtocol,
    pub units: Vec<SurfaceUnitConfig>,
    pub bank_step_size: usize,
    pub touch_cooldown_ms: u64,
    pub fader_deadband: u16,
    pub fader_unity_raw: u16,
    pub meter_decay_steps_per_sec: f64,
    pub meter_min_interval_ms: u64,
    pub hui_half_packet_timeout_ms: u64,
    pub vpot_accel: VpotAccelProfile,
}

impl SurfaceConfig {
    pub fn default_mcu() -> Self {
        Self {
            protocol: SurfaceProtocol::Mcu,
            units: vec![SurfaceUnitConfig::mcu_main(0)],
            bank_step_size: 8,
            touch_cooldown_ms: 250,
            fader_deadband: 8,
            fader_unity_raw: DEFAULT_UNITY_RAW,
            meter_decay_steps_per_sec: 12.0,
            meter_min_interval_ms: 33,
            hui_half_packet_timeout_ms: DEFAULT_HUI_HALF_PACKET_TIMEOUT_MS,
            vpot_accel: VpotAccelProfile::Medium,
        }
    }

    pub fn default_hui() -> Self {
        Self {
            protocol: SurfaceProtocol::Hui,
            units: vec![SurfaceUnitConfig::hui_main(0)],
            bank_step_size: 8,
            touch_cooldown_ms: 250,
            fader_deadband: 8,
            fader_unity_raw: DEFAULT_UNITY_RAW,
            meter_decay_steps_per_sec: 12.0,
            meter_min_interval_ms: 33,
            hui_half_packet_timeout_ms: DEFAULT_HUI_HALF_PACKET_TIMEOUT_MS,
            vpot_accel: VpotAccelProfile::Medium,
        }
    }

    pub fn validate(&self) -> Result<(), SurfaceError> {
        if self.units.is_empty() {
            return Err(SurfaceError::EmptyTopology);
        }
        if self.bank_step_size == 0 || self.bank_step_size > 64 {
            return Err(SurfaceError::InvalidChannelWidth {
                width: self.bank_step_size,
            });
        }
        if self.touch_cooldown_ms > 10_000 {
            return Err(SurfaceError::InvalidCooldownMs {
                ms: self.touch_cooldown_ms,
            });
        }
        if self.fader_deadband > 4_096 {
            return Err(SurfaceError::InvalidDeadband {
                deadband: self.fader_deadband,
            });
        }
        if self.fader_unity_raw < 1_000 || self.fader_unity_raw > 15_000 {
            return Err(SurfaceError::InvalidUnityCalibration {
                raw: self.fader_unity_raw,
            });
        }
        if self.meter_min_interval_ms > 5_000 {
            return Err(SurfaceError::InvalidMeterThrottleMs {
                ms: self.meter_min_interval_ms,
            });
        }
        let mut seen = BTreeSet::new();
        for unit in &self.units {
            if unit.channel_count == 0 || unit.channel_count > 64 {
                return Err(SurfaceError::InvalidChannelWidth {
                    width: unit.channel_count,
                });
            }
            if unit.sysex_device_id > MAX_MIDI_DATA_BYTE {
                return Err(SurfaceError::InvalidMidiDataByte {
                    byte: unit.sysex_device_id,
                });
            }
            if !seen.insert(unit.unit_id) {
                return Err(SurfaceError::DuplicateUnitId {
                    unit_id: unit.unit_id,
                });
            }
        }
        Ok(())
    }

    pub fn total_slots(&self) -> usize {
        self.units.iter().map(|u| u.channel_count).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackState {
    pub track_id: u32,
    pub name: String,
    pub volume_raw: u16,
    pub pan: i8,
    pub vpot_mode: VpotRingMode,
    pub center_led: bool,
}

impl TrackState {
    pub fn new(track_id: u32, name: impl Into<String>) -> Self {
        Self {
            track_id,
            name: name.into(),
            volume_raw: DEFAULT_UNITY_RAW,
            pan: 0,
            vpot_mode: VpotRingMode::BoostCut,
            center_led: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    Idle,
    Touched,
    Cooldown { release_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiFrameKind {
    FaderMotor,
    ScribbleSysEx,
    VpotLedRing,
    ChannelMeter,
    TimecodeDisplay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiFrame {
    pub unit_id: u8,
    pub kind: MidiFrameKind,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SurfaceAuditCounters {
    pub motor_frames_emitted: u64,
    pub motor_frames_suppressed_touch: u64,
    pub motor_frames_filtered_deadband: u64,
    pub hui_half_packets_dropped: u64,
    pub sysex_frames_emitted: u64,
    pub sysex_payload_bytes: u64,
    pub vpot_led_frames_emitted: u64,
    pub meter_frames_emitted: u64,
    pub meter_frames_throttled: u64,
    pub timecode_frames_emitted: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BankSlotSnapshot {
    pub global_slot: usize,
    pub unit_id: u8,
    pub local_channel: u8,
    pub track_id: Option<u32>,
    pub track_name: String,
    pub is_pinned: bool,
    pub fader_raw: u16,
    pub fader_db: f64,
    pub pan: i8,
    pub touch_phase: TouchPhase,
    pub scribble_row0: String,
    pub scribble_row1: String,
    pub vpot_mode: VpotRingMode,
    pub vpot_position: u8,
    pub meter_level: u8,
    pub meter_clipped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceSnapshot {
    pub protocol: SurfaceProtocol,
    pub bank_offset: usize,
    pub flip_enabled: bool,
    pub total_tracks: usize,
    pub pinned_slots: BTreeMap<usize, u32>,
    pub slots: Vec<BankSlotSnapshot>,
    pub master_fader_raw: u16,
    pub master_fader_db: f64,
    pub timecode: String,
    pub audit: SurfaceAuditCounters,
}

pub fn encode_mcu_pitchbend(channel: u8, value_14bit: u16) -> Result<[u8; 3], SurfaceError> {
    if channel > 8 {
        return Err(SurfaceError::InvalidHuiZone { zone: channel });
    }
    if value_14bit > MAX_FADER_RAW {
        return Err(SurfaceError::InvalidFaderRawValue { value: value_14bit });
    }
    let lsb = (value_14bit & 0x7F) as u8;
    let msb = ((value_14bit >> 7) & 0x7F) as u8;
    Ok([0xE0 | channel, lsb, msb])
}

pub fn decode_mcu_pitchbend(bytes: [u8; 3]) -> Result<(u8, u16), SurfaceError> {
    if bytes[0] < 0xE0 || bytes[0] > 0xE8 {
        return Err(SurfaceError::InvalidMidiStatus { status: bytes[0] });
    }
    if bytes[1] > MAX_MIDI_DATA_BYTE {
        return Err(SurfaceError::InvalidMidiDataByte { byte: bytes[1] });
    }
    if bytes[2] > MAX_MIDI_DATA_BYTE {
        return Err(SurfaceError::InvalidMidiDataByte { byte: bytes[2] });
    }
    let channel = bytes[0] - 0xE0;
    let value = ((bytes[2] as u16) << 7) | (bytes[1] as u16);
    Ok((channel, value))
}

pub fn encode_hui_fader(channel: u8, value_14bit: u16) -> Result<[[u8; 3]; 2], SurfaceError> {
    if channel >= HUI_CHANNELS_PER_UNIT as u8 {
        return Err(SurfaceError::InvalidHuiZone { zone: channel });
    }
    if value_14bit > MAX_FADER_RAW {
        return Err(SurfaceError::InvalidFaderRawValue { value: value_14bit });
    }
    let msb = ((value_14bit >> 7) & 0x7F) as u8;
    let lsb = (value_14bit & 0x7F) as u8;
    Ok([[0xB0, channel, msb], [0xB0, 0x20 + channel, lsb]])
}

pub fn fader_raw_to_normalized(raw: u16) -> Result<f64, SurfaceError> {
    if raw > MAX_FADER_RAW {
        return Err(SurfaceError::InvalidFaderRawValue { value: raw });
    }
    Ok((raw as f64) / (MAX_FADER_RAW as f64))
}

pub fn fader_normalized_to_raw(norm: f64) -> Result<u16, SurfaceError> {
    if !norm.is_finite() || !(0.0..=1.0).contains(&norm) {
        return Err(SurfaceError::InvalidDecibelValue { millidb: -999_999 });
    }
    let raw = (norm * (MAX_FADER_RAW as f64)).round();
    Ok((raw as u16).min(MAX_FADER_RAW))
}

pub fn fader_raw_to_db(raw: u16, unity_raw: u16) -> Result<f64, SurfaceError> {
    if raw > MAX_FADER_RAW {
        return Err(SurfaceError::InvalidFaderRawValue { value: raw });
    }
    if unity_raw < 1_000 || unity_raw > 15_000 {
        return Err(SurfaceError::InvalidUnityCalibration { raw: unity_raw });
    }
    if raw == 0 {
        return Ok(FADER_MIN_DB);
    }
    if raw == unity_raw {
        return Ok(0.0);
    }
    if raw < unity_raw {
        let ratio = (raw as f64) / (unity_raw as f64);
        let curved = 1.0 - ratio;
        Ok(FADER_MIN_DB * curved * curved)
    } else {
        let span = (MAX_FADER_RAW - unity_raw) as f64;
        let offset = (raw - unity_raw) as f64;
        Ok(FADER_MAX_DB * (offset / span))
    }
}

pub fn fader_db_to_raw(db: f64, unity_raw: u16) -> Result<u16, SurfaceError> {
    if unity_raw < 1_000 || unity_raw > 15_000 {
        return Err(SurfaceError::InvalidUnityCalibration { raw: unity_raw });
    }
    if db.is_nan() || db > FADER_MAX_DB + 0.001 {
        let millidb = if db.is_finite() {
            (db * 1000.0).round() as i32
        } else {
            i32::MAX
        };
        return Err(SurfaceError::InvalidDecibelValue { millidb });
    }
    if db <= FADER_MIN_DB {
        return Ok(0);
    }
    if db == 0.0 {
        return Ok(unity_raw);
    }
    if db < 0.0 {
        let normalized_drop = (db / FADER_MIN_DB).clamp(0.0, 1.0);
        let ratio = 1.0 - normalized_drop.sqrt();
        let raw = (ratio * (unity_raw as f64)).round() as u16;
        Ok(raw.min(unity_raw))
    } else {
        let span = (MAX_FADER_RAW - unity_raw) as f64;
        let ratio = (db / FADER_MAX_DB).clamp(0.0, 1.0);
        let raw = unity_raw + (ratio * span).round() as u16;
        Ok(raw.min(MAX_FADER_RAW))
    }
}

pub fn pan_to_fader_raw(pan: i8) -> u16 {
    let clamped = pan.clamp(-64, 63);
    let shifted = (clamped as i32 + 64) as u32;
    ((shifted * (MAX_FADER_RAW as u32) + 63) / 127) as u16
}

pub fn fader_raw_to_pan(raw: u16) -> Result<i8, SurfaceError> {
    if raw > MAX_FADER_RAW {
        return Err(SurfaceError::InvalidFaderRawValue { value: raw });
    }
    let scaled = ((raw as u32) * 127 + (MAX_FADER_RAW as u32 / 2)) / (MAX_FADER_RAW as u32);
    Ok((scaled as i32 - 64).clamp(-64, 63) as i8)
}

pub fn decode_mcu_vpot_delta(cc_value: u8) -> Result<i8, SurfaceError> {
    if cc_value > MAX_MIDI_DATA_BYTE {
        return Err(SurfaceError::InvalidMidiDataByte { byte: cc_value });
    }
    let ccw = (cc_value & 0x40) != 0;
    let magnitude = (cc_value & 0x3F) as i8;
    if magnitude == 0 {
        return Ok(0);
    }
    if ccw { Ok(-magnitude) } else { Ok(magnitude) }
}

pub fn apply_vpot_acceleration(raw_delta: i8, profile: VpotAccelProfile) -> i16 {
    let sign = if raw_delta < 0 { -1i16 } else { 1i16 };
    let mag = (raw_delta as i16).abs();
    if mag == 0 {
        return 0;
    }
    let scaled = match profile {
        VpotAccelProfile::Linear => mag,
        VpotAccelProfile::Medium => match mag {
            1 => 1,
            2..=3 => mag * 2,
            4..=7 => mag * 3,
            _ => mag * 4,
        },
        VpotAccelProfile::Aggressive => match mag {
            1 => 1,
            2 => 3,
            3..=5 => mag * 4,
            _ => mag * 6,
        },
    };
    sign * scaled
}

pub fn encode_mcu_vpot_ring(
    channel: u8,
    mode: VpotRingMode,
    position: u8,
    center_led: bool,
) -> Result<[u8; 3], SurfaceError> {
    if channel >= 8 {
        return Err(SurfaceError::InvalidVpotChannel { channel });
    }
    if position > 11 {
        return Err(SurfaceError::InvalidVpotPosition { position });
    }
    let center_bit = if center_led { 0x40 } else { 0x00 };
    let value = center_bit | mode.mode_bits() | (position & 0x0F);
    Ok([0xB0, 0x30 + channel, value])
}

pub fn encode_mcu_channel_meter(channel: u8, level: u8) -> Result<[u8; 2], SurfaceError> {
    if channel >= 8 {
        return Err(SurfaceError::InvalidMeterChannel { channel });
    }
    if level > 12 {
        return Err(SurfaceError::InvalidMeterLevel { level });
    }
    Ok([0xD0, (channel << 4) | level])
}

pub fn encode_mcu_meter_clip(channel: u8, set_clip: bool) -> Result<[u8; 2], SurfaceError> {
    if channel >= 8 {
        return Err(SurfaceError::InvalidMeterChannel { channel });
    }
    let code = if set_clip { 0x0E } else { 0x0F };
    Ok([0xD0, (channel << 4) | code])
}

fn is_vowel(ch: char) -> bool {
    matches!(
        ch,
        'a' | 'e' | 'i' | 'o' | 'u' | 'A' | 'E' | 'I' | 'O' | 'U'
    )
}

pub fn abbreviate_strip_label(input: &str, max_len: usize) -> String {
    if max_len == 0 {
        return String::new();
    }
    let cleaned: String = input
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.len() <= max_len {
        return trimmed.to_string();
    }

    let mut trailing_digits = String::new();
    let mut rev_chars: Vec<char> = trimmed.chars().collect();
    while let Some(&last) = rev_chars.last() {
        if last.is_ascii_digit() {
            trailing_digits.push(last);
            rev_chars.pop();
        } else {
            break;
        }
    }
    let suffix: String = trailing_digits.chars().rev().collect();
    let stem: String = rev_chars.into_iter().collect();

    let suffix_budget = if suffix.len() < max_len {
        suffix.len()
    } else {
        return suffix[suffix.len() - max_len..].to_string();
    };
    let stem_budget = max_len - suffix_budget;

    let words: Vec<&str> = stem
        .split(|c: char| c.is_ascii_whitespace() || c == '_' || c == '-' || c == '.')
        .filter(|w| !w.is_empty())
        .collect();

    let mut compact = String::new();
    for word in &words {
        for (idx, ch) in word.chars().enumerate() {
            if idx == 0 || !is_vowel(ch) {
                compact.push(ch);
            }
        }
    }

    if compact.is_empty() {
        compact = stem.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    }

    let mut result = String::new();
    for ch in compact.chars().take(stem_budget) {
        result.push(ch);
    }
    result.push_str(&suffix);
    result
}

pub fn disambiguate_strip_labels(raw_names: &[String], max_len: usize) -> Vec<String> {
    let mut base: Vec<String> = raw_names
        .iter()
        .map(|n| abbreviate_strip_label(n, max_len))
        .collect();
    if max_len == 0 {
        return base;
    }

    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, label) in base.iter().enumerate() {
        if !label.is_empty() {
            groups.entry(label.clone()).or_default().push(idx);
        }
    }

    let mut used: BTreeSet<String> = base.iter().cloned().collect();
    for (label, indices) in groups {
        if indices.len() <= 1 {
            continue;
        }
        for (ordinal, &slot_idx) in indices.iter().enumerate() {
            let mut tag_num = ordinal + 1;
            loop {
                let tag = tag_num.to_string();
                let candidate = if tag.len() >= max_len {
                    tag[tag.len() - max_len..].to_string()
                } else {
                    let prefix_len = max_len - tag.len();
                    let prefix: String = label.chars().take(prefix_len).collect();
                    format!("{}{}", prefix, tag)
                };
                if !used.contains(&candidate) || ordinal == 0 && candidate == label {
                    used.insert(candidate.clone());
                    base[slot_idx] = candidate;
                    break;
                }
                tag_num += 1;
            }
        }
    }
    base
}

pub fn format_gain_db_label(db: f64, max_len: usize) -> String {
    if max_len == 0 {
        return String::new();
    }
    if db <= FADER_MIN_DB + 0.05 {
        return if max_len >= 4 {
            "-inf".to_string()
        } else {
            "-oo".chars().take(max_len).collect()
        };
    }
    let full = if db > 0.04 {
        format!("+{:.1}dB", db)
    } else if db < -0.04 {
        format!("{:.1}dB", db)
    } else {
        "0.0dB".to_string()
    };
    if full.len() <= max_len {
        return full;
    }
    let rounded = if db > 0.4 {
        format!("+{:.0}dB", db)
    } else if db < -0.4 {
        format!("{:.0}dB", db)
    } else {
        "0dB".to_string()
    };
    if rounded.len() <= max_len {
        return rounded;
    }
    let short_num = if db > 0.4 {
        format!("+{:.0}", db)
    } else if db < -0.4 {
        format!("{:.0}", db)
    } else {
        "0.0".to_string()
    };
    short_num.chars().take(max_len).collect()
}

pub fn format_pan_label(pan: i8) -> String {
    let clamped = pan.clamp(-64, 63);
    if clamped == 0 {
        "C".to_string()
    } else if clamped < 0 {
        format!("L{}", clamped.unsigned_abs())
    } else {
        format!("R{}", clamped)
    }
}

fn pad_ascii_cell(text: &str, width: usize) -> Vec<u8> {
    let mut out = vec![b' '; width];
    for (idx, b) in text.bytes().take(width).enumerate() {
        out[idx] = if (0x20..=0x7E).contains(&b) { b } else { b' ' };
    }
    out
}

#[derive(Debug, Clone)]
pub struct HuiFaderAssembler {
    pending_msb: BTreeMap<u8, (u8, u64)>,
    timeout_ms: u64,
    dropped_half_packets: u64,
}

impl HuiFaderAssembler {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            pending_msb: BTreeMap::new(),
            timeout_ms,
            dropped_half_packets: 0,
        }
    }

    pub fn feed_cc(
        &mut self,
        cc: u8,
        value: u8,
        now_ms: u64,
    ) -> Result<Option<(u8, u16)>, SurfaceError> {
        if value > MAX_MIDI_DATA_BYTE {
            return Err(SurfaceError::InvalidMidiDataByte { byte: value });
        }
        if cc < HUI_CHANNELS_PER_UNIT as u8 {
            if self.pending_msb.insert(cc, (value, now_ms)).is_some() {
                self.dropped_half_packets += 1;
            }
            return Ok(None);
        }
        if (0x20..0x28).contains(&cc) {
            let channel = cc - 0x20;
            if let Some((msb, ts)) = self.pending_msb.remove(&channel) {
                if now_ms.saturating_sub(ts) <= self.timeout_ms {
                    let combined = ((msb as u16) << 7) | (value as u16);
                    return Ok(Some((channel, combined)));
                }
                self.dropped_half_packets += 1;
                return Ok(None);
            }
            self.dropped_half_packets += 1;
            return Ok(None);
        }
        Err(SurfaceError::InvalidHuiZone { zone: cc })
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped_half_packets
    }
}

#[derive(Debug, Clone)]
struct SlotMotorState {
    touch_phase: TouchPhase,
    last_sent_raw: Option<u16>,
    pending_daw_raw: Option<u16>,
    last_vpot_byte: Option<u8>,
}

impl SlotMotorState {
    fn new() -> Self {
        Self {
            touch_phase: TouchPhase::Idle,
            last_sent_raw: None,
            pending_daw_raw: None,
            last_vpot_byte: None,
        }
    }
}

#[derive(Debug, Clone)]
struct ChannelMeterState {
    current_level: f64,
    last_emitted_level: u8,
    clipped: bool,
    last_update_ms: u64,
    last_emit_ms: Option<u64>,
}

impl ChannelMeterState {
    fn new() -> Self {
        Self {
            current_level: 0.0,
            last_emitted_level: 0,
            clipped: false,
            last_update_ms: 0,
            last_emit_ms: None,
        }
    }
}

#[derive(Debug, Clone)]
struct UnitRuntimeState {
    config: SurfaceUnitConfig,
    mcu_lcd_sent: [u8; MCU_SCRIBBLE_TOTAL],
    mcu_lcd_initialized: bool,
    hui_labels_sent: [[u8; HUI_STRIP_WIDTH]; HUI_CHANNELS_PER_UNIT],
    hui_labels_initialized: [bool; HUI_CHANNELS_PER_UNIT],
    hui_assembler: HuiFaderAssembler,
    hui_selected_zone: Option<u8>,
    meters: Vec<ChannelMeterState>,
    timecode_sent: [u8; TIMECODE_DIGITS],
    timecode_initialized: bool,
}

impl UnitRuntimeState {
    fn new(config: SurfaceUnitConfig, hui_timeout_ms: u64) -> Self {
        let meter_count = config.channel_count;
        Self {
            config,
            mcu_lcd_sent: [b' '; MCU_SCRIBBLE_TOTAL],
            mcu_lcd_initialized: false,
            hui_labels_sent: [[b' '; HUI_STRIP_WIDTH]; HUI_CHANNELS_PER_UNIT],
            hui_labels_initialized: [false; HUI_CHANNELS_PER_UNIT],
            hui_assembler: HuiFaderAssembler::new(hui_timeout_ms),
            hui_selected_zone: None,
            meters: vec![ChannelMeterState::new(); meter_count],
            timecode_sent: [0; TIMECODE_DIGITS],
            timecode_initialized: false,
        }
    }
}

pub struct SurfaceEngine {
    config: SurfaceConfig,
    units: Vec<UnitRuntimeState>,
    tracks: BTreeMap<u32, TrackState>,
    track_order: Vec<u32>,
    pinned_slots: BTreeMap<usize, u32>,
    bank_offset: usize,
    flip_enabled: bool,
    slot_states: Vec<SlotMotorState>,
    master_fader_raw: u16,
    master_touch_state: SlotMotorState,
    timecode_display: String,
    pending_frames: Vec<MidiFrame>,
    audit: SurfaceAuditCounters,
}

impl SurfaceEngine {
    pub fn new(config: SurfaceConfig) -> Result<Self, SurfaceError> {
        config.validate()?;
        let total_slots = config.total_slots();
        let units = config
            .units
            .iter()
            .cloned()
            .map(|u| UnitRuntimeState::new(u, config.hui_half_packet_timeout_ms))
            .collect();
        let master_fader_raw = config.fader_unity_raw;
        Ok(Self {
            config,
            units,
            tracks: BTreeMap::new(),
            track_order: Vec::new(),
            pinned_slots: BTreeMap::new(),
            bank_offset: 0,
            flip_enabled: false,
            slot_states: vec![SlotMotorState::new(); total_slots],
            master_fader_raw,
            master_touch_state: SlotMotorState::new(),
            timecode_display: "0000000000".to_string(),
            pending_frames: Vec::new(),
            audit: SurfaceAuditCounters::default(),
        })
    }

    pub fn config(&self) -> &SurfaceConfig {
        &self.config
    }

    pub fn add_track(&mut self, track: TrackState) -> Result<(), SurfaceError> {
        if track.volume_raw > MAX_FADER_RAW {
            return Err(SurfaceError::InvalidFaderRawValue {
                value: track.volume_raw,
            });
        }
        if self.tracks.contains_key(&track.track_id) {
            return Err(SurfaceError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        let id = track.track_id;
        self.tracks.insert(id, track);
        self.track_order.push(id);
        Ok(())
    }

    pub fn pin_track_to_slot(&mut self, slot: usize, track_id: u32) -> Result<(), SurfaceError> {
        let total_slots = self.config.total_slots();
        if slot >= total_slots {
            return Err(SurfaceError::InvalidSlotIndex { slot, total_slots });
        }
        if !self.tracks.contains_key(&track_id) {
            return Err(SurfaceError::InvalidTrackId { track_id });
        }
        if let Some(&existing) = self.pinned_slots.get(&slot) {
            if existing != track_id {
                return Err(SurfaceError::PinSlotConflict {
                    slot,
                    existing_track: existing,
                });
            }
        }
        let old_slot = self
            .pinned_slots
            .iter()
            .find_map(|(&s, &tid)| if tid == track_id { Some(s) } else { None });
        if let Some(prev) = old_slot {
            self.pinned_slots.remove(&prev);
        }
        self.pinned_slots.insert(slot, track_id);
        self.clamp_bank_offset();
        Ok(())
    }

    pub fn unpin_slot(&mut self, slot: usize) -> Result<Option<u32>, SurfaceError> {
        let total_slots = self.config.total_slots();
        if slot >= total_slots {
            return Err(SurfaceError::InvalidSlotIndex { slot, total_slots });
        }
        let removed = self.pinned_slots.remove(&slot);
        self.clamp_bank_offset();
        Ok(removed)
    }

    pub fn set_flip_mode(&mut self, enabled: bool, now_ms: u64) -> Result<(), SurfaceError> {
        if self.flip_enabled != enabled {
            self.flip_enabled = enabled;
            self.sync_all_slots(now_ms)?;
        }
        Ok(())
    }

    pub fn is_flip_enabled(&self) -> bool {
        self.flip_enabled
    }

    pub fn bank_offset(&self) -> usize {
        self.bank_offset
    }

    pub fn shift_bank(
        &mut self,
        mode: BankStepMode,
        delta: isize,
        now_ms: u64,
    ) -> Result<usize, SurfaceError> {
        let step = match mode {
            BankStepMode::Bank => self.config.bank_step_size as isize,
            BankStepMode::Channel => 1,
        };
        let target = (self.bank_offset as isize) + delta * step;
        let max_offset = self.max_bank_offset();
        self.bank_offset = target.clamp(0, max_offset as isize) as usize;
        self.sync_all_slots(now_ms)?;
        Ok(self.bank_offset)
    }

    fn unpinned_track_ids(&self) -> Vec<u32> {
        let pinned_set: BTreeSet<u32> = self.pinned_slots.values().copied().collect();
        self.track_order
            .iter()
            .copied()
            .filter(|id| !pinned_set.contains(id))
            .collect()
    }

    fn unpinned_slot_count(&self) -> usize {
        self.config
            .total_slots()
            .saturating_sub(self.pinned_slots.len())
    }

    fn max_bank_offset(&self) -> usize {
        let unpinned_tracks = self.unpinned_track_ids().len();
        let unpinned_slots = self.unpinned_slot_count();
        unpinned_tracks.saturating_sub(unpinned_slots)
    }

    fn clamp_bank_offset(&mut self) {
        let max_offset = self.max_bank_offset();
        if self.bank_offset > max_offset {
            self.bank_offset = max_offset;
        }
    }

    fn resolve_slot_track_map(&self) -> Vec<Option<u32>> {
        let total_slots = self.config.total_slots();
        let unpinned_tracks = self.unpinned_track_ids();
        let mut unpinned_cursor = self.bank_offset;
        let mut mapping = Vec::with_capacity(total_slots);
        for slot in 0..total_slots {
            if let Some(&pinned_tid) = self.pinned_slots.get(&slot) {
                mapping.push(Some(pinned_tid));
            } else if unpinned_cursor < unpinned_tracks.len() {
                mapping.push(Some(unpinned_tracks[unpinned_cursor]));
                unpinned_cursor += 1;
            } else {
                mapping.push(None);
            }
        }
        mapping
    }

    fn global_slot_to_unit_channel(&self, global_slot: usize) -> Option<(usize, u8, u8)> {
        let mut offset = 0usize;
        for (unit_idx, unit) in self.units.iter().enumerate() {
            let count = unit.config.channel_count;
            if global_slot < offset + count {
                return Some((unit_idx, unit.config.unit_id, (global_slot - offset) as u8));
            }
            offset += count;
        }
        None
    }

    fn unit_channel_to_global_slot(
        &self,
        unit_id: u8,
        local_channel: u8,
    ) -> Result<usize, SurfaceError> {
        let mut offset = 0usize;
        for unit in &self.units {
            if unit.config.unit_id == unit_id {
                let ch = local_channel as usize;
                if ch >= unit.config.channel_count {
                    return Err(SurfaceError::InvalidSlotIndex {
                        slot: ch,
                        total_slots: unit.config.channel_count,
                    });
                }
                return Ok(offset + ch);
            }
            offset += unit.config.channel_count;
        }
        Err(SurfaceError::UnknownUnitId { unit_id })
    }

    pub fn find_track_slot(&self, track_id: u32) -> Option<(u8, u8, usize)> {
        let mapping = self.resolve_slot_track_map();
        for (slot, maybe_tid) in mapping.into_iter().enumerate() {
            if maybe_tid == Some(track_id) {
                if let Some((_, unit_id, local_ch)) = self.global_slot_to_unit_channel(slot) {
                    return Some((unit_id, local_ch, slot));
                }
            }
        }
        None
    }

    fn desired_fader_raw_for_track(&self, track: &TrackState) -> u16 {
        if self.flip_enabled {
            pan_to_fader_raw(track.pan)
        } else {
            track.volume_raw
        }
    }

    fn desired_vpot_position_for_track(&self, track: &TrackState) -> (VpotRingMode, u8, bool) {
        if self.flip_enabled {
            let pos = (((track.volume_raw as u32) * 11 + (MAX_FADER_RAW as u32 / 2))
                / (MAX_FADER_RAW as u32)) as u8;
            let at_unity = track.volume_raw.abs_diff(self.config.fader_unity_raw) <= 64;
            (VpotRingMode::Wrap, pos.min(11), at_unity)
        } else {
            let pos = ((((track.pan as i32) + 64) * 10 + 63) / 127 + 1).clamp(1, 11) as u8;
            (track.vpot_mode, pos, track.pan == 0 && track.center_led)
        }
    }

    pub fn set_track_volume(
        &mut self,
        track_id: u32,
        volume_raw: u16,
        now_ms: u64,
    ) -> Result<(), SurfaceError> {
        if volume_raw > MAX_FADER_RAW {
            return Err(SurfaceError::InvalidFaderRawValue { value: volume_raw });
        }
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(SurfaceError::InvalidTrackId { track_id });
        };
        track.volume_raw = volume_raw;
        if let Some((_, _, slot)) = self.find_track_slot(track_id) {
            self.sync_single_slot(slot, now_ms)?;
            self.refresh_scribble_for_slot_unit(slot)?;
        }
        Ok(())
    }

    pub fn set_track_pan(
        &mut self,
        track_id: u32,
        pan: i8,
        now_ms: u64,
    ) -> Result<(), SurfaceError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(SurfaceError::InvalidTrackId { track_id });
        };
        track.pan = pan.clamp(-64, 63);
        if let Some((_, _, slot)) = self.find_track_slot(track_id) {
            self.sync_single_slot(slot, now_ms)?;
            self.refresh_scribble_for_slot_unit(slot)?;
        }
        Ok(())
    }

    pub fn set_master_volume(&mut self, volume_raw: u16, now_ms: u64) -> Result<(), SurfaceError> {
        if volume_raw > MAX_FADER_RAW {
            return Err(SurfaceError::InvalidFaderRawValue { value: volume_raw });
        }
        self.master_fader_raw = volume_raw;
        let master_unit = self
            .units
            .iter()
            .find(|u| u.config.has_master_fader)
            .map(|u| u.config.unit_id);
        if let Some(unit_id) = master_unit {
            self.try_emit_master_motor(unit_id, volume_raw, now_ms)?;
        }
        Ok(())
    }

    pub fn handle_touch_event(
        &mut self,
        unit_id: u8,
        local_channel: u8,
        touched: bool,
        now_ms: u64,
    ) -> Result<(), SurfaceError> {
        if local_channel == 8 {
            let has_master = self
                .units
                .iter()
                .any(|u| u.config.unit_id == unit_id && u.config.has_master_fader);
            if !has_master {
                return Err(SurfaceError::UnknownUnitId { unit_id });
            }
            if touched {
                self.master_touch_state.touch_phase = TouchPhase::Touched;
            } else {
                self.master_touch_state.touch_phase = TouchPhase::Cooldown { release_ms: now_ms };
            }
            return Ok(());
        }
        let slot = self.unit_channel_to_global_slot(unit_id, local_channel)?;
        if touched {
            self.slot_states[slot].touch_phase = TouchPhase::Touched;
        } else {
            self.slot_states[slot].touch_phase = TouchPhase::Cooldown { release_ms: now_ms };
        }
        Ok(())
    }

    pub fn handle_mcu_touch_note(
        &mut self,
        unit_id: u8,
        bytes: [u8; 3],
        now_ms: u64,
    ) -> Result<(), SurfaceError> {
        if bytes[0] != 0x90 {
            return Err(SurfaceError::InvalidMidiStatus { status: bytes[0] });
        }
        if bytes[1] < 0x68 || bytes[1] > 0x70 {
            return Err(SurfaceError::InvalidHuiZone { zone: bytes[1] });
        }
        if bytes[2] > MAX_MIDI_DATA_BYTE {
            return Err(SurfaceError::InvalidMidiDataByte { byte: bytes[2] });
        }
        let local_ch = bytes[1] - 0x68;
        let touched = bytes[2] >= 0x40;
        self.handle_touch_event(unit_id, local_ch, touched, now_ms)
    }

    pub fn handle_hui_cc_input(
        &mut self,
        unit_id: u8,
        bytes: [u8; 3],
        now_ms: u64,
    ) -> Result<Option<(u8, u16)>, SurfaceError> {
        if bytes[0] != 0xB0 {
            return Err(SurfaceError::InvalidMidiStatus { status: bytes[0] });
        }
        if bytes[1] > MAX_MIDI_DATA_BYTE {
            return Err(SurfaceError::InvalidMidiDataByte { byte: bytes[1] });
        }
        if bytes[2] > MAX_MIDI_DATA_BYTE {
            return Err(SurfaceError::InvalidMidiDataByte { byte: bytes[2] });
        }
        let Some(unit_idx) = self.units.iter().position(|u| u.config.unit_id == unit_id) else {
            return Err(SurfaceError::UnknownUnitId { unit_id });
        };

        if bytes[1] == 0x0F {
            if bytes[2] < HUI_CHANNELS_PER_UNIT as u8 {
                self.units[unit_idx].hui_selected_zone = Some(bytes[2]);
                return Ok(None);
            }
            return Err(SurfaceError::InvalidHuiZone { zone: bytes[2] });
        }
        if bytes[1] == 0x2F {
            if let Some(zone) = self.units[unit_idx].hui_selected_zone {
                let port = bytes[2] & 0x0F;
                let state_on = (bytes[2] & 0x40) != 0;
                if port == 0x00 {
                    self.handle_touch_event(unit_id, zone, state_on, now_ms)?;
                }
            }
            return Ok(None);
        }

        let before_drops = self.units[unit_idx].hui_assembler.dropped_count();
        let assembled = self.units[unit_idx]
            .hui_assembler
            .feed_cc(bytes[1], bytes[2], now_ms)?;
        let after_drops = self.units[unit_idx].hui_assembler.dropped_count();
        self.audit.hui_half_packets_dropped += after_drops.saturating_sub(before_drops);

        if let Some((local_ch, raw_14bit)) = assembled {
            self.apply_hardware_fader_move(unit_id, local_ch, raw_14bit, now_ms)?;
            return Ok(Some((local_ch, raw_14bit)));
        }
        Ok(None)
    }

    pub fn handle_mcu_pitchbend_input(
        &mut self,
        unit_id: u8,
        bytes: [u8; 3],
        now_ms: u64,
    ) -> Result<(u8, u16), SurfaceError> {
        let (local_ch, raw_14bit) = decode_mcu_pitchbend(bytes)?;
        self.apply_hardware_fader_move(unit_id, local_ch, raw_14bit, now_ms)?;
        Ok((local_ch, raw_14bit))
    }

    fn apply_hardware_fader_move(
        &mut self,
        unit_id: u8,
        local_ch: u8,
        raw_14bit: u16,
        _now_ms: u64,
    ) -> Result<(), SurfaceError> {
        if local_ch == 8 {
            self.master_fader_raw = raw_14bit;
            self.master_touch_state.last_sent_raw = Some(raw_14bit);
            return Ok(());
        }
        let slot = self.unit_channel_to_global_slot(unit_id, local_ch)?;
        self.slot_states[slot].last_sent_raw = Some(raw_14bit);
        let mapping = self.resolve_slot_track_map();
        if let Some(track_id) = mapping[slot] {
            if let Some(track) = self.tracks.get_mut(&track_id) {
                if self.flip_enabled {
                    track.pan = fader_raw_to_pan(raw_14bit)?;
                } else {
                    track.volume_raw = raw_14bit;
                }
            }
            self.refresh_scribble_for_slot_unit(slot)?;
        }
        Ok(())
    }

    pub fn handle_vpot_input(
        &mut self,
        unit_id: u8,
        local_channel: u8,
        cc_value: u8,
        now_ms: u64,
    ) -> Result<i16, SurfaceError> {
        if local_channel >= 8 {
            return Err(SurfaceError::InvalidVpotChannel {
                channel: local_channel,
            });
        }
        let slot = self.unit_channel_to_global_slot(unit_id, local_channel)?;
        let raw_delta = decode_mcu_vpot_delta(cc_value)?;
        let scaled = apply_vpot_acceleration(raw_delta, self.config.vpot_accel);
        if scaled == 0 {
            return Ok(0);
        }
        let mapping = self.resolve_slot_track_map();
        if let Some(track_id) = mapping[slot] {
            if let Some(track) = self.tracks.get_mut(&track_id) {
                if self.flip_enabled {
                    let step_raw = (scaled as i32) * 128;
                    let next = (track.volume_raw as i32 + step_raw).clamp(0, MAX_FADER_RAW as i32);
                    track.volume_raw = next as u16;
                } else {
                    let next = (track.pan as i32 + scaled as i32).clamp(-64, 63);
                    track.pan = next as i8;
                }
            }
            self.sync_single_slot(slot, now_ms)?;
            self.refresh_scribble_for_slot_unit(slot)?;
        }
        Ok(scaled)
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<(), SurfaceError> {
        let cooldown = self.config.touch_cooldown_ms;
        let total_slots = self.slot_states.len();
        for slot in 0..total_slots {
            if let TouchPhase::Cooldown { release_ms } = self.slot_states[slot].touch_phase {
                if now_ms.saturating_sub(release_ms) >= cooldown {
                    self.slot_states[slot].touch_phase = TouchPhase::Idle;
                    if let Some(target) = self.slot_states[slot].pending_daw_raw.take() {
                        self.try_emit_slot_motor(slot, target, now_ms)?;
                    }
                }
            }
        }
        if let TouchPhase::Cooldown { release_ms } = self.master_touch_state.touch_phase {
            if now_ms.saturating_sub(release_ms) >= cooldown {
                self.master_touch_state.touch_phase = TouchPhase::Idle;
                if let Some(target) = self.master_touch_state.pending_daw_raw.take() {
                    let master_unit = self
                        .units
                        .iter()
                        .find(|u| u.config.has_master_fader)
                        .map(|u| u.config.unit_id);
                    if let Some(unit_id) = master_unit {
                        self.try_emit_master_motor(unit_id, target, now_ms)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn sync_all_slots(&mut self, now_ms: u64) -> Result<(), SurfaceError> {
        let total_slots = self.config.total_slots();
        for slot in 0..total_slots {
            self.sync_single_slot(slot, now_ms)?;
        }
        let unit_count = self.units.len();
        for unit_idx in 0..unit_count {
            self.refresh_scribble_for_unit(unit_idx)?;
        }
        Ok(())
    }

    fn sync_single_slot(&mut self, slot: usize, now_ms: u64) -> Result<(), SurfaceError> {
        let mapping = self.resolve_slot_track_map();
        let (target_raw, vpot_mode, vpot_pos, center_led) = match mapping[slot] {
            Some(tid) => {
                if let Some(track) = self.tracks.get(&tid) {
                    let raw = self.desired_fader_raw_for_track(track);
                    let (mode, pos, center) = self.desired_vpot_position_for_track(track);
                    (raw, mode, pos, center)
                } else {
                    (0, VpotRingMode::SingleDot, 0, false)
                }
            }
            None => (0, VpotRingMode::SingleDot, 0, false),
        };
        self.try_emit_slot_motor(slot, target_raw, now_ms)?;
        if let Some((_, unit_id, local_ch)) = self.global_slot_to_unit_channel(slot) {
            if local_ch < 8 && self.config.protocol == SurfaceProtocol::Mcu {
                let frame = encode_mcu_vpot_ring(local_ch, vpot_mode, vpot_pos, center_led)?;
                if self.slot_states[slot].last_vpot_byte != Some(frame[2]) {
                    self.slot_states[slot].last_vpot_byte = Some(frame[2]);
                    self.pending_frames.push(MidiFrame {
                        unit_id,
                        kind: MidiFrameKind::VpotLedRing,
                        bytes: frame.to_vec(),
                    });
                    self.audit.vpot_led_frames_emitted += 1;
                }
            }
        }
        Ok(())
    }

    fn try_emit_slot_motor(
        &mut self,
        slot: usize,
        target_raw: u16,
        now_ms: u64,
    ) -> Result<(), SurfaceError> {
        let cooldown = self.config.touch_cooldown_ms;
        let state = &mut self.slot_states[slot];
        match state.touch_phase {
            TouchPhase::Touched => {
                state.pending_daw_raw = Some(target_raw);
                self.audit.motor_frames_suppressed_touch += 1;
                return Ok(());
            }
            TouchPhase::Cooldown { release_ms } => {
                if now_ms.saturating_sub(release_ms) < cooldown {
                    state.pending_daw_raw = Some(target_raw);
                    self.audit.motor_frames_suppressed_touch += 1;
                    return Ok(());
                }
                state.touch_phase = TouchPhase::Idle;
            }
            TouchPhase::Idle => {}
        }

        if let Some(last) = state.last_sent_raw {
            if last.abs_diff(target_raw) < self.config.fader_deadband {
                self.audit.motor_frames_filtered_deadband += 1;
                return Ok(());
            }
        }
        state.last_sent_raw = Some(target_raw);
        state.pending_daw_raw = None;

        if let Some((_, unit_id, local_ch)) = self.global_slot_to_unit_channel(slot) {
            match self.config.protocol {
                SurfaceProtocol::Mcu => {
                    let bytes = encode_mcu_pitchbend(local_ch, target_raw)?;
                    self.pending_frames.push(MidiFrame {
                        unit_id,
                        kind: MidiFrameKind::FaderMotor,
                        bytes: bytes.to_vec(),
                    });
                    self.audit.motor_frames_emitted += 1;
                }
                SurfaceProtocol::Hui => {
                    let pair = encode_hui_fader(local_ch, target_raw)?;
                    for msg in pair {
                        self.pending_frames.push(MidiFrame {
                            unit_id,
                            kind: MidiFrameKind::FaderMotor,
                            bytes: msg.to_vec(),
                        });
                    }
                    self.audit.motor_frames_emitted += 2;
                }
            }
        }
        Ok(())
    }

    fn try_emit_master_motor(
        &mut self,
        unit_id: u8,
        target_raw: u16,
        now_ms: u64,
    ) -> Result<(), SurfaceError> {
        let cooldown = self.config.touch_cooldown_ms;
        match self.master_touch_state.touch_phase {
            TouchPhase::Touched => {
                self.master_touch_state.pending_daw_raw = Some(target_raw);
                self.audit.motor_frames_suppressed_touch += 1;
                return Ok(());
            }
            TouchPhase::Cooldown { release_ms } => {
                if now_ms.saturating_sub(release_ms) < cooldown {
                    self.master_touch_state.pending_daw_raw = Some(target_raw);
                    self.audit.motor_frames_suppressed_touch += 1;
                    return Ok(());
                }
                self.master_touch_state.touch_phase = TouchPhase::Idle;
            }
            TouchPhase::Idle => {}
        }

        if let Some(last) = self.master_touch_state.last_sent_raw {
            if last.abs_diff(target_raw) < self.config.fader_deadband {
                self.audit.motor_frames_filtered_deadband += 1;
                return Ok(());
            }
        }
        self.master_touch_state.last_sent_raw = Some(target_raw);
        self.master_touch_state.pending_daw_raw = None;
        let bytes = encode_mcu_pitchbend(8, target_raw)?;
        self.pending_frames.push(MidiFrame {
            unit_id,
            kind: MidiFrameKind::FaderMotor,
            bytes: bytes.to_vec(),
        });
        self.audit.motor_frames_emitted += 1;
        Ok(())
    }

    fn refresh_scribble_for_slot_unit(&mut self, slot: usize) -> Result<(), SurfaceError> {
        if let Some((unit_idx, _, _)) = self.global_slot_to_unit_channel(slot) {
            self.refresh_scribble_for_unit(unit_idx)?;
        }
        Ok(())
    }

    fn build_unit_labels(&self, unit_idx: usize) -> (Vec<String>, Vec<String>) {
        let mapping = self.resolve_slot_track_map();
        let slot_offset: usize = self.units[..unit_idx]
            .iter()
            .map(|u| u.config.channel_count)
            .sum();
        let count = self.units[unit_idx].config.channel_count;
        let strip_width = match self.config.protocol {
            SurfaceProtocol::Mcu => MCU_STRIP_WIDTH,
            SurfaceProtocol::Hui => HUI_STRIP_WIDTH,
        };

        let mut raw_names = Vec::with_capacity(count);
        let mut row1 = Vec::with_capacity(count);
        for local in 0..count {
            let global = slot_offset + local;
            match mapping.get(global).copied().flatten() {
                Some(tid) => {
                    if let Some(track) = self.tracks.get(&tid) {
                        raw_names.push(track.name.clone());
                        let val_text = if self.flip_enabled {
                            format_pan_label(track.pan)
                        } else {
                            let db = match fader_raw_to_db(
                                track.volume_raw,
                                self.config.fader_unity_raw,
                            ) {
                                Ok(v) => v,
                                Err(_) => FADER_MIN_DB,
                            };
                            format_gain_db_label(db, strip_width)
                        };
                        row1.push(val_text);
                    } else {
                        raw_names.push(String::new());
                        row1.push(String::new());
                    }
                }
                None => {
                    raw_names.push(String::new());
                    row1.push(String::new());
                }
            }
        }
        let row0 = disambiguate_strip_labels(&raw_names, strip_width);
        (row0, row1)
    }

    fn refresh_scribble_for_unit(&mut self, unit_idx: usize) -> Result<(), SurfaceError> {
        let (row0, row1) = self.build_unit_labels(unit_idx);
        let unit_id = self.units[unit_idx].config.unit_id;
        let device_id = self.units[unit_idx].config.sysex_device_id;

        match self.config.protocol {
            SurfaceProtocol::Mcu => {
                let mut target = [b' '; MCU_SCRIBBLE_TOTAL];
                let cols = row0.len().min(8);
                for ch in 0..cols {
                    let cell0 = pad_ascii_cell(&row0[ch], MCU_STRIP_WIDTH);
                    let cell1 = pad_ascii_cell(&row1[ch], MCU_STRIP_WIDTH);
                    let start0 = ch * MCU_STRIP_WIDTH;
                    let start1 = MCU_SCRIBBLE_COLS + ch * MCU_STRIP_WIDTH;
                    target[start0..start0 + MCU_STRIP_WIDTH].copy_from_slice(&cell0);
                    target[start1..start1 + MCU_STRIP_WIDTH].copy_from_slice(&cell1);
                }

                let initialized = self.units[unit_idx].mcu_lcd_initialized;
                let prev = self.units[unit_idx].mcu_lcd_sent;
                let mut spans: Vec<(usize, usize)> = Vec::new();
                let mut idx = 0usize;
                while idx < MCU_SCRIBBLE_TOTAL {
                    let dirty = !initialized || target[idx] != prev[idx];
                    if dirty {
                        let start = idx;
                        let mut end = idx + 1;
                        let mut gap = 0usize;
                        let mut scan = end;
                        while scan < MCU_SCRIBBLE_TOTAL {
                            let scan_dirty = !initialized || target[scan] != prev[scan];
                            if scan_dirty {
                                end = scan + 1;
                                gap = 0;
                            } else {
                                gap += 1;
                                if gap > MCU_SYSEX_GAP_MERGE_LIMIT {
                                    break;
                                }
                            }
                            scan += 1;
                        }
                        spans.push((start, end));
                        idx = end;
                    } else {
                        idx += 1;
                    }
                }

                for (start, end) in spans {
                    let mut frame = Vec::with_capacity(8 + (end - start));
                    frame.extend_from_slice(&[
                        0xF0,
                        0x00,
                        0x00,
                        0x66,
                        device_id,
                        0x12,
                        start as u8,
                    ]);
                    frame.extend_from_slice(&target[start..end]);
                    frame.push(0xF7);
                    self.audit.sysex_frames_emitted += 1;
                    self.audit.sysex_payload_bytes += (end - start) as u64;
                    self.pending_frames.push(MidiFrame {
                        unit_id,
                        kind: MidiFrameKind::ScribbleSysEx,
                        bytes: frame,
                    });
                }

                self.units[unit_idx].mcu_lcd_sent = target;
                self.units[unit_idx].mcu_lcd_initialized = true;
            }
            SurfaceProtocol::Hui => {
                let cols = row0.len().min(HUI_CHANNELS_PER_UNIT);
                for ch in 0..cols {
                    let cell_vec = pad_ascii_cell(&row0[ch], HUI_STRIP_WIDTH);
                    let mut cell = [b' '; HUI_STRIP_WIDTH];
                    cell.copy_from_slice(&cell_vec);
                    if !self.units[unit_idx].hui_labels_initialized[ch]
                        || self.units[unit_idx].hui_labels_sent[ch] != cell
                    {
                        let mut frame = Vec::with_capacity(13);
                        frame.extend_from_slice(&[
                            0xF0, 0x00, 0x00, 0x66, device_id, 0x00, 0x10, ch as u8,
                        ]);
                        frame.extend_from_slice(&cell);
                        frame.push(0xF7);
                        self.units[unit_idx].hui_labels_sent[ch] = cell;
                        self.units[unit_idx].hui_labels_initialized[ch] = true;
                        self.audit.sysex_frames_emitted += 1;
                        self.audit.sysex_payload_bytes += HUI_STRIP_WIDTH as u64;
                        self.pending_frames.push(MidiFrame {
                            unit_id,
                            kind: MidiFrameKind::ScribbleSysEx,
                            bytes: frame,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn update_channel_meter(
        &mut self,
        unit_id: u8,
        local_channel: u8,
        peak_level: u8,
        clipped: bool,
        now_ms: u64,
    ) -> Result<bool, SurfaceError> {
        if local_channel >= 8 {
            return Err(SurfaceError::InvalidMeterChannel {
                channel: local_channel,
            });
        }
        if peak_level > 12 {
            return Err(SurfaceError::InvalidMeterLevel { level: peak_level });
        }
        let Some(unit_idx) = self.units.iter().position(|u| u.config.unit_id == unit_id) else {
            return Err(SurfaceError::UnknownUnitId { unit_id });
        };
        let ch_idx = local_channel as usize;
        if ch_idx >= self.units[unit_idx].meters.len() {
            return Err(SurfaceError::InvalidMeterChannel {
                channel: local_channel,
            });
        }

        let decay_rate = self.config.meter_decay_steps_per_sec.max(0.0);
        let min_interval = self.config.meter_min_interval_ms;
        let meter = &mut self.units[unit_idx].meters[ch_idx];

        let elapsed_sec = now_ms.saturating_sub(meter.last_update_ms) as f64 / 1000.0;
        let decayed = (meter.current_level - decay_rate * elapsed_sec).max(0.0);
        let next_level = decayed.max(peak_level as f64).min(12.0);
        meter.current_level = next_level;
        meter.last_update_ms = now_ms;

        let quantized = next_level.round() as u8;
        let clip_rising = clipped && !meter.clipped;
        if clipped {
            meter.clipped = true;
        }

        let throttled = match meter.last_emit_ms {
            Some(last_ms) => now_ms.saturating_sub(last_ms) < min_interval,
            None => false,
        };

        let mut emitted = false;
        if clip_rising {
            let clip_msg = encode_mcu_meter_clip(local_channel, true)?;
            self.pending_frames.push(MidiFrame {
                unit_id,
                kind: MidiFrameKind::ChannelMeter,
                bytes: clip_msg.to_vec(),
            });
            self.audit.meter_frames_emitted += 1;
            emitted = true;
        }

        if quantized != meter.last_emitted_level || meter.last_emit_ms.is_none() {
            if throttled && !clip_rising {
                self.audit.meter_frames_throttled += 1;
                return Ok(emitted);
            }
            let level_msg = encode_mcu_channel_meter(local_channel, quantized)?;
            self.pending_frames.push(MidiFrame {
                unit_id,
                kind: MidiFrameKind::ChannelMeter,
                bytes: level_msg.to_vec(),
            });
            meter.last_emitted_level = quantized;
            meter.last_emit_ms = Some(now_ms);
            self.audit.meter_frames_emitted += 1;
            emitted = true;
        } else if throttled {
            self.audit.meter_frames_throttled += 1;
        }

        Ok(emitted)
    }

    pub fn clear_channel_meter_clip(
        &mut self,
        unit_id: u8,
        local_channel: u8,
    ) -> Result<(), SurfaceError> {
        if local_channel >= 8 {
            return Err(SurfaceError::InvalidMeterChannel {
                channel: local_channel,
            });
        }
        let Some(unit_idx) = self.units.iter().position(|u| u.config.unit_id == unit_id) else {
            return Err(SurfaceError::UnknownUnitId { unit_id });
        };
        let ch_idx = local_channel as usize;
        if ch_idx >= self.units[unit_idx].meters.len() {
            return Err(SurfaceError::InvalidMeterChannel {
                channel: local_channel,
            });
        }
        self.units[unit_idx].meters[ch_idx].clipped = false;
        let clear_msg = encode_mcu_meter_clip(local_channel, false)?;
        self.pending_frames.push(MidiFrame {
            unit_id,
            kind: MidiFrameKind::ChannelMeter,
            bytes: clear_msg.to_vec(),
        });
        self.audit.meter_frames_emitted += 1;
        Ok(())
    }

    pub fn set_timecode_display(&mut self, unit_id: u8, text: &str) -> Result<(), SurfaceError> {
        let Some(unit_idx) = self.units.iter().position(|u| u.config.unit_id == unit_id) else {
            return Err(SurfaceError::UnknownUnitId { unit_id });
        };

        let mut cells: Vec<u8> = Vec::new();
        for ch in text.chars() {
            if ch == '.' || ch == ':' {
                if let Some(last) = cells.last_mut() {
                    *last |= 0x40;
                    continue;
                }
                return Err(SurfaceError::InvalidTimecodeChar { ch });
            }
            let code = match ch {
                '0'..='9' => 0x30 + (ch as u8 - b'0'),
                ' ' => 0x20,
                '-' => 0x2D,
                _ => return Err(SurfaceError::InvalidTimecodeChar { ch }),
            };
            cells.push(code);
        }

        if cells.is_empty() || cells.len() > TIMECODE_DIGITS {
            return Err(SurfaceError::InvalidTimecodeLength {
                actual: cells.len(),
            });
        }

        let mut padded = [0x20u8; TIMECODE_DIGITS];
        let start = TIMECODE_DIGITS - cells.len();
        padded[start..].copy_from_slice(&cells);

        let initialized = self.units[unit_idx].timecode_initialized;
        for (pos, &byte_val) in padded.iter().enumerate() {
            if !initialized || self.units[unit_idx].timecode_sent[pos] != byte_val {
                let cc = 0x49 - (pos as u8);
                self.pending_frames.push(MidiFrame {
                    unit_id,
                    kind: MidiFrameKind::TimecodeDisplay,
                    bytes: vec![0xB0, cc, byte_val],
                });
                self.units[unit_idx].timecode_sent[pos] = byte_val;
                self.audit.timecode_frames_emitted += 1;
            }
        }
        self.units[unit_idx].timecode_initialized = true;
        self.timecode_display = text.to_string();
        Ok(())
    }

    pub fn pending_frame_count(&self) -> usize {
        self.pending_frames.len()
    }

    pub fn drain_pending_frames(&mut self) -> Vec<MidiFrame> {
        std::mem::take(&mut self.pending_frames)
    }

    pub fn snapshot(&self, now_ms: u64) -> SurfaceSnapshot {
        let mapping = self.resolve_slot_track_map();
        let mut slots = Vec::with_capacity(self.config.total_slots());
        let mut global_slot = 0usize;
        for (unit_idx, unit) in self.units.iter().enumerate() {
            let (row0, row1) = self.build_unit_labels(unit_idx);
            for local in 0..unit.config.channel_count {
                let maybe_tid = mapping[global_slot];
                let is_pinned = self.pinned_slots.contains_key(&global_slot);
                let (track_name, fader_raw, pan, vpot_mode, vpot_position) = match maybe_tid {
                    Some(tid) => match self.tracks.get(&tid) {
                        Some(track) => {
                            let raw = self.desired_fader_raw_for_track(track);
                            let (mode, pos, _) = self.desired_vpot_position_for_track(track);
                            (track.name.clone(), raw, track.pan, mode, pos)
                        }
                        None => (String::new(), 0, 0, VpotRingMode::SingleDot, 0),
                    },
                    None => (String::new(), 0, 0, VpotRingMode::SingleDot, 0),
                };
                let fader_db = match fader_raw_to_db(fader_raw, self.config.fader_unity_raw) {
                    Ok(v) => v,
                    Err(_) => FADER_MIN_DB,
                };
                let touch_phase = match self.slot_states[global_slot].touch_phase {
                    TouchPhase::Cooldown { release_ms }
                        if now_ms.saturating_sub(release_ms) >= self.config.touch_cooldown_ms =>
                    {
                        TouchPhase::Idle
                    }
                    other => other,
                };
                let meter = &unit.meters[local];
                slots.push(BankSlotSnapshot {
                    global_slot,
                    unit_id: unit.config.unit_id,
                    local_channel: local as u8,
                    track_id: maybe_tid,
                    track_name,
                    is_pinned,
                    fader_raw,
                    fader_db,
                    pan,
                    touch_phase,
                    scribble_row0: row0[local].clone(),
                    scribble_row1: row1[local].clone(),
                    vpot_mode,
                    vpot_position,
                    meter_level: meter.last_emitted_level,
                    meter_clipped: meter.clipped,
                });
                global_slot += 1;
            }
        }
        let master_fader_db =
            match fader_raw_to_db(self.master_fader_raw, self.config.fader_unity_raw) {
                Ok(v) => v,
                Err(_) => FADER_MIN_DB,
            };
        SurfaceSnapshot {
            protocol: self.config.protocol,
            bank_offset: self.bank_offset,
            flip_enabled: self.flip_enabled,
            total_tracks: self.tracks.len(),
            pinned_slots: self.pinned_slots.clone(),
            slots,
            master_fader_raw: self.master_fader_raw,
            master_fader_db,
            timecode: self.timecode_display.clone(),
            audit: self.audit.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
