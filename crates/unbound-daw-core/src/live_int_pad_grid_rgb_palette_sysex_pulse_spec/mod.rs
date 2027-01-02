use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const MAX_SEVEN_BIT: u8 = 0x7F;
const MAX_SIX_BIT: u8 = 0x3F;
const MIN_BPM_TENTHS: u32 = 200;
const MAX_BPM_TENTHS: u32 = 4000;
const MIN_PULSE_PERIOD_MS: u32 = 100;
const MAX_PULSE_PERIOD_MS: u32 = 16000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PadGridProtocolError {
    InvalidGridDimensions {
        rows: u8,
        cols: u8,
    },
    InvalidGridCoordinate {
        row: u8,
        col: u8,
        rows: u8,
        cols: u8,
    },
    PaletteSlotOutOfRange {
        slot: u8,
        max_slots: u8,
    },
    DuplicatePaletteSlot {
        slot: u8,
    },
    MissingPaletteSlot {
        slot: u8,
    },
    LockedPaletteSlot {
        slot: u8,
    },
    InvalidRgbComponent {
        channel: &'static str,
        value: u8,
        max_value: u8,
    },
    InvalidSysexHeader,
    InvalidSysexTerminator,
    NonSevenBitDataByte {
        index: usize,
        value: u8,
    },
    InvalidSysexPayloadLength {
        actual: usize,
        expected: usize,
    },
    InvalidChecksum {
        actual: u8,
        expected: u8,
    },
    UnsupportedVendorProfile {
        manufacturer_id: u8,
    },
    UnknownPacketKind {
        opcode: u8,
    },
    InvalidBpm {
        bpm_tenths: u32,
    },
    InvalidPulsePeriod {
        period_ms: u32,
    },
    InvalidPulseBrightnessRange {
        min_brightness: u8,
        max_brightness: u8,
    },
    InvalidDutyPercent {
        duty_percent: u8,
    },
    InvalidBeatClockConfig {
        beats_per_bar: u8,
        ticks_per_beat: u32,
    },
    FrameBufferOverflow {
        requested: usize,
        capacity: usize,
    },
    EmptySemanticKey,
    EmptyBatch,
}

impl fmt::Display for PadGridProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGridDimensions { rows, cols } => {
                write!(
                    f,
                    "网格尺寸无效：行={rows}，列={cols}，必须大于 0 且总打击垫数不超过 128"
                )
            }
            Self::InvalidGridCoordinate {
                row,
                col,
                rows,
                cols,
            } => {
                write!(
                    f,
                    "打击垫坐标越界：({row}, {col}) 超出 {rows}x{cols} 网格范围"
                )
            }
            Self::PaletteSlotOutOfRange { slot, max_slots } => {
                write!(f, "调色板槽位越界：槽位 {slot} 超出最大容量 {max_slots}")
            }
            Self::DuplicatePaletteSlot { slot } => {
                write!(f, "调色板槽位重复：槽位 {slot} 已存在")
            }
            Self::MissingPaletteSlot { slot } => {
                write!(f, "调色板槽位缺失：未找到槽位 {slot}")
            }
            Self::LockedPaletteSlot { slot } => {
                write!(f, "调色板槽位已锁定：槽位 {slot} 不允许覆盖或删除")
            }
            Self::InvalidRgbComponent {
                channel,
                value,
                max_value,
            } => {
                write!(
                    f,
                    "颜色分量无效：通道 {channel} 数值 {value} 超出上限 {max_value}"
                )
            }
            Self::InvalidSysexHeader => write!(f, "SysEx 帧头无效：起始字节必须为 0xF0"),
            Self::InvalidSysexTerminator => write!(f, "SysEx 帧尾无效：结束字节必须为 0xF7"),
            Self::NonSevenBitDataByte { index, value } => {
                write!(
                    f,
                    "SysEx 数据字节越界：索引 {index} 的值 0x{value:02X} 非 7 位安全字节"
                )
            }
            Self::InvalidSysexPayloadLength { actual, expected } => {
                write!(
                    f,
                    "SysEx 载荷长度不匹配：实际 {actual} 字节，期望 {expected} 字节"
                )
            }
            Self::InvalidChecksum { actual, expected } => {
                write!(
                    f,
                    "SysEx 校验和错误：实际 0x{actual:02X}，期望 0x{expected:02X}"
                )
            }
            Self::UnsupportedVendorProfile { manufacturer_id } => {
                write!(f, "不支持的厂商配置：制造商标识 0x{manufacturer_id:02X}")
            }
            Self::UnknownPacketKind { opcode } => {
                write!(f, "未知的 SysEx 数据包操作码：0x{opcode:02X}")
            }
            Self::InvalidBpm { bpm_tenths } => {
                write!(
                    f,
                    "节拍速度无效：{bpm_tenths}（0.1 BPM 单位），有效范围 200..=4000"
                )
            }
            Self::InvalidPulsePeriod { period_ms } => {
                write!(
                    f,
                    "脉冲周期无效：{period_ms} 毫秒，有效范围 100..=16000 毫秒"
                )
            }
            Self::InvalidPulseBrightnessRange {
                min_brightness,
                max_brightness,
            } => {
                write!(
                    f,
                    "脉冲亮度区间无效：最小值 {min_brightness} 不能大于最大值 {max_brightness}"
                )
            }
            Self::InvalidDutyPercent { duty_percent } => {
                write!(f, "闪烁占空比无效：{duty_percent}%，有效范围 1..=99")
            }
            Self::InvalidBeatClockConfig {
                beats_per_bar,
                ticks_per_beat,
            } => {
                write!(
                    f,
                    "节拍时钟配置无效：每小节拍数={beats_per_bar}，每拍刻度={ticks_per_beat}"
                )
            }
            Self::FrameBufferOverflow {
                requested,
                capacity,
            } => {
                write!(
                    f,
                    "SysEx 帧缓冲区溢出：需要 {requested} 字节，容量仅 {capacity} 字节"
                )
            }
            Self::EmptySemanticKey => write!(f, "调色板语义键不能为空"),
            Self::EmptyBatch => write!(f, "批处理数据不能为空"),
        }
    }
}

impl Error for PadGridProtocolError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VendorSysexProfile {
    LaunchpadMk3,
    Push2,
    GenericSevenBit,
}

impl VendorSysexProfile {
    pub fn manufacturer_id(self) -> u8 {
        match self {
            Self::LaunchpadMk3 => 0x20,
            Self::Push2 => 0x21,
            Self::GenericSevenBit => 0x7D,
        }
    }

    pub fn device_family(self) -> u8 {
        match self {
            Self::LaunchpadMk3 => 0x02,
            Self::Push2 => 0x1D,
            Self::GenericSevenBit => 0x01,
        }
    }

    pub fn max_palette_slots(self) -> u8 {
        match self {
            Self::LaunchpadMk3 => 128,
            Self::Push2 => 128,
            Self::GenericSevenBit => 64,
        }
    }

    pub fn max_channel_value(self) -> u8 {
        match self {
            Self::LaunchpadMk3 => MAX_SIX_BIT,
            Self::Push2 => MAX_SEVEN_BIT,
            Self::GenericSevenBit => MAX_SEVEN_BIT,
        }
    }

    pub fn from_manufacturer_id(manufacturer_id: u8) -> Result<Self, PadGridProtocolError> {
        match manufacturer_id {
            0x20 => Ok(Self::LaunchpadMk3),
            0x21 => Ok(Self::Push2),
            0x7D => Ok(Self::GenericSevenBit),
            other => Err(PadGridProtocolError::UnsupportedVendorProfile {
                manufacturer_id: other,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridGeometry {
    rows: u8,
    cols: u8,
    base_note: u8,
    origin_bottom_left: bool,
}

impl GridGeometry {
    pub fn new(
        rows: u8,
        cols: u8,
        base_note: u8,
        origin_bottom_left: bool,
    ) -> Result<Self, PadGridProtocolError> {
        let total = u16::from(rows) * u16::from(cols);
        if rows == 0 || cols == 0 || total > 128 {
            return Err(PadGridProtocolError::InvalidGridDimensions { rows, cols });
        }
        if base_note > MAX_SEVEN_BIT {
            return Err(PadGridProtocolError::InvalidRgbComponent {
                channel: "base_note",
                value: base_note,
                max_value: MAX_SEVEN_BIT,
            });
        }
        Ok(Self {
            rows,
            cols,
            base_note,
            origin_bottom_left,
        })
    }

    pub fn rows(self) -> u8 {
        self.rows
    }

    pub fn cols(self) -> u8 {
        self.cols
    }

    pub fn total_pads(self) -> u8 {
        self.rows * self.cols
    }

    pub fn pad_index(self, row: u8, col: u8) -> Result<u8, PadGridProtocolError> {
        if row >= self.rows || col >= self.cols {
            return Err(PadGridProtocolError::InvalidGridCoordinate {
                row,
                col,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let logical_row = if self.origin_bottom_left {
            self.rows - 1 - row
        } else {
            row
        };
        Ok(logical_row * self.cols + col)
    }

    pub fn midi_note(self, row: u8, col: u8) -> Result<u8, PadGridProtocolError> {
        let index = self.pad_index(row, col)?;
        let note = u16::from(self.base_note) + u16::from(index);
        if note > u16::from(MAX_SEVEN_BIT) {
            return Ok((note % 128) as u8);
        }
        Ok(note as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RgbColor8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor8 {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn off() -> Self {
        Self { r: 0, g: 0, b: 0 }
    }

    pub fn to_seven_bit(self) -> [u8; 3] {
        [self.r >> 1, self.g >> 1, self.b >> 1]
    }

    pub fn to_six_bit(self) -> [u8; 3] {
        [self.r >> 2, self.g >> 2, self.b >> 2]
    }

    pub fn from_seven_bit(r: u8, g: u8, b: u8) -> Result<Self, PadGridProtocolError> {
        if r > MAX_SEVEN_BIT {
            return Err(PadGridProtocolError::InvalidRgbComponent {
                channel: "r",
                value: r,
                max_value: MAX_SEVEN_BIT,
            });
        }
        if g > MAX_SEVEN_BIT {
            return Err(PadGridProtocolError::InvalidRgbComponent {
                channel: "g",
                value: g,
                max_value: MAX_SEVEN_BIT,
            });
        }
        if b > MAX_SEVEN_BIT {
            return Err(PadGridProtocolError::InvalidRgbComponent {
                channel: "b",
                value: b,
                max_value: MAX_SEVEN_BIT,
            });
        }
        Ok(Self {
            r: (r << 1) | (r >> 6),
            g: (g << 1) | (g >> 6),
            b: (b << 1) | (b >> 6),
        })
    }

    pub fn from_six_bit(r: u8, g: u8, b: u8) -> Result<Self, PadGridProtocolError> {
        if r > MAX_SIX_BIT {
            return Err(PadGridProtocolError::InvalidRgbComponent {
                channel: "r",
                value: r,
                max_value: MAX_SIX_BIT,
            });
        }
        if g > MAX_SIX_BIT {
            return Err(PadGridProtocolError::InvalidRgbComponent {
                channel: "g",
                value: g,
                max_value: MAX_SIX_BIT,
            });
        }
        if b > MAX_SIX_BIT {
            return Err(PadGridProtocolError::InvalidRgbComponent {
                channel: "b",
                value: b,
                max_value: MAX_SIX_BIT,
            });
        }
        Ok(Self {
            r: (r << 2) | (r >> 4),
            g: (g << 2) | (g >> 4),
            b: (b << 2) | (b >> 4),
        })
    }

    pub fn scale_brightness(self, level: u8) -> Self {
        let factor = u16::from(level);
        Self {
            r: ((u16::from(self.r) * factor + 127) / 255) as u8,
            g: ((u16::from(self.g) * factor + 127) / 255) as u8,
            b: ((u16::from(self.b) * factor + 127) / 255) as u8,
        }
    }

    pub fn encode_for_profile(self, profile: VendorSysexProfile) -> [u8; 3] {
        match profile {
            VendorSysexProfile::LaunchpadMk3 => self.to_six_bit(),
            VendorSysexProfile::Push2 | VendorSysexProfile::GenericSevenBit => self.to_seven_bit(),
        }
    }

    pub fn decode_for_profile(
        profile: VendorSysexProfile,
        bytes: [u8; 3],
    ) -> Result<Self, PadGridProtocolError> {
        match profile {
            VendorSysexProfile::LaunchpadMk3 => Self::from_six_bit(bytes[0], bytes[1], bytes[2]),
            VendorSysexProfile::Push2 | VendorSysexProfile::GenericSevenBit => {
                Self::from_seven_bit(bytes[0], bytes[1], bytes[2])
            }
        }
    }

    pub fn luminance(self) -> u8 {
        let y = 299 * u32::from(self.r) + 587 * u32::from(self.g) + 114 * u32::from(self.b);
        ((y + 500) / 1000) as u8
    }

    pub fn distance_squared(self, other: Self) -> u32 {
        let dr = i32::from(self.r) - i32::from(other.r);
        let dg = i32::from(self.g) - i32::from(other.g);
        let db = i32::from(self.b) - i32::from(other.b);
        (dr * dr + dg * dg + db * db) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    pub slot: u8,
    pub semantic_key: String,
    pub color: RgbColor8,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteTable {
    max_slots: u8,
    entries: BTreeMap<u8, PaletteEntry>,
}

impl PaletteTable {
    pub fn new(profile: VendorSysexProfile) -> Self {
        Self {
            max_slots: profile.max_palette_slots(),
            entries: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn max_slots(&self) -> u8 {
        self.max_slots
    }

    pub fn register(
        &mut self,
        slot: u8,
        semantic_key: &str,
        color: RgbColor8,
        locked: bool,
    ) -> Result<(), PadGridProtocolError> {
        if slot >= self.max_slots {
            return Err(PadGridProtocolError::PaletteSlotOutOfRange {
                slot,
                max_slots: self.max_slots,
            });
        }
        if semantic_key.trim().is_empty() {
            return Err(PadGridProtocolError::EmptySemanticKey);
        }
        if self.entries.contains_key(&slot) {
            return Err(PadGridProtocolError::DuplicatePaletteSlot { slot });
        }
        self.entries.insert(
            slot,
            PaletteEntry {
                slot,
                semantic_key: semantic_key.to_string(),
                color,
                locked,
            },
        );
        Ok(())
    }

    pub fn update_color(&mut self, slot: u8, color: RgbColor8) -> Result<(), PadGridProtocolError> {
        let entry = self
            .entries
            .get_mut(&slot)
            .ok_or(PadGridProtocolError::MissingPaletteSlot { slot })?;
        if entry.locked {
            return Err(PadGridProtocolError::LockedPaletteSlot { slot });
        }
        entry.color = color;
        Ok(())
    }

    pub fn remove(&mut self, slot: u8) -> Result<PaletteEntry, PadGridProtocolError> {
        let locked = self
            .entries
            .get(&slot)
            .ok_or(PadGridProtocolError::MissingPaletteSlot { slot })?
            .locked;
        if locked {
            return Err(PadGridProtocolError::LockedPaletteSlot { slot });
        }
        self.entries
            .remove(&slot)
            .ok_or(PadGridProtocolError::MissingPaletteSlot { slot })
    }

    pub fn get(&self, slot: u8) -> Option<&PaletteEntry> {
        self.entries.get(&slot)
    }

    pub fn resolve_color(&self, slot: u8) -> Result<RgbColor8, PadGridProtocolError> {
        self.entries
            .get(&slot)
            .map(|entry| entry.color)
            .ok_or(PadGridProtocolError::MissingPaletteSlot { slot })
    }

    pub fn nearest_slot(&self, target: RgbColor8) -> Option<u8> {
        let mut best: Option<(u8, u32)> = None;
        for (slot, entry) in &self.entries {
            let dist = entry.color.distance_squared(target);
            match best {
                None => best = Some((*slot, dist)),
                Some((_, best_dist)) if dist < best_dist => best = Some((*slot, dist)),
                _ => {}
            }
        }
        best.map(|(slot, _)| slot)
    }

    pub fn ordered_entries(&self) -> Vec<&PaletteEntry> {
        self.entries.values().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PulseWaveform {
    Triangle,
    Sawtooth,
    Square,
    SineApprox,
}

impl PulseWaveform {
    pub fn evaluate_permille(self, phase_permille: u16) -> u8 {
        let p = phase_permille % 1000;
        match self {
            Self::Triangle => {
                if p < 500 {
                    ((u32::from(p) * 255) / 499) as u8
                } else {
                    ((u32::from(999 - p) * 255) / 499) as u8
                }
            }
            Self::Sawtooth => ((u32::from(p) * 255) / 999) as u8,
            Self::Square => {
                if p < 500 {
                    255
                } else {
                    0
                }
            }
            Self::SineApprox => {
                let half = if p < 500 { p } else { 999 - p };
                let x = u32::from(half);
                let num = 4 * x * (500 - x);
                let norm = (num * 255 + 125_000) / 250_000;
                if p < 500 {
                    norm.min(255) as u8
                } else {
                    0u8.saturating_add(norm.min(255) as u8)
                }
            }
        }
    }

    pub fn opcode(self) -> u8 {
        match self {
            Self::Triangle => 0,
            Self::Sawtooth => 1,
            Self::Square => 2,
            Self::SineApprox => 3,
        }
    }

    pub fn from_opcode(opcode: u8) -> Result<Self, PadGridProtocolError> {
        match opcode {
            0 => Ok(Self::Triangle),
            1 => Ok(Self::Sawtooth),
            2 => Ok(Self::Square),
            3 => Ok(Self::SineApprox),
            other => Err(PadGridProtocolError::UnknownPacketKind { opcode: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatDivision {
    Bar,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    TripletEighth,
}

impl BeatDivision {
    pub fn duration_ms(
        self,
        bpm_tenths: u32,
        beats_per_bar: u8,
    ) -> Result<u32, PadGridProtocolError> {
        if !(MIN_BPM_TENTHS..=MAX_BPM_TENTHS).contains(&bpm_tenths) {
            return Err(PadGridProtocolError::InvalidBpm { bpm_tenths });
        }
        if beats_per_bar == 0 {
            return Err(PadGridProtocolError::InvalidBeatClockConfig {
                beats_per_bar,
                ticks_per_beat: 1,
            });
        }
        let quarter_ms = 600_000u64 / u64::from(bpm_tenths);
        let value = match self {
            Self::Bar => quarter_ms * u64::from(beats_per_bar),
            Self::Half => quarter_ms * 2,
            Self::Quarter => quarter_ms,
            Self::Eighth => quarter_ms / 2,
            Self::Sixteenth => quarter_ms / 4,
            Self::TripletEighth => quarter_ms / 3,
        };
        Ok(value.max(1) as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatFeedbackClock {
    bpm_tenths: u32,
    beats_per_bar: u8,
    ticks_per_beat: u32,
    current_tick: u64,
    running: bool,
}

impl BeatFeedbackClock {
    pub fn new(
        bpm_tenths: u32,
        beats_per_bar: u8,
        ticks_per_beat: u32,
    ) -> Result<Self, PadGridProtocolError> {
        if !(MIN_BPM_TENTHS..=MAX_BPM_TENTHS).contains(&bpm_tenths) {
            return Err(PadGridProtocolError::InvalidBpm { bpm_tenths });
        }
        if beats_per_bar == 0 || ticks_per_beat == 0 {
            return Err(PadGridProtocolError::InvalidBeatClockConfig {
                beats_per_bar,
                ticks_per_beat,
            });
        }
        Ok(Self {
            bpm_tenths,
            beats_per_bar,
            ticks_per_beat,
            current_tick: 0,
            running: false,
        })
    }

    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn bpm_tenths(&self) -> u32 {
        self.bpm_tenths
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn advance_ticks(&mut self, delta: u64) {
        if self.running {
            self.current_tick = self.current_tick.saturating_add(delta);
        }
    }

    pub fn reset(&mut self) {
        self.current_tick = 0;
    }

    pub fn beat_index_in_bar(&self) -> u8 {
        let total_beats = self.current_tick / u64::from(self.ticks_per_beat);
        (total_beats % u64::from(self.beats_per_bar)) as u8
    }

    pub fn bar_index(&self) -> u64 {
        let ticks_per_bar = u64::from(self.ticks_per_beat) * u64::from(self.beats_per_bar);
        self.current_tick / ticks_per_bar
    }

    pub fn is_downbeat(&self) -> bool {
        let ticks_per_bar = u64::from(self.ticks_per_beat) * u64::from(self.beats_per_bar);
        self.running && (self.current_tick % ticks_per_bar == 0)
    }

    pub fn beat_phase_permille(&self) -> u16 {
        let intra = self.current_tick % u64::from(self.ticks_per_beat);
        ((intra * 1000) / u64::from(self.ticks_per_beat)) as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadLightMode {
    Off,
    Static {
        palette_slot: u8,
    },
    SolidRgb {
        color: RgbColor8,
    },
    Pulse {
        palette_slot: u8,
        period_ms: u32,
        min_brightness: u8,
        max_brightness: u8,
        waveform: PulseWaveform,
    },
    Blink {
        primary_slot: u8,
        secondary_slot: u8,
        duty_percent: u8,
        division: BeatDivision,
    },
    BeatSync {
        palette_slot: u8,
        accent_slot: u8,
        downbeat_flash: bool,
    },
}

impl PadLightMode {
    pub fn validate(self, palette: &PaletteTable) -> Result<(), PadGridProtocolError> {
        match self {
            Self::Off | Self::SolidRgb { .. } => Ok(()),
            Self::Static { palette_slot } => {
                palette.resolve_color(palette_slot)?;
                Ok(())
            }
            Self::Pulse {
                palette_slot,
                period_ms,
                min_brightness,
                max_brightness,
                ..
            } => {
                palette.resolve_color(palette_slot)?;
                if !(MIN_PULSE_PERIOD_MS..=MAX_PULSE_PERIOD_MS).contains(&period_ms) {
                    return Err(PadGridProtocolError::InvalidPulsePeriod { period_ms });
                }
                if min_brightness > max_brightness {
                    return Err(PadGridProtocolError::InvalidPulseBrightnessRange {
                        min_brightness,
                        max_brightness,
                    });
                }
                Ok(())
            }
            Self::Blink {
                primary_slot,
                secondary_slot,
                duty_percent,
                ..
            } => {
                palette.resolve_color(primary_slot)?;
                palette.resolve_color(secondary_slot)?;
                if !(1..=99).contains(&duty_percent) {
                    return Err(PadGridProtocolError::InvalidDutyPercent { duty_percent });
                }
                Ok(())
            }
            Self::BeatSync {
                palette_slot,
                accent_slot,
                ..
            } => {
                palette.resolve_color(palette_slot)?;
                palette.resolve_color(accent_slot)?;
                Ok(())
            }
        }
    }

    pub fn sample_color(
        self,
        palette: &PaletteTable,
        clock: &BeatFeedbackClock,
        elapsed_ms: u64,
    ) -> Result<RgbColor8, PadGridProtocolError> {
        match self {
            Self::Off => Ok(RgbColor8::off()),
            Self::Static { palette_slot } => palette.resolve_color(palette_slot),
            Self::SolidRgb { color } => Ok(color),
            Self::Pulse {
                palette_slot,
                period_ms,
                min_brightness,
                max_brightness,
                waveform,
            } => {
                let base = palette.resolve_color(palette_slot)?;
                let phase =
                    ((elapsed_ms % u64::from(period_ms)) * 1000 / u64::from(period_ms)) as u16;
                let wave = u16::from(waveform.evaluate_permille(phase));
                let span = u16::from(max_brightness - min_brightness);
                let brightness = u16::from(min_brightness) + (wave * span + 127) / 255;
                Ok(base.scale_brightness(brightness.min(255) as u8))
            }
            Self::Blink {
                primary_slot,
                secondary_slot,
                duty_percent,
                division,
            } => {
                let period_ms = division.duration_ms(clock.bpm_tenths(), clock.beats_per_bar)?;
                let phase_pct = ((elapsed_ms % u64::from(period_ms)) * 100) / u64::from(period_ms);
                if phase_pct < u64::from(duty_percent) {
                    palette.resolve_color(primary_slot)
                } else {
                    palette.resolve_color(secondary_slot)
                }
            }
            Self::BeatSync {
                palette_slot,
                accent_slot,
                downbeat_flash,
            } => {
                if downbeat_flash && clock.is_downbeat() {
                    palette.resolve_color(accent_slot)
                } else {
                    let base = palette.resolve_color(palette_slot)?;
                    let phase = clock.beat_phase_permille();
                    let decay = 1000u16.saturating_sub(phase);
                    let level = 96u16 + (decay * 159) / 1000;
                    Ok(base.scale_brightness(level.min(255) as u8))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysexPacketKind {
    SetPaletteEntry,
    SetPadStatic,
    SetPadRgb,
    SetPadPulse,
    SetPadBeatSync,
    ClearAll,
    Ack,
    ErrorReport,
}

impl SysexPacketKind {
    pub fn opcode(self) -> u8 {
        match self {
            Self::SetPaletteEntry => 0x10,
            Self::SetPadStatic => 0x11,
            Self::SetPadRgb => 0x12,
            Self::SetPadPulse => 0x13,
            Self::SetPadBeatSync => 0x14,
            Self::ClearAll => 0x1F,
            Self::Ack => 0x70,
            Self::ErrorReport => 0x7E,
        }
    }

    pub fn from_opcode(opcode: u8) -> Result<Self, PadGridProtocolError> {
        match opcode {
            0x10 => Ok(Self::SetPaletteEntry),
            0x11 => Ok(Self::SetPadStatic),
            0x12 => Ok(Self::SetPadRgb),
            0x13 => Ok(Self::SetPadPulse),
            0x14 => Ok(Self::SetPadBeatSync),
            0x1F => Ok(Self::ClearAll),
            0x70 => Ok(Self::Ack),
            0x7E => Ok(Self::ErrorReport),
            other => Err(PadGridProtocolError::UnknownPacketKind { opcode: other }),
        }
    }

    pub fn expected_payload_len(self) -> Option<usize> {
        match self {
            Self::SetPaletteEntry => Some(4),
            Self::SetPadStatic => Some(2),
            Self::SetPadRgb => Some(4),
            Self::SetPadPulse => Some(6),
            Self::SetPadBeatSync => Some(4),
            Self::ClearAll => Some(0),
            Self::Ack => Some(1),
            Self::ErrorReport => Some(2),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexFrame {
    pub profile: VendorSysexProfile,
    pub kind: SysexPacketKind,
    pub payload: Vec<u8>,
    pub checksum: u8,
}

fn compute_checksum(profile: VendorSysexProfile, kind: SysexPacketKind, payload: &[u8]) -> u8 {
    let mut acc = profile.manufacturer_id() ^ profile.device_family() ^ kind.opcode();
    for byte in payload {
        acc ^= *byte;
    }
    acc & MAX_SEVEN_BIT
}

impl SysexFrame {
    pub fn new(
        profile: VendorSysexProfile,
        kind: SysexPacketKind,
        payload: Vec<u8>,
    ) -> Result<Self, PadGridProtocolError> {
        if let Some(expected) = kind.expected_payload_len()
            && payload.len() != expected
        {
            return Err(PadGridProtocolError::InvalidSysexPayloadLength {
                actual: payload.len(),
                expected,
            });
        }
        for (index, byte) in payload.iter().enumerate() {
            if *byte > MAX_SEVEN_BIT {
                return Err(PadGridProtocolError::NonSevenBitDataByte {
                    index,
                    value: *byte,
                });
            }
        }
        let checksum = compute_checksum(profile, kind, &payload);
        Ok(Self {
            profile,
            kind,
            payload,
            checksum,
        })
    }

    pub fn set_palette_entry(
        profile: VendorSysexProfile,
        slot: u8,
        color: RgbColor8,
    ) -> Result<Self, PadGridProtocolError> {
        if slot >= profile.max_palette_slots() {
            return Err(PadGridProtocolError::PaletteSlotOutOfRange {
                slot,
                max_slots: profile.max_palette_slots(),
            });
        }
        let encoded = color.encode_for_profile(profile);
        Self::new(
            profile,
            SysexPacketKind::SetPaletteEntry,
            vec![slot, encoded[0], encoded[1], encoded[2]],
        )
    }

    pub fn set_pad_rgb(
        profile: VendorSysexProfile,
        pad_index: u8,
        color: RgbColor8,
    ) -> Result<Self, PadGridProtocolError> {
        if pad_index > MAX_SEVEN_BIT {
            return Err(PadGridProtocolError::NonSevenBitDataByte {
                index: 0,
                value: pad_index,
            });
        }
        let encoded = color.encode_for_profile(profile);
        Self::new(
            profile,
            SysexPacketKind::SetPadRgb,
            vec![pad_index, encoded[0], encoded[1], encoded[2]],
        )
    }

    pub fn encode_bytes(&self, capacity: usize) -> Result<Vec<u8>, PadGridProtocolError> {
        let required = 6 + self.payload.len();
        if required > capacity {
            return Err(PadGridProtocolError::FrameBufferOverflow {
                requested: required,
                capacity,
            });
        }
        let mut buf = Vec::with_capacity(required);
        buf.push(SYSEX_START);
        buf.push(self.profile.manufacturer_id());
        buf.push(self.profile.device_family());
        buf.push(self.kind.opcode());
        buf.extend_from_slice(&self.payload);
        buf.push(self.checksum);
        buf.push(SYSEX_END);
        Ok(buf)
    }

    pub fn decode_bytes(raw: &[u8]) -> Result<Self, PadGridProtocolError> {
        if raw.len() < 6 {
            return Err(PadGridProtocolError::InvalidSysexPayloadLength {
                actual: raw.len(),
                expected: 6,
            });
        }
        if raw[0] != SYSEX_START {
            return Err(PadGridProtocolError::InvalidSysexHeader);
        }
        if raw[raw.len() - 1] != SYSEX_END {
            return Err(PadGridProtocolError::InvalidSysexTerminator);
        }
        let profile = VendorSysexProfile::from_manufacturer_id(raw[1])?;
        let kind = SysexPacketKind::from_opcode(raw[3])?;
        let payload = raw[4..raw.len() - 2].to_vec();
        let actual_checksum = raw[raw.len() - 2];
        let expected_checksum = compute_checksum(profile, kind, &payload);
        if actual_checksum != expected_checksum {
            return Err(PadGridProtocolError::InvalidChecksum {
                actual: actual_checksum,
                expected: expected_checksum,
            });
        }
        if let Some(expected_len) = kind.expected_payload_len()
            && payload.len() != expected_len
        {
            return Err(PadGridProtocolError::InvalidSysexPayloadLength {
                actual: payload.len(),
                expected: expected_len,
            });
        }
        for (index, byte) in payload.iter().enumerate() {
            if *byte > MAX_SEVEN_BIT {
                return Err(PadGridProtocolError::NonSevenBitDataByte {
                    index,
                    value: *byte,
                });
            }
        }
        Ok(Self {
            profile,
            kind,
            payload,
            checksum: actual_checksum,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadCellState {
    pub pad_index: u8,
    pub mode: PadLightMode,
    pub last_sent_rgb: Option<RgbColor8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadGridState {
    geometry: GridGeometry,
    profile: VendorSysexProfile,
    cells: BTreeMap<u8, PadCellState>,
    dirty: BTreeSet<u8>,
}

impl PadGridState {
    pub fn new(geometry: GridGeometry, profile: VendorSysexProfile) -> Self {
        let mut cells = BTreeMap::new();
        for idx in 0..geometry.total_pads() {
            cells.insert(
                idx,
                PadCellState {
                    pad_index: idx,
                    mode: PadLightMode::Off,
                    last_sent_rgb: None,
                },
            );
        }
        Self {
            geometry,
            profile,
            cells,
            dirty: BTreeSet::new(),
        }
    }

    pub fn geometry(&self) -> GridGeometry {
        self.geometry
    }

    pub fn profile(&self) -> VendorSysexProfile {
        self.profile
    }

    pub fn dirty_count(&self) -> usize {
        self.dirty.len()
    }

    pub fn set_pad_mode(
        &mut self,
        row: u8,
        col: u8,
        mode: PadLightMode,
        palette: &PaletteTable,
    ) -> Result<u8, PadGridProtocolError> {
        let pad_index = self.geometry.pad_index(row, col)?;
        mode.validate(palette)?;
        if let Some(cell) = self.cells.get_mut(&pad_index) {
            cell.mode = mode;
            self.dirty.insert(pad_index);
        }
        Ok(pad_index)
    }

    pub fn mark_all_dirty(&mut self) {
        for idx in self.cells.keys() {
            self.dirty.insert(*idx);
        }
    }

    pub fn flush_delta_frames(
        &mut self,
        palette: &PaletteTable,
        clock: &BeatFeedbackClock,
        elapsed_ms: u64,
    ) -> Result<Vec<SysexFrame>, PadGridProtocolError> {
        let mut frames = Vec::new();
        let pending: Vec<u8> = self.dirty.iter().copied().collect();
        for pad_index in pending {
            if let Some(cell) = self.cells.get_mut(&pad_index) {
                let sampled = cell.mode.sample_color(palette, clock, elapsed_ms)?;
                if cell.last_sent_rgb != Some(sampled) {
                    frames.push(SysexFrame::set_pad_rgb(self.profile, pad_index, sampled)?);
                    cell.last_sent_rgb = Some(sampled);
                }
            }
            self.dirty.remove(&pad_index);
        }
        Ok(frames)
    }

    pub fn encode_palette_sync(
        &self,
        palette: &PaletteTable,
    ) -> Result<Vec<SysexFrame>, PadGridProtocolError> {
        let entries = palette.ordered_entries();
        if entries.is_empty() {
            return Err(PadGridProtocolError::EmptyBatch);
        }
        let mut frames = Vec::with_capacity(entries.len());
        for entry in entries {
            frames.push(SysexFrame::set_palette_entry(
                self.profile,
                entry.slot,
                entry.color,
            )?);
        }
        Ok(frames)
    }

    pub fn cell(&self, pad_index: u8) -> Option<&PadCellState> {
        self.cells.get(&pad_index)
    }
}

#[cfg(test)]
mod tests;
