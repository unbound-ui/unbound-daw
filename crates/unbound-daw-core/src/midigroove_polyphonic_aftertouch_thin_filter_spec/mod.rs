use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_PPQ: u64 = 960;
const MIN_PPQ: u64 = 24;
const MAX_PPQ: u64 = 9600;
const DEFAULT_BPM_MILLI: u64 = 120_000;
const MIN_BPM_MILLI: u64 = 20_000;
const MAX_BPM_MILLI: u64 = 400_000;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_7BIT: u32 = 127;
const MAX_MIDI_14BIT: u32 = 16_383;
const MAX_UMP_PPM: u32 = 1_000_000;
const BASIS_POINTS_FULL: u32 = 10_000;
const MIDI1_POLY_AT_BYTES: usize = 3;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const SNAPSHOT_SCHEMA_TAG: &str = "MIDIGROOVE_POLY_AT_THIN_FILTER_SPEC_V1";
const SNAPSHOT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PressureResolution {
    Midi7Bit,
    Midi14Bit,
    UmpNormPpm,
}

impl PressureResolution {
    pub fn max_value(self) -> u32 {
        match self {
            Self::Midi7Bit => MAX_MIDI_7BIT,
            Self::Midi14Bit => MAX_MIDI_14BIT,
            Self::UmpNormPpm => MAX_UMP_PPM,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Midi7Bit => "MIDI 1.0 七位精度",
            Self::Midi14Bit => "十四位高精",
            Self::UmpNormPpm => "MIDI 2.0 百万分比归一化",
        }
    }

    pub fn convert(self, value: u32, target: Self) -> Result<u32, ThinFilterError> {
        let src_max = self.max_value();
        if value > src_max {
            return Err(ThinFilterError::PressureOutOfRange {
                value,
                max_value: src_max,
                resolution: self,
            });
        }
        if self == target {
            return Ok(value);
        }
        let dst_max = u128::from(target.max_value());
        let src_max_u128 = u128::from(src_max);
        let num = u128::from(value) * dst_max;
        let rounded = (num + src_max_u128 / 2) / src_max_u128;
        u32::try_from(rounded).map_err(|_| ThinFilterError::ArithmeticOverflow {
            context: "压力精度换算",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteKey {
    pub channel: u8,
    pub note: u8,
}

impl NoteKey {
    pub fn new(channel: u8, note: u8) -> Result<Self, ThinFilterError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(ThinFilterError::ChannelOutOfRange { channel });
        }
        if note > MAX_MIDI_NOTE {
            return Err(ThinFilterError::NoteOutOfRange { note });
        }
        Ok(Self { channel, note })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AftertouchEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub pressure: u32,
    pub resolution: PressureResolution,
    pub seq: u64,
}

impl AftertouchEvent {
    pub fn new(
        tick: u64,
        channel: u8,
        note: u8,
        pressure: u32,
        resolution: PressureResolution,
        seq: u64,
    ) -> Result<Self, ThinFilterError> {
        let event = Self {
            tick,
            channel,
            note,
            pressure,
            resolution,
            seq,
        };
        event.validate()?;
        Ok(event)
    }

    pub fn midi7(
        tick: u64,
        channel: u8,
        note: u8,
        pressure: u8,
        seq: u64,
    ) -> Result<Self, ThinFilterError> {
        Self::new(
            tick,
            channel,
            note,
            u32::from(pressure),
            PressureResolution::Midi7Bit,
            seq,
        )
    }

    pub fn validate(&self) -> Result<(), ThinFilterError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(ThinFilterError::ChannelOutOfRange {
                channel: self.channel,
            });
        }
        if self.note > MAX_MIDI_NOTE {
            return Err(ThinFilterError::NoteOutOfRange { note: self.note });
        }
        let max_value = self.resolution.max_value();
        if self.pressure > max_value {
            return Err(ThinFilterError::PressureOutOfRange {
                value: self.pressure,
                max_value,
                resolution: self.resolution,
            });
        }
        Ok(())
    }

    pub fn note_key(&self) -> NoteKey {
        NoteKey {
            channel: self.channel,
            note: self.note,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveNoteWindow {
    pub channel: u8,
    pub note: u8,
    pub note_on_tick: u64,
    pub note_off_tick: u64,
}

impl ActiveNoteWindow {
    pub fn new(
        channel: u8,
        note: u8,
        note_on_tick: u64,
        note_off_tick: u64,
    ) -> Result<Self, ThinFilterError> {
        let window = Self {
            channel,
            note,
            note_on_tick,
            note_off_tick,
        };
        window.validate()?;
        Ok(window)
    }

    pub fn validate(&self) -> Result<(), ThinFilterError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(ThinFilterError::ChannelOutOfRange {
                channel: self.channel,
            });
        }
        if self.note > MAX_MIDI_NOTE {
            return Err(ThinFilterError::NoteOutOfRange { note: self.note });
        }
        if self.note_off_tick < self.note_on_tick {
            return Err(ThinFilterError::InvalidNoteWindow {
                note_on_tick: self.note_on_tick,
                note_off_tick: self.note_off_tick,
            });
        }
        Ok(())
    }

    pub fn note_key(&self) -> NoteKey {
        NoteKey {
            channel: self.channel,
            note: self.note,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinFilterMode {
    DeltaThreshold,
    MinTickSpacing,
    HybridDeltaOrTime,
    HybridDeltaAndTime,
    RamerDouglasPeucker,
    RateLimited,
}

impl ThinFilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DeltaThreshold => "幅值差阈值抽稀",
            Self::MinTickSpacing => "最小时间间隔抽稀",
            Self::HybridDeltaOrTime => "幅值或时间任一满足",
            Self::HybridDeltaAndTime => "幅值与时间同时满足",
            Self::RamerDouglasPeucker => "道格拉斯-普克折线简化",
            Self::RateLimited => "每拍速率上限抽稀",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameTickMergePolicy {
    KeepLast,
    KeepMax,
    KeepAverage,
}

impl SameTickMergePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::KeepLast => "保留最末事件",
            Self::KeepMax => "保留最大压力",
            Self::KeepAverage => "取算术平均值",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinFilterPreset {
    Transparent,
    Balanced,
    AggressiveBandwidth,
    LivePerformance,
    MpeHardwareSafe,
    RdpHighFidelity,
}

impl ThinFilterPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Transparent => "透明无损",
            Self::Balanced => "均衡抽稀",
            Self::AggressiveBandwidth => "极限省带宽",
            Self::LivePerformance => "现场演奏低抖动",
            Self::MpeHardwareSafe => "硬件兼容限速",
            Self::RdpHighFidelity => "高保真折线简化",
        }
    }

    pub fn build_config(self) -> ThinFilterConfig {
        let mut config = ThinFilterConfig::default();
        match self {
            Self::Transparent => {
                config.mode = ThinFilterMode::DeltaThreshold;
                config.min_pressure_delta = 1;
                config.min_tick_spacing = 0;
                config.max_hold_ticks = 0;
                config.hysteresis_band = 0;
                config.preserve_first_last = true;
                config.preserve_extrema = true;
                config.preserve_zero = true;
                config.preserve_note_boundaries = true;
                config.dedup_same_tick = true;
                config.same_tick_policy = SameTickMergePolicy::KeepLast;
            }
            Self::Balanced => {
                config.mode = ThinFilterMode::HybridDeltaOrTime;
                config.min_pressure_delta = 3;
                config.min_tick_spacing = 24;
                config.max_hold_ticks = 240;
                config.hysteresis_band = 1;
                config.preserve_first_last = true;
                config.preserve_extrema = true;
                config.preserve_zero = true;
                config.preserve_note_boundaries = true;
                config.dedup_same_tick = true;
                config.same_tick_policy = SameTickMergePolicy::KeepLast;
            }
            Self::AggressiveBandwidth => {
                config.mode = ThinFilterMode::HybridDeltaAndTime;
                config.min_pressure_delta = 8;
                config.min_tick_spacing = 60;
                config.max_hold_ticks = 480;
                config.hysteresis_band = 2;
                config.preserve_first_last = true;
                config.preserve_extrema = false;
                config.preserve_zero = true;
                config.preserve_note_boundaries = false;
                config.dedup_same_tick = true;
                config.same_tick_policy = SameTickMergePolicy::KeepMax;
            }
            Self::LivePerformance => {
                config.mode = ThinFilterMode::DeltaThreshold;
                config.min_pressure_delta = 2;
                config.min_tick_spacing = 10;
                config.max_hold_ticks = 120;
                config.hysteresis_band = 1;
                config.preserve_first_last = true;
                config.preserve_extrema = true;
                config.preserve_zero = true;
                config.preserve_note_boundaries = true;
                config.dedup_same_tick = true;
                config.same_tick_policy = SameTickMergePolicy::KeepLast;
            }
            Self::MpeHardwareSafe => {
                config.mode = ThinFilterMode::RateLimited;
                config.min_pressure_delta = 2;
                config.min_tick_spacing = 15;
                config.max_hold_ticks = 240;
                config.max_events_per_beat = 16;
                config.hysteresis_band = 1;
                config.preserve_first_last = true;
                config.preserve_extrema = true;
                config.preserve_zero = true;
                config.preserve_note_boundaries = true;
                config.dedup_same_tick = true;
                config.same_tick_policy = SameTickMergePolicy::KeepLast;
            }
            Self::RdpHighFidelity => {
                config.mode = ThinFilterMode::RamerDouglasPeucker;
                config.rdp_tolerance = 2;
                config.min_pressure_delta = 0;
                config.min_tick_spacing = 0;
                config.max_hold_ticks = 0;
                config.preserve_first_last = true;
                config.preserve_extrema = true;
                config.preserve_zero = true;
                config.preserve_note_boundaries = true;
                config.dedup_same_tick = true;
                config.same_tick_policy = SameTickMergePolicy::KeepLast;
            }
        }
        config
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelThinOverride {
    pub bypass: bool,
    pub mode: Option<ThinFilterMode>,
    pub min_pressure_delta: Option<u32>,
    pub min_tick_spacing: Option<u64>,
    pub rdp_tolerance: Option<u32>,
    pub max_events_per_beat: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteThinOverride {
    pub bypass: bool,
    pub min_pressure_delta: Option<u32>,
    pub min_tick_spacing: Option<u64>,
    pub rdp_tolerance: Option<u32>,
    pub preserve_extrema: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinFilterConfig {
    pub ppq: u64,
    pub bpm_milli: u64,
    pub mode: ThinFilterMode,
    pub min_pressure_delta: u32,
    pub min_tick_spacing: u64,
    pub max_hold_ticks: u64,
    pub rdp_tolerance: u32,
    pub max_events_per_beat: u32,
    pub hysteresis_band: u32,
    pub preserve_first_last: bool,
    pub preserve_extrema: bool,
    pub preserve_zero: bool,
    pub preserve_note_boundaries: bool,
    pub dedup_same_tick: bool,
    pub same_tick_policy: SameTickMergePolicy,
    pub channel_overrides: BTreeMap<u8, ChannelThinOverride>,
    pub note_overrides: BTreeMap<NoteKey, NoteThinOverride>,
}

impl Default for ThinFilterConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            bpm_milli: DEFAULT_BPM_MILLI,
            mode: ThinFilterMode::HybridDeltaOrTime,
            min_pressure_delta: 3,
            min_tick_spacing: 24,
            max_hold_ticks: 240,
            rdp_tolerance: 2,
            max_events_per_beat: 0,
            hysteresis_band: 0,
            preserve_first_last: true,
            preserve_extrema: true,
            preserve_zero: true,
            preserve_note_boundaries: true,
            dedup_same_tick: true,
            same_tick_policy: SameTickMergePolicy::KeepLast,
            channel_overrides: BTreeMap::new(),
            note_overrides: BTreeMap::new(),
        }
    }
}

impl ThinFilterConfig {
    pub fn validate(&self) -> Result<(), ThinFilterError> {
        if self.ppq < MIN_PPQ || self.ppq > MAX_PPQ {
            return Err(ThinFilterError::InvalidPpq {
                ppq: self.ppq,
                min_ppq: MIN_PPQ,
                max_ppq: MAX_PPQ,
            });
        }
        if self.bpm_milli < MIN_BPM_MILLI || self.bpm_milli > MAX_BPM_MILLI {
            return Err(ThinFilterError::InvalidBpmMilli {
                bpm_milli: self.bpm_milli,
                min_bpm_milli: MIN_BPM_MILLI,
                max_bpm_milli: MAX_BPM_MILLI,
            });
        }
        if self.mode == ThinFilterMode::RateLimited && self.max_events_per_beat == 0 {
            return Err(ThinFilterError::InvalidRateLimit {
                max_events_per_beat: self.max_events_per_beat,
            });
        }
        for (&channel, _) in &self.channel_overrides {
            if channel > MAX_MIDI_CHANNEL {
                return Err(ThinFilterError::ChannelOutOfRange { channel });
            }
        }
        for &key in self.note_overrides.keys() {
            if key.channel > MAX_MIDI_CHANNEL {
                return Err(ThinFilterError::ChannelOutOfRange {
                    channel: key.channel,
                });
            }
            if key.note > MAX_MIDI_NOTE {
                return Err(ThinFilterError::NoteOutOfRange { note: key.note });
            }
        }
        Ok(())
    }

    pub fn set_channel_override(
        &mut self,
        channel: u8,
        ov: ChannelThinOverride,
    ) -> Result<(), ThinFilterError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(ThinFilterError::ChannelOutOfRange { channel });
        }
        self.channel_overrides.insert(channel, ov);
        Ok(())
    }

    pub fn set_note_override(
        &mut self,
        key: NoteKey,
        ov: NoteThinOverride,
    ) -> Result<(), ThinFilterError> {
        if key.channel > MAX_MIDI_CHANNEL {
            return Err(ThinFilterError::ChannelOutOfRange {
                channel: key.channel,
            });
        }
        if key.note > MAX_MIDI_NOTE {
            return Err(ThinFilterError::NoteOutOfRange { note: key.note });
        }
        self.note_overrides.insert(key, ov);
        Ok(())
    }

    fn effective_for_key(&self, key: NoteKey) -> EffectiveKeyConfig {
        let mut eff = EffectiveKeyConfig {
            bypass: false,
            mode: self.mode,
            min_pressure_delta: self.min_pressure_delta,
            min_tick_spacing: self.min_tick_spacing,
            max_hold_ticks: self.max_hold_ticks,
            rdp_tolerance: self.rdp_tolerance,
            max_events_per_beat: self.max_events_per_beat,
            hysteresis_band: self.hysteresis_band,
            preserve_first_last: self.preserve_first_last,
            preserve_extrema: self.preserve_extrema,
            preserve_zero: self.preserve_zero,
            preserve_note_boundaries: self.preserve_note_boundaries,
            dedup_same_tick: self.dedup_same_tick,
            same_tick_policy: self.same_tick_policy,
        };
        if let Some(ch_ov) = self.channel_overrides.get(&key.channel) {
            eff.bypass = ch_ov.bypass;
            if let Some(m) = ch_ov.mode {
                eff.mode = m;
            }
            if let Some(d) = ch_ov.min_pressure_delta {
                eff.min_pressure_delta = d;
            }
            if let Some(s) = ch_ov.min_tick_spacing {
                eff.min_tick_spacing = s;
            }
            if let Some(r) = ch_ov.rdp_tolerance {
                eff.rdp_tolerance = r;
            }
            if let Some(rate) = ch_ov.max_events_per_beat {
                eff.max_events_per_beat = rate;
            }
        }
        if let Some(n_ov) = self.note_overrides.get(&key) {
            eff.bypass = n_ov.bypass;
            if let Some(d) = n_ov.min_pressure_delta {
                eff.min_pressure_delta = d;
            }
            if let Some(s) = n_ov.min_tick_spacing {
                eff.min_tick_spacing = s;
            }
            if let Some(r) = n_ov.rdp_tolerance {
                eff.rdp_tolerance = r;
            }
            if let Some(p) = n_ov.preserve_extrema {
                eff.preserve_extrema = p;
            }
        }
        eff
    }
}

#[derive(Debug, Clone, Copy)]
struct EffectiveKeyConfig {
    bypass: bool,
    mode: ThinFilterMode,
    min_pressure_delta: u32,
    min_tick_spacing: u64,
    max_hold_ticks: u64,
    rdp_tolerance: u32,
    max_events_per_beat: u32,
    hysteresis_band: u32,
    preserve_first_last: bool,
    preserve_extrema: bool,
    preserve_zero: bool,
    preserve_note_boundaries: bool,
    dedup_same_tick: bool,
    same_tick_policy: SameTickMergePolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThinFilterError {
    InvalidPpq {
        ppq: u64,
        min_ppq: u64,
        max_ppq: u64,
    },
    InvalidBpmMilli {
        bpm_milli: u64,
        min_bpm_milli: u64,
        max_bpm_milli: u64,
    },
    InvalidRateLimit {
        max_events_per_beat: u32,
    },
    ChannelOutOfRange {
        channel: u8,
    },
    NoteOutOfRange {
        note: u8,
    },
    PressureOutOfRange {
        value: u32,
        max_value: u32,
        resolution: PressureResolution,
    },
    MixedResolutionForKey {
        key: NoteKey,
        first: PressureResolution,
        found: PressureResolution,
    },
    InvalidNoteWindow {
        note_on_tick: u64,
        note_off_tick: u64,
    },
    SnapshotSchemaMismatch {
        expected: &'static str,
        actual: String,
    },
    SnapshotVersionMismatch {
        expected: u32,
        actual: u32,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl ThinFilterError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq {
                ppq,
                min_ppq,
                max_ppq,
            } => format!(
                "时间基准 PPQ={} 超出允许范围 {}..={}",
                ppq, min_ppq, max_ppq
            ),
            Self::InvalidBpmMilli {
                bpm_milli,
                min_bpm_milli,
                max_bpm_milli,
            } => format!(
                "速度值 {} 毫拍每分超出允许范围 {}..={}",
                bpm_milli, min_bpm_milli, max_bpm_milli
            ),
            Self::InvalidRateLimit {
                max_events_per_beat,
            } => format!(
                "速率限制模式下每拍最大事件数必须大于零，当前为 {}",
                max_events_per_beat
            ),
            Self::ChannelOutOfRange { channel } => {
                format!("MIDI 通道 {} 超出允许范围 0..=15", channel)
            }
            Self::NoteOutOfRange { note } => format!("MIDI 音符编号 {} 超出允许范围 0..=127", note),
            Self::PressureOutOfRange {
                value,
                max_value,
                resolution,
            } => format!(
                "压力值 {} 超出 {} 的上限 {}",
                value,
                resolution.label_zh(),
                max_value
            ),
            Self::MixedResolutionForKey { key, first, found } => format!(
                "通道 {} 音符 {} 混用了不同压力精度：基准为 {}，检测到 {}",
                key.channel,
                key.note,
                first.label_zh(),
                found.label_zh()
            ),
            Self::InvalidNoteWindow {
                note_on_tick,
                note_off_tick,
            } => format!(
                "音符时间窗无效：结束刻度 {} 早于起始刻度 {}",
                note_off_tick, note_on_tick
            ),
            Self::SnapshotSchemaMismatch { expected, actual } => {
                format!("快照格式标识不匹配：预期 {}，实际 {}", expected, actual)
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("快照版本不匹配：预期 {}，实际 {}", expected, actual)
            }
            Self::SnapshotChecksumMismatch { expected, actual } => format!(
                "快照校验和不匹配：预期 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
            Self::ArithmeticOverflow { context } => format!("{} 计算发生整数溢出", context),
        }
    }
}

impl fmt::Display for ThinFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for ThinFilterError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyThinMetrics {
    pub key: NoteKey,
    pub resolution: PressureResolution,
    pub input_count: usize,
    pub output_count: usize,
    pub dropped_count: usize,
    pub compression_ratio_bps: u32,
    pub max_linear_error: u32,
    pub mean_abs_error_milli: u64,
    pub rmse_milli: u64,
    pub peak_events_per_beat: u32,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinFilterStats {
    pub input_count: usize,
    pub output_count: usize,
    pub dropped_count: usize,
    pub dedup_merged_count: usize,
    pub compression_ratio_bps: u32,
    pub max_linear_error: u32,
    pub mean_abs_error_milli: u64,
    pub rmse_milli: u64,
    pub estimated_midi1_bytes_saved: usize,
    pub estimated_peak_events_per_sec: u32,
    pub per_key_metrics: BTreeMap<NoteKey, KeyThinMetrics>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinFilterResult {
    pub kept_events: Vec<AftertouchEvent>,
    pub stats: ThinFilterStats,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinFilterAuditReport {
    pub passed: bool,
    pub health_score_bps: u32,
    pub warnings_zh: Vec<String>,
    pub max_linear_error: u32,
    pub estimated_peak_events_per_sec: u32,
    pub compression_ratio_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinFilterDiff {
    pub output_count_delta: i64,
    pub compression_bps_delta: i64,
    pub max_error_delta: i64,
    pub bytes_saved_delta: i64,
    pub only_in_left_count: usize,
    pub only_in_right_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinFilterSnapshot {
    pub schema: String,
    pub version: u32,
    pub ppq: u64,
    pub bpm_milli: u64,
    pub mode: ThinFilterMode,
    pub input_count: usize,
    pub output_count: usize,
    pub compression_ratio_bps: u32,
    pub max_linear_error: u32,
    pub kept_events: Vec<AftertouchEvent>,
    pub checksum: u64,
}

pub struct PolyphonicAftertouchThinFilter {
    config: ThinFilterConfig,
}

impl PolyphonicAftertouchThinFilter {
    pub fn new(config: ThinFilterConfig) -> Result<Self, ThinFilterError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn from_preset(preset: ThinFilterPreset) -> Self {
        Self {
            config: preset.build_config(),
        }
    }

    pub fn config(&self) -> &ThinFilterConfig {
        &self.config
    }

    pub fn filter_stream(
        &self,
        events: &[AftertouchEvent],
        note_windows: &[ActiveNoteWindow],
    ) -> Result<ThinFilterResult, ThinFilterError> {
        self.config.validate()?;

        let mut window_map: BTreeMap<NoteKey, Vec<ActiveNoteWindow>> = BTreeMap::new();
        for window in note_windows {
            window.validate()?;
            window_map
                .entry(window.note_key())
                .or_default()
                .push(*window);
        }

        let mut grouped: BTreeMap<NoteKey, Vec<AftertouchEvent>> = BTreeMap::new();
        for event in events {
            event.validate()?;
            grouped.entry(event.note_key()).or_default().push(*event);
        }

        let mut all_kept: Vec<AftertouchEvent> = Vec::new();
        let mut per_key_metrics: BTreeMap<NoteKey, KeyThinMetrics> = BTreeMap::new();
        let mut total_dedup_merged: usize = 0;
        let mut total_input_error_sum: u128 = 0;
        let mut total_input_sq_error_sum: u128 = 0;
        let mut total_evaluated_points: u128 = 0;
        let mut global_max_error: u32 = 0;
        let mut global_peak_per_beat: u32 = 0;

        for (key, mut key_events) in grouped {
            key_events.sort_by_key(|ev| (ev.tick, ev.seq));

            let resolution = key_events[0].resolution;
            for ev in &key_events {
                if ev.resolution != resolution {
                    return Err(ThinFilterError::MixedResolutionForKey {
                        key,
                        first: resolution,
                        found: ev.resolution,
                    });
                }
            }

            let raw_input_count = key_events.len();
            let eff = self.config.effective_for_key(key);

            let (normalized, merged_here) = if !eff.bypass && eff.dedup_same_tick {
                merge_same_tick_events(&key_events, eff.same_tick_policy)
            } else {
                (key_events.clone(), 0)
            };
            total_dedup_merged += merged_here;

            let windows = window_map.get(&key).map(Vec::as_slice).unwrap_or(&[]);
            let kept = if eff.bypass {
                normalized.clone()
            } else {
                thin_single_key_events(&normalized, windows, &eff, self.config.ppq)
            };

            let (key_max_err, key_sum_err, key_sq_err) = compute_curve_errors(&key_events, &kept);
            let key_count_u128 = u128::try_from(raw_input_count).unwrap_or(0);
            total_input_error_sum += key_sum_err;
            total_input_sq_error_sum += key_sq_err;
            total_evaluated_points += key_count_u128;
            if key_max_err > global_max_error {
                global_max_error = key_max_err;
            }

            let key_peak_per_beat = compute_peak_events_per_beat(&kept, self.config.ppq);
            if key_peak_per_beat > global_peak_per_beat {
                global_peak_per_beat = key_peak_per_beat;
            }

            let dropped = raw_input_count.saturating_sub(kept.len());
            let compression_bps = compute_compression_bps(raw_input_count, kept.len());
            let mean_abs_milli = compute_mean_abs_milli(key_sum_err, key_count_u128);
            let rmse_milli = compute_rmse_milli(key_sq_err, key_count_u128);

            per_key_metrics.insert(
                key,
                KeyThinMetrics {
                    key,
                    resolution,
                    input_count: raw_input_count,
                    output_count: kept.len(),
                    dropped_count: dropped,
                    compression_ratio_bps: compression_bps,
                    max_linear_error: key_max_err,
                    mean_abs_error_milli: mean_abs_milli,
                    rmse_milli,
                    peak_events_per_beat: key_peak_per_beat,
                    bypassed: eff.bypass,
                },
            );

            all_kept.extend(kept);
        }

        all_kept.sort_by_key(|ev| (ev.tick, ev.channel, ev.note, ev.seq));

        let input_count = events.len();
        let output_count = all_kept.len();
        let dropped_count = input_count.saturating_sub(output_count);
        let compression_ratio_bps = compute_compression_bps(input_count, output_count);
        let mean_abs_error_milli =
            compute_mean_abs_milli(total_input_error_sum, total_evaluated_points);
        let rmse_milli = compute_rmse_milli(total_input_sq_error_sum, total_evaluated_points);
        let estimated_midi1_bytes_saved = dropped_count.saturating_mul(MIDI1_POLY_AT_BYTES);
        let estimated_peak_events_per_sec =
            compute_peak_events_per_sec(&all_kept, self.config.ppq, self.config.bpm_milli);

        let stats = ThinFilterStats {
            input_count,
            output_count,
            dropped_count,
            dedup_merged_count: total_dedup_merged,
            compression_ratio_bps,
            max_linear_error: global_max_error,
            mean_abs_error_milli,
            rmse_milli,
            estimated_midi1_bytes_saved,
            estimated_peak_events_per_sec,
            per_key_metrics,
        };

        let fingerprint = compute_result_fingerprint(&self.config, &all_kept, &stats);
        Ok(ThinFilterResult {
            kept_events: all_kept,
            stats,
            fingerprint,
        })
    }

    pub fn build_snapshot(&self, result: &ThinFilterResult) -> ThinFilterSnapshot {
        let checksum = compute_snapshot_checksum(
            SNAPSHOT_SCHEMA_TAG,
            SNAPSHOT_VERSION,
            self.config.ppq,
            self.config.bpm_milli,
            self.config.mode,
            result.stats.input_count,
            result.stats.output_count,
            result.stats.compression_ratio_bps,
            result.stats.max_linear_error,
            &result.kept_events,
        );
        ThinFilterSnapshot {
            schema: SNAPSHOT_SCHEMA_TAG.to_string(),
            version: SNAPSHOT_VERSION,
            ppq: self.config.ppq,
            bpm_milli: self.config.bpm_milli,
            mode: self.config.mode,
            input_count: result.stats.input_count,
            output_count: result.stats.output_count,
            compression_ratio_bps: result.stats.compression_ratio_bps,
            max_linear_error: result.stats.max_linear_error,
            kept_events: result.kept_events.clone(),
            checksum,
        }
    }
}

pub fn verify_snapshot_integrity(snapshot: &ThinFilterSnapshot) -> Result<(), ThinFilterError> {
    if snapshot.schema != SNAPSHOT_SCHEMA_TAG {
        return Err(ThinFilterError::SnapshotSchemaMismatch {
            expected: SNAPSHOT_SCHEMA_TAG,
            actual: snapshot.schema.clone(),
        });
    }
    if snapshot.version != SNAPSHOT_VERSION {
        return Err(ThinFilterError::SnapshotVersionMismatch {
            expected: SNAPSHOT_VERSION,
            actual: snapshot.version,
        });
    }
    for event in &snapshot.kept_events {
        event.validate()?;
    }
    let expected = compute_snapshot_checksum(
        &snapshot.schema,
        snapshot.version,
        snapshot.ppq,
        snapshot.bpm_milli,
        snapshot.mode,
        snapshot.input_count,
        snapshot.output_count,
        snapshot.compression_ratio_bps,
        snapshot.max_linear_error,
        &snapshot.kept_events,
    );
    if expected != snapshot.checksum {
        return Err(ThinFilterError::SnapshotChecksumMismatch {
            expected,
            actual: snapshot.checksum,
        });
    }
    Ok(())
}

pub fn audit_result(
    result: &ThinFilterResult,
    max_allowed_error: u32,
    max_events_per_sec: u32,
) -> ThinFilterAuditReport {
    let mut warnings_zh: Vec<String> = Vec::new();
    let mut penalty_bps: u32 = 0;

    if result.stats.max_linear_error > max_allowed_error {
        warnings_zh.push(format!(
            "最大线性逼近误差 {} 超过阈值 {}",
            result.stats.max_linear_error, max_allowed_error
        ));
        let excess = result
            .stats
            .max_linear_error
            .saturating_sub(max_allowed_error);
        penalty_bps =
            penalty_bps.saturating_add(2_000_u32.saturating_add(excess.saturating_mul(200)));
    }

    if max_events_per_sec > 0 && result.stats.estimated_peak_events_per_sec > max_events_per_sec {
        warnings_zh.push(format!(
            "峰值事件速率 {} 次每秒超过预算 {}",
            result.stats.estimated_peak_events_per_sec, max_events_per_sec
        ));
        penalty_bps = penalty_bps.saturating_add(2_500);
    }

    if result.stats.input_count > 0 && result.stats.output_count == 0 {
        warnings_zh.push("非空输入经过抽稀后输出为空，可能导致表情丢失".to_string());
        penalty_bps = penalty_bps.saturating_add(5_000);
    }

    let health_score_bps = BASIS_POINTS_FULL.saturating_sub(penalty_bps.min(BASIS_POINTS_FULL));
    let passed = warnings_zh.is_empty();

    ThinFilterAuditReport {
        passed,
        health_score_bps,
        warnings_zh,
        max_linear_error: result.stats.max_linear_error,
        estimated_peak_events_per_sec: result.stats.estimated_peak_events_per_sec,
        compression_ratio_bps: result.stats.compression_ratio_bps,
    }
}

pub fn diff_results(left: &ThinFilterResult, right: &ThinFilterResult) -> ThinFilterDiff {
    let left_set: BTreeSet<(u64, u8, u8, u64, u32)> = left
        .kept_events
        .iter()
        .map(|ev| (ev.tick, ev.channel, ev.note, ev.seq, ev.pressure))
        .collect();
    let right_set: BTreeSet<(u64, u8, u8, u64, u32)> = right
        .kept_events
        .iter()
        .map(|ev| (ev.tick, ev.channel, ev.note, ev.seq, ev.pressure))
        .collect();

    let only_in_left_count = left_set.difference(&right_set).count();
    let only_in_right_count = right_set.difference(&left_set).count();

    let output_count_delta = i64::try_from(right.stats.output_count).unwrap_or(0)
        - i64::try_from(left.stats.output_count).unwrap_or(0);
    let compression_bps_delta =
        i64::from(right.stats.compression_ratio_bps) - i64::from(left.stats.compression_ratio_bps);
    let max_error_delta =
        i64::from(right.stats.max_linear_error) - i64::from(left.stats.max_linear_error);
    let bytes_saved_delta = i64::try_from(right.stats.estimated_midi1_bytes_saved).unwrap_or(0)
        - i64::try_from(left.stats.estimated_midi1_bytes_saved).unwrap_or(0);

    ThinFilterDiff {
        output_count_delta,
        compression_bps_delta,
        max_error_delta,
        bytes_saved_delta,
        only_in_left_count,
        only_in_right_count,
    }
}

pub fn render_summary_zh(result: &ThinFilterResult) -> String {
    let s = &result.stats;
    format!(
        "复音触后抽稀报告：输入 {} 条，保留 {} 条，丢弃 {} 条（同刻合并 {} 条），抽稀率 {:.2}%，最大误差 {}，平均绝对误差 {:.3}，均方根误差 {:.3}，预计节省 MIDI 1.0 字节 {} B，峰值速率 {} 次每秒，指纹 {:#018x}",
        s.input_count,
        s.output_count,
        s.dropped_count,
        s.dedup_merged_count,
        f64::from(s.compression_ratio_bps) / 100.0,
        s.max_linear_error,
        (s.mean_abs_error_milli as f64) / 1000.0,
        (s.rmse_milli as f64) / 1000.0,
        s.estimated_midi1_bytes_saved,
        s.estimated_peak_events_per_sec,
        result.fingerprint
    )
}

fn merge_same_tick_events(
    events: &[AftertouchEvent],
    policy: SameTickMergePolicy,
) -> (Vec<AftertouchEvent>, usize) {
    if events.len() <= 1 {
        return (events.to_vec(), 0);
    }
    let mut out: Vec<AftertouchEvent> = Vec::with_capacity(events.len());
    let mut merged_count: usize = 0;
    let mut idx = 0usize;
    while idx < events.len() {
        let tick = events[idx].tick;
        let mut end = idx + 1;
        while end < events.len() && events[end].tick == tick {
            end += 1;
        }
        let slice = &events[idx..end];
        if slice.len() == 1 {
            out.push(slice[0]);
        } else {
            merged_count += slice.len() - 1;
            let chosen = match policy {
                SameTickMergePolicy::KeepLast => slice[slice.len() - 1],
                SameTickMergePolicy::KeepMax => {
                    let mut best = slice[0];
                    for ev in &slice[1..] {
                        if ev.pressure >= best.pressure {
                            best = *ev;
                        }
                    }
                    best
                }
                SameTickMergePolicy::KeepAverage => {
                    let sum: u128 = slice.iter().map(|ev| u128::from(ev.pressure)).sum();
                    let count = u128::try_from(slice.len()).unwrap_or(1);
                    let avg = (sum + count / 2) / count;
                    let mut last = slice[slice.len() - 1];
                    last.pressure = u32::try_from(avg).unwrap_or(last.resolution.max_value());
                    last
                }
            };
            out.push(chosen);
        }
        idx = end;
    }
    (out, merged_count)
}

fn thin_single_key_events(
    events: &[AftertouchEvent],
    windows: &[ActiveNoteWindow],
    cfg: &EffectiveKeyConfig,
    ppq: u64,
) -> Vec<AftertouchEvent> {
    if events.is_empty() {
        return Vec::new();
    }
    if events.len() == 1 {
        return events.to_vec();
    }

    let forced_indices = collect_forced_indices(events, windows, cfg);
    let mode_indices = match cfg.mode {
        ThinFilterMode::RamerDouglasPeucker => {
            rdp_simplify_indices(events, cfg.rdp_tolerance, &forced_indices)
        }
        ThinFilterMode::RateLimited => rate_limited_indices(events, cfg, ppq, &forced_indices),
        ThinFilterMode::DeltaThreshold
        | ThinFilterMode::MinTickSpacing
        | ThinFilterMode::HybridDeltaOrTime
        | ThinFilterMode::HybridDeltaAndTime => {
            streaming_thin_indices(events, cfg, &forced_indices)
        }
    };

    let mut result: Vec<AftertouchEvent> = Vec::with_capacity(mode_indices.len());
    for idx in mode_indices {
        if let Some(ev) = events.get(idx) {
            result.push(*ev);
        }
    }
    result
}

fn collect_forced_indices(
    events: &[AftertouchEvent],
    windows: &[ActiveNoteWindow],
    cfg: &EffectiveKeyConfig,
) -> BTreeSet<usize> {
    let mut forced: BTreeSet<usize> = BTreeSet::new();
    let len = events.len();
    if cfg.preserve_first_last && len > 0 {
        forced.insert(0);
        forced.insert(len - 1);
    }
    if cfg.preserve_zero {
        for (idx, ev) in events.iter().enumerate() {
            if ev.pressure == 0 {
                forced.insert(idx);
            }
        }
    }
    if cfg.preserve_extrema && len >= 3 {
        for idx in 1..(len - 1) {
            let prev = events[idx - 1].pressure;
            let curr = events[idx].pressure;
            let next = events[idx + 1].pressure;
            let is_peak = curr > prev && curr >= next;
            let is_trough = curr < prev && curr <= next;
            if is_peak || is_trough {
                forced.insert(idx);
            }
        }
    }
    if cfg.preserve_note_boundaries && !windows.is_empty() {
        for win in windows {
            if let Some(start_idx) = closest_event_index(events, win.note_on_tick) {
                forced.insert(start_idx);
            }
            if let Some(end_idx) = closest_event_index(events, win.note_off_tick) {
                forced.insert(end_idx);
            }
        }
    }
    forced
}

fn closest_event_index(events: &[AftertouchEvent], target_tick: u64) -> Option<usize> {
    if events.is_empty() {
        return None;
    }
    let pos = events.partition_point(|ev| ev.tick < target_tick);
    if pos == 0 {
        return Some(0);
    }
    if pos >= events.len() {
        return Some(events.len() - 1);
    }
    let before_dist = target_tick.saturating_sub(events[pos - 1].tick);
    let after_dist = events[pos].tick.saturating_sub(target_tick);
    if before_dist <= after_dist {
        Some(pos - 1)
    } else {
        Some(pos)
    }
}

fn streaming_thin_indices(
    events: &[AftertouchEvent],
    cfg: &EffectiveKeyConfig,
    forced: &BTreeSet<usize>,
) -> Vec<usize> {
    let mut kept: BTreeSet<usize> = forced.clone();
    let mut last_kept: Option<AftertouchEvent> = None;

    for (idx, ev) in events.iter().enumerate() {
        if forced.contains(&idx) {
            last_kept = Some(*ev);
            continue;
        }
        let Some(prev) = last_kept else {
            kept.insert(idx);
            last_kept = Some(*ev);
            continue;
        };

        let delta_tick = ev.tick.saturating_sub(prev.tick);
        let delta_pressure = abs_diff_u32(ev.pressure, prev.pressure);
        let effective_delta_threshold = cfg.min_pressure_delta.saturating_add(cfg.hysteresis_band);

        let heartbeat_hit = cfg.max_hold_ticks > 0 && delta_tick >= cfg.max_hold_ticks;
        let delta_hit = delta_pressure >= effective_delta_threshold;
        let time_hit = delta_tick >= cfg.min_tick_spacing;

        let should_keep = if heartbeat_hit {
            true
        } else {
            match cfg.mode {
                ThinFilterMode::DeltaThreshold => {
                    delta_hit && (cfg.min_tick_spacing == 0 || time_hit)
                }
                ThinFilterMode::MinTickSpacing => time_hit,
                ThinFilterMode::HybridDeltaOrTime => delta_hit || time_hit,
                ThinFilterMode::HybridDeltaAndTime => delta_hit && time_hit,
                ThinFilterMode::RamerDouglasPeucker | ThinFilterMode::RateLimited => delta_hit,
            }
        };

        if should_keep {
            kept.insert(idx);
            last_kept = Some(*ev);
        }
    }

    kept.into_iter().collect()
}

fn rdp_simplify_indices(
    events: &[AftertouchEvent],
    tolerance: u32,
    forced: &BTreeSet<usize>,
) -> Vec<usize> {
    let len = events.len();
    if len <= 2 {
        return (0..len).collect();
    }

    let mut kept: BTreeSet<usize> = forced.clone();
    kept.insert(0);
    kept.insert(len - 1);

    let tol_u128 = u128::from(tolerance);
    let mut stack: Vec<(usize, usize)> = vec![(0, len - 1)];

    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let mut max_err: u128 = 0;
        let mut split_idx: usize = start;

        let t0 = events[start].tick;
        let p0 = events[start].pressure;
        let t1 = events[end].tick;
        let p1 = events[end].pressure;

        for (offset, ev) in events[(start + 1)..end].iter().enumerate() {
            let idx = start + 1 + offset;
            let err = vertical_linear_error_rounded(t0, p0, t1, p1, ev.tick, ev.pressure);
            if err > max_err {
                max_err = err;
                split_idx = idx;
            }
        }

        if max_err > tol_u128 && split_idx > start && split_idx < end {
            kept.insert(split_idx);
            stack.push((start, split_idx));
            stack.push((split_idx, end));
        }
    }

    kept.into_iter().collect()
}

fn rate_limited_indices(
    events: &[AftertouchEvent],
    cfg: &EffectiveKeyConfig,
    ppq: u64,
    forced: &BTreeSet<usize>,
) -> Vec<usize> {
    let mut kept: BTreeSet<usize> = forced.clone();
    let max_per_beat = cfg.max_events_per_beat.max(1) as usize;
    let mut bucket_counts: BTreeMap<u64, usize> = BTreeMap::new();

    for &idx in forced {
        if let Some(ev) = events.get(idx) {
            let bucket = ev.tick / ppq;
            *bucket_counts.entry(bucket).or_insert(0) += 1;
        }
    }

    let mut last_kept: Option<AftertouchEvent> = None;
    for (idx, ev) in events.iter().enumerate() {
        if forced.contains(&idx) {
            last_kept = Some(*ev);
            continue;
        }
        let bucket = ev.tick / ppq;
        let used = bucket_counts.get(&bucket).copied().unwrap_or(0);
        if used >= max_per_beat {
            continue;
        }
        let Some(prev) = last_kept else {
            kept.insert(idx);
            *bucket_counts.entry(bucket).or_insert(0) += 1;
            last_kept = Some(*ev);
            continue;
        };

        let delta_tick = ev.tick.saturating_sub(prev.tick);
        let delta_pressure = abs_diff_u32(ev.pressure, prev.pressure);
        let threshold = cfg.min_pressure_delta.saturating_add(cfg.hysteresis_band);
        let heartbeat_hit = cfg.max_hold_ticks > 0 && delta_tick >= cfg.max_hold_ticks;

        if heartbeat_hit || (delta_pressure >= threshold && delta_tick >= cfg.min_tick_spacing) {
            kept.insert(idx);
            *bucket_counts.entry(bucket).or_insert(0) += 1;
            last_kept = Some(*ev);
        }
    }

    kept.into_iter().collect()
}

fn vertical_linear_error_rounded(t0: u64, p0: u32, t1: u64, p1: u32, t: u64, p: u32) -> u128 {
    if t1 <= t0 {
        return u128::from(abs_diff_u32(p, p1));
    }
    let dt = u128::from(t1 - t0);
    let pos = u128::from(t.saturating_sub(t0));
    let p0_i = i128::from(p0);
    let p1_i = i128::from(p1);
    let dp = p1_i - p0_i;
    let dt_i = i128::try_from(dt).unwrap_or(1);
    let pos_i = i128::try_from(pos).unwrap_or(0);
    let interp_num = p0_i * dt_i + dp * pos_i;
    let actual_num = i128::from(p) * dt_i;
    let abs_num = (actual_num - interp_num).unsigned_abs();
    (abs_num + dt / 2) / dt
}

fn interpolate_pressure(kept: &[AftertouchEvent], tick: u64) -> u32 {
    if kept.is_empty() {
        return 0;
    }
    if kept.len() == 1 || tick <= kept[0].tick {
        return kept[0].pressure;
    }
    let last_idx = kept.len() - 1;
    if tick >= kept[last_idx].tick {
        return kept[last_idx].pressure;
    }
    let pos = kept.partition_point(|ev| ev.tick < tick);
    if pos < kept.len() && kept[pos].tick == tick {
        return kept[pos].pressure;
    }
    let left = kept[pos - 1];
    let right = kept[pos];
    if right.tick <= left.tick {
        return right.pressure;
    }
    let dt = i128::from(right.tick - left.tick);
    let offset = i128::from(tick - left.tick);
    let p0 = i128::from(left.pressure);
    let p1 = i128::from(right.pressure);
    let num = p0 * dt + (p1 - p0) * offset;
    let rounded = if num >= 0 {
        (num + dt / 2) / dt
    } else {
        (num - dt / 2) / dt
    };
    u32::try_from(rounded.max(0)).unwrap_or(0)
}

fn compute_curve_errors(
    original: &[AftertouchEvent],
    kept: &[AftertouchEvent],
) -> (u32, u128, u128) {
    let mut max_err: u32 = 0;
    let mut sum_err: u128 = 0;
    let mut sq_err: u128 = 0;

    for ev in original {
        let approx = interpolate_pressure(kept, ev.tick);
        let diff = abs_diff_u32(ev.pressure, approx);
        if diff > max_err {
            max_err = diff;
        }
        let d128 = u128::from(diff);
        sum_err = sum_err.saturating_add(d128);
        sq_err = sq_err.saturating_add(d128.saturating_mul(d128));
    }
    (max_err, sum_err, sq_err)
}

fn compute_compression_bps(input_count: usize, output_count: usize) -> u32 {
    if input_count == 0 {
        return 0;
    }
    let dropped = input_count.saturating_sub(output_count);
    let num = u128::try_from(dropped).unwrap_or(0) * u128::from(BASIS_POINTS_FULL);
    let denom = u128::try_from(input_count).unwrap_or(1);
    let rounded = (num + denom / 2) / denom;
    u32::try_from(rounded).unwrap_or(BASIS_POINTS_FULL)
}

fn compute_mean_abs_milli(sum_err: u128, count: u128) -> u64 {
    if count == 0 {
        return 0;
    }
    let num = sum_err.saturating_mul(1000);
    let val = (num + count / 2) / count;
    u64::try_from(val).unwrap_or(u64::MAX)
}

fn compute_rmse_milli(sq_err: u128, count: u128) -> u64 {
    if count == 0 {
        return 0;
    }
    let scaled_var = sq_err.saturating_mul(1_000_000) / count;
    let root = integer_sqrt_u128(scaled_var);
    u64::try_from(root).unwrap_or(u64::MAX)
}

fn integer_sqrt_u128(value: u128) -> u128 {
    if value <= 1 {
        return value;
    }
    let mut x0 = value;
    let mut x1 = (x0 + 1) >> 1;
    while x1 < x0 {
        x0 = x1;
        x1 = (x0 + value / x0) >> 1;
    }
    x0
}

fn compute_peak_events_per_beat(events: &[AftertouchEvent], ppq: u64) -> u32 {
    if events.is_empty() || ppq == 0 {
        return 0;
    }
    let mut peak: usize = 0;
    let mut left: usize = 0;
    for right in 0..events.len() {
        while events[right].tick.saturating_sub(events[left].tick) >= ppq {
            left += 1;
        }
        let window_count = right + 1 - left;
        if window_count > peak {
            peak = window_count;
        }
    }
    u32::try_from(peak).unwrap_or(u32::MAX)
}

fn compute_peak_events_per_sec(events: &[AftertouchEvent], ppq: u64, bpm_milli: u64) -> u32 {
    if events.is_empty() || ppq == 0 || bpm_milli == 0 {
        return 0;
    }
    let ticks_per_sec = u128::from(ppq) * u128::from(bpm_milli) / 60_000_u128;
    let window_ticks = u64::try_from(ticks_per_sec.max(1)).unwrap_or(ppq);
    let mut peak: usize = 0;
    let mut left: usize = 0;
    for right in 0..events.len() {
        while events[right].tick.saturating_sub(events[left].tick) >= window_ticks {
            left += 1;
        }
        let window_count = right + 1 - left;
        if window_count > peak {
            peak = window_count;
        }
    }
    u32::try_from(peak).unwrap_or(u32::MAX)
}

fn abs_diff_u32(a: u32, b: u32) -> u32 {
    a.abs_diff(b)
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_u32(hash: &mut u64, value: u32) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_u8(hash: &mut u64, value: u8) {
    fnv1a_update_bytes(hash, &[value]);
}

fn resolution_tag(resolution: PressureResolution) -> u8 {
    match resolution {
        PressureResolution::Midi7Bit => 1,
        PressureResolution::Midi14Bit => 2,
        PressureResolution::UmpNormPpm => 3,
    }
}

fn mode_tag(mode: ThinFilterMode) -> u8 {
    match mode {
        ThinFilterMode::DeltaThreshold => 1,
        ThinFilterMode::MinTickSpacing => 2,
        ThinFilterMode::HybridDeltaOrTime => 3,
        ThinFilterMode::HybridDeltaAndTime => 4,
        ThinFilterMode::RamerDouglasPeucker => 5,
        ThinFilterMode::RateLimited => 6,
    }
}

fn compute_result_fingerprint(
    config: &ThinFilterConfig,
    kept_events: &[AftertouchEvent],
    stats: &ThinFilterStats,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, SNAPSHOT_SCHEMA_TAG.as_bytes());
    fnv1a_update_u64(&mut hash, config.ppq);
    fnv1a_update_u64(&mut hash, config.bpm_milli);
    fnv1a_update_u8(&mut hash, mode_tag(config.mode));
    fnv1a_update_u32(&mut hash, config.min_pressure_delta);
    fnv1a_update_u64(&mut hash, config.min_tick_spacing);
    fnv1a_update_u64(&mut hash, config.max_hold_ticks);
    fnv1a_update_u32(&mut hash, config.rdp_tolerance);
    fnv1a_update_u32(&mut hash, config.max_events_per_beat);
    fnv1a_update_u64(&mut hash, u64::try_from(stats.input_count).unwrap_or(0));
    fnv1a_update_u64(&mut hash, u64::try_from(stats.output_count).unwrap_or(0));
    fnv1a_update_u32(&mut hash, stats.compression_ratio_bps);
    fnv1a_update_u32(&mut hash, stats.max_linear_error);
    for ev in kept_events {
        fnv1a_update_u64(&mut hash, ev.tick);
        fnv1a_update_u8(&mut hash, ev.channel);
        fnv1a_update_u8(&mut hash, ev.note);
        fnv1a_update_u32(&mut hash, ev.pressure);
        fnv1a_update_u8(&mut hash, resolution_tag(ev.resolution));
        fnv1a_update_u64(&mut hash, ev.seq);
    }
    hash
}

fn compute_snapshot_checksum(
    schema: &str,
    version: u32,
    ppq: u64,
    bpm_milli: u64,
    mode: ThinFilterMode,
    input_count: usize,
    output_count: usize,
    compression_ratio_bps: u32,
    max_linear_error: u32,
    kept_events: &[AftertouchEvent],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, schema.as_bytes());
    fnv1a_update_u32(&mut hash, version);
    fnv1a_update_u64(&mut hash, ppq);
    fnv1a_update_u64(&mut hash, bpm_milli);
    fnv1a_update_u8(&mut hash, mode_tag(mode));
    fnv1a_update_u64(&mut hash, u64::try_from(input_count).unwrap_or(0));
    fnv1a_update_u64(&mut hash, u64::try_from(output_count).unwrap_or(0));
    fnv1a_update_u32(&mut hash, compression_ratio_bps);
    fnv1a_update_u32(&mut hash, max_linear_error);
    for ev in kept_events {
        fnv1a_update_u64(&mut hash, ev.tick);
        fnv1a_update_u8(&mut hash, ev.channel);
        fnv1a_update_u8(&mut hash, ev.note);
        fnv1a_update_u32(&mut hash, ev.pressure);
        fnv1a_update_u8(&mut hash, resolution_tag(ev.resolution));
        fnv1a_update_u64(&mut hash, ev.seq);
    }
    hash
}

#[cfg(test)]
mod tests;
