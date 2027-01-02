use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 12.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MIN_STEREO_WIDTH: f64 = 0.0;
const MAX_STEREO_WIDTH: f64 = 2.0;
const MIN_FREQ_HZ: f64 = 20.0;
const MAX_FREQ_HZ: f64 = 20000.0;
const MIN_EQ_GAIN_DB: f64 = -24.0;
const MAX_EQ_GAIN_DB: f64 = 24.0;
const MIN_EQ_Q: f64 = 0.1;
const MAX_EQ_Q: f64 = 20.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPS_DEFAULT_DB: f64 = 1e-4;
const EPS_DEFAULT_PAN: f64 = 1e-4;
const EPS_DEFAULT_NORM: f64 = 1e-5;
const EPS_DEFAULT_FREQ: f64 = 1e-2;
const EPS_DEFAULT_Q: f64 = 1e-3;
const EPS_DEFAULT_TEMPO: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub enum SnapshotSpecError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidNumericValue {
        field: &'static str,
        value: f64,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    MissingTrack {
        track_id: String,
    },
    MissingBus {
        bus_id: String,
    },
    MissingSnapshot {
        snapshot_id: String,
    },
    DuplicateSnapshot {
        snapshot_id: String,
    },
    DuplicateTrack {
        track_id: String,
    },
    DuplicateBus {
        bus_id: String,
    },
    SampleRateMismatch {
        source_hz: u32,
        target_hz: u32,
    },
    InvalidSampleRate {
        value_hz: u32,
    },
    InvalidCrossfadeLength {
        samples: usize,
    },
    InvalidDcCoeff {
        coeff: f64,
    },
    BufferLengthMismatch {
        input_a: usize,
        input_b: usize,
        output: usize,
    },
    PatchFingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    PatchConflict {
        path: String,
        reason: String,
    },
    InvalidSlotOperation {
        reason: String,
    },
    InvalidTolerance {
        field: &'static str,
        value: f64,
    },
    InvalidMetadata {
        field: &'static str,
        reason: String,
    },
    DebounceActive {
        remaining_samples: usize,
    },
}

impl fmt::Display for SnapshotSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空：{field}")
            }
            Self::InvalidNumericValue { field, value } => {
                write!(f, "数值字段非有限实数：{field}={value}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "数值超出允许范围：{field}={value}，允许区间为 [{min}, {max}]"
                )
            }
            Self::MissingTrack { track_id } => {
                write!(f, "未找到指定轨道：{track_id}")
            }
            Self::MissingBus { bus_id } => {
                write!(f, "未找到指定总线：{bus_id}")
            }
            Self::MissingSnapshot { snapshot_id } => {
                write!(f, "未找到指定快照：{snapshot_id}")
            }
            Self::DuplicateSnapshot { snapshot_id } => {
                write!(f, "快照标识已存在：{snapshot_id}")
            }
            Self::DuplicateTrack { track_id } => {
                write!(f, "轨道标识重复：{track_id}")
            }
            Self::DuplicateBus { bus_id } => {
                write!(f, "总线标识重复：{bus_id}")
            }
            Self::SampleRateMismatch {
                source_hz,
                target_hz,
            } => {
                write!(
                    f,
                    "采样率不一致：源快照 {source_hz} Hz，目标快照 {target_hz} Hz"
                )
            }
            Self::InvalidSampleRate { value_hz } => {
                write!(f, "采样率非法：{value_hz} Hz，必须位于 [8000, 384000]")
            }
            Self::InvalidCrossfadeLength { samples } => {
                write!(f, "交叉淡化采样数非法：{samples}，必须大于 0")
            }
            Self::InvalidDcCoeff { coeff } => {
                write!(f, "直流消除系数非法：{coeff}，必须位于 (0.9, 0.99999)")
            }
            Self::BufferLengthMismatch {
                input_a,
                input_b,
                output,
            } => {
                write!(
                    f,
                    "立体声缓冲区长度不一致：A={input_a}，B={input_b}，输出={output}"
                )
            }
            Self::PatchFingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "补丁基准指纹不匹配：预期 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::PatchConflict { path, reason } => {
                write!(f, "补丁合并或应用冲突：{path}，原因：{reason}")
            }
            Self::InvalidSlotOperation { reason } => {
                write!(f, "插槽操作非法：{reason}")
            }
            Self::InvalidTolerance { field, value } => {
                write!(f, "容差阈值非法：{field}={value}，必须为非负有限实数")
            }
            Self::InvalidMetadata { field, reason } => {
                write!(f, "会话元数据非法：{field}，原因：{reason}")
            }
            Self::DebounceActive { remaining_samples } => {
                write!(f, "切换防抖冷却尚未结束，剩余 {remaining_samples} 采样")
            }
        }
    }
}

impl Error for SnapshotSpecError {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(String);

impl SnapshotId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SnapshotSpecError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier {
                field: "snapshot_id",
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(String);

impl TrackId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SnapshotSpecError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier { field: "track_id" });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(String);

impl BusId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SnapshotSpecError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier { field: "bus_id" });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(String);

impl ParamId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SnapshotSpecError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier { field: "param_id" });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendSlotIndex(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InsertSlotIndex(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Instrument,
    Aux,
    Group,
    Vca,
    Master,
}

impl TrackKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::Aux => "辅助轨",
            Self::Group => "编组轨",
            Self::Vca => "控制编组轨",
            Self::Master => "主总线轨",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanMode {
    StereoBalance,
    DualPan,
    MidSide,
    SurroundLcr,
}

impl PanMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoBalance => "立体声平衡",
            Self::DualPan => "双声道独立声像",
            Self::MidSide => "中侧声像",
            Self::SurroundLcr => "三声道环绕",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendTapPoint {
    PreFader,
    PrePan,
    PostFader,
    PostPan,
}

impl SendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PrePan => "声像前",
            Self::PostFader => "推子后",
            Self::PostPan => "声像后",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolarityState {
    Normal,
    Inverted,
}

impl PolarityState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正相",
            Self::Inverted => "反相",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComparisonSlot {
    SlotA,
    SlotB,
}

impl ComparisonSlot {
    pub fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SlotA => "槽位 A",
            Self::SlotB => "槽位 B",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    CosineHalf,
}

impl CrossfadeCurve {
    pub fn weights(self, progress: f64) -> (f64, f64) {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * (PI * 0.5);
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let smooth = t * t * (3.0 - 2.0 * t);
                (1.0 - smooth, smooth)
            }
            Self::CosineHalf => {
                let w_to = 0.5 * (1.0 - (PI * t).cos());
                (1.0 - w_to, w_to)
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性淡化",
            Self::EqualPower => "等功率淡化",
            Self::SCurve => "S 型平滑淡化",
            Self::CosineHalf => "半余弦淡化",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchPhase {
    Idle,
    Crossfading,
    SwitchingCommit,
    Settled,
}

impl SwitchPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Crossfading => "交叉淡化中",
            Self::SwitchingCommit => "状态提交中",
            Self::Settled => "已稳定",
        }
    }
}

fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), SnapshotSpecError> {
    if !value.is_finite() {
        return Err(SnapshotSpecError::InvalidNumericValue { field, value });
    }
    if value < min || value > max {
        return Err(SnapshotSpecError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn validate_non_negative(field: &'static str, value: f64) -> Result<(), SnapshotSpecError> {
    if !value.is_finite() || value < 0.0 {
        return Err(SnapshotSpecError::InvalidTolerance { field, value });
    }
    Ok(())
}

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn db_to_linear(db: f64) -> f64 {
    if db <= MIN_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

struct Hasher {
    state: u64,
}

impl Hasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_str(&mut self, text: &str) {
        self.write_bytes(&(text.len() as u64).to_le_bytes());
        self.write_bytes(text.as_bytes());
    }

    fn write_bool(&mut self, value: bool) {
        self.write_bytes(&[u8::from(value)]);
    }

    fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_f64(&mut self, value: f64) {
        let normalized = if value == 0.0 { 0.0_f64 } else { value };
        self.write_bytes(&normalized.to_bits().to_le_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanSnapshot {
    pub mode: PanMode,
    pub pan_main: f64,
    pub pan_left: f64,
    pub pan_right: f64,
    pub stereo_width: f64,
    pub mid_side_ratio: f64,
    pub lfe_send_db: f64,
    pub divergence: f64,
}

impl Default for PanSnapshot {
    fn default() -> Self {
        Self {
            mode: PanMode::StereoBalance,
            pan_main: 0.0,
            pan_left: -1.0,
            pan_right: 1.0,
            stereo_width: 1.0,
            mid_side_ratio: 0.0,
            lfe_send_db: MIN_GAIN_DB,
            divergence: 0.0,
        }
    }
}

impl PanSnapshot {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_range("pan_main", self.pan_main, MIN_PAN, MAX_PAN)?;
        validate_range("pan_left", self.pan_left, MIN_PAN, MAX_PAN)?;
        validate_range("pan_right", self.pan_right, MIN_PAN, MAX_PAN)?;
        validate_range(
            "stereo_width",
            self.stereo_width,
            MIN_STEREO_WIDTH,
            MAX_STEREO_WIDTH,
        )?;
        validate_range("mid_side_ratio", self.mid_side_ratio, MIN_PAN, MAX_PAN)?;
        validate_range("lfe_send_db", self.lfe_send_db, MIN_GAIN_DB, MAX_GAIN_DB)?;
        validate_range("divergence", self.divergence, 0.0, 1.0)?;
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        let mode_code = match self.mode {
            PanMode::StereoBalance => 1_u16,
            PanMode::DualPan => 2_u16,
            PanMode::MidSide => 3_u16,
            PanMode::SurroundLcr => 4_u16,
        };
        hasher.write_u16(mode_code);
        hasher.write_f64(self.pan_main);
        hasher.write_f64(self.pan_left);
        hasher.write_f64(self.pan_right);
        hasher.write_f64(self.stereo_width);
        hasher.write_f64(self.mid_side_ratio);
        hasher.write_f64(self.lfe_send_db);
        hasher.write_f64(self.divergence);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FaderSnapshot {
    pub gain_db: f64,
    pub mute: bool,
    pub solo: bool,
    pub solo_safe: bool,
    pub polarity: PolarityState,
    pub trim_db: f64,
}

impl Default for FaderSnapshot {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            mute: false,
            solo: false,
            solo_safe: false,
            polarity: PolarityState::Normal,
            trim_db: 0.0,
        }
    }
}

impl FaderSnapshot {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_range("gain_db", self.gain_db, MIN_GAIN_DB, MAX_GAIN_DB)?;
        validate_range("trim_db", self.trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        Ok(())
    }

    pub fn effective_gain_linear(&self) -> f64 {
        if self.mute {
            return 0.0;
        }
        let total_db = (self.gain_db + self.trim_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        let sign = match self.polarity {
            PolarityState::Normal => 1.0,
            PolarityState::Inverted => -1.0,
        };
        sign * db_to_linear(total_db)
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_f64(self.gain_db);
        hasher.write_bool(self.mute);
        hasher.write_bool(self.solo);
        hasher.write_bool(self.solo_safe);
        let pol_code = match self.polarity {
            PolarityState::Normal => 0_u16,
            PolarityState::Inverted => 1_u16,
        };
        hasher.write_u16(pol_code);
        hasher.write_f64(self.trim_db);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SendSnapshot {
    pub slot_index: SendSlotIndex,
    pub target_bus_id: BusId,
    pub level_db: f64,
    pub pan: f64,
    pub tap_point: SendTapPoint,
    pub enabled: bool,
    pub follow_main_pan: bool,
}

impl SendSnapshot {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_range("send_level_db", self.level_db, MIN_GAIN_DB, MAX_GAIN_DB)?;
        validate_range("send_pan", self.pan, MIN_PAN, MAX_PAN)?;
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_u16(self.slot_index.0);
        hasher.write_str(self.target_bus_id.as_str());
        hasher.write_f64(self.level_db);
        hasher.write_f64(self.pan);
        let tap_code = match self.tap_point {
            SendTapPoint::PreFader => 1_u16,
            SendTapPoint::PrePan => 2_u16,
            SendTapPoint::PostFader => 3_u16,
            SendTapPoint::PostPan => 4_u16,
        };
        hasher.write_u16(tap_code);
        hasher.write_bool(self.enabled);
        hasher.write_bool(self.follow_main_pan);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InsertParamSnapshot {
    pub param_id: ParamId,
    pub normalized_value: f64,
    pub display_text: String,
    pub is_bypass_sensitive: bool,
}

impl InsertParamSnapshot {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_range("normalized_value", self.normalized_value, 0.0, 1.0)?;
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_str(self.param_id.as_str());
        hasher.write_f64(self.normalized_value);
        hasher.write_str(&self.display_text);
        hasher.write_bool(self.is_bypass_sensitive);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InsertSlotSnapshot {
    pub slot_index: InsertSlotIndex,
    pub plugin_id: String,
    pub plugin_name: String,
    pub preset_name: String,
    pub bypassed: bool,
    pub mix_ratio: f64,
    pub latency_samples: u32,
    pub params: BTreeMap<ParamId, InsertParamSnapshot>,
}

impl InsertSlotSnapshot {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        if self.plugin_id.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier { field: "plugin_id" });
        }
        validate_range("mix_ratio", self.mix_ratio, 0.0, 1.0)?;
        for param in self.params.values() {
            param.validate()?;
        }
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_u16(self.slot_index.0);
        hasher.write_str(&self.plugin_id);
        hasher.write_str(&self.plugin_name);
        hasher.write_str(&self.preset_name);
        hasher.write_bool(self.bypassed);
        hasher.write_f64(self.mix_ratio);
        hasher.write_u32(self.latency_samples);
        hasher.write_u64(self.params.len() as u64);
        for (id, param) in &self.params {
            hasher.write_str(id.as_str());
            param.hash_into(hasher);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EqBandSnapshot {
    pub band_index: u16,
    pub enabled: bool,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q_factor: f64,
}

impl EqBandSnapshot {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_range("eq_freq_hz", self.freq_hz, MIN_FREQ_HZ, MAX_FREQ_HZ)?;
        validate_range("eq_gain_db", self.gain_db, MIN_EQ_GAIN_DB, MAX_EQ_GAIN_DB)?;
        validate_range("eq_q_factor", self.q_factor, MIN_EQ_Q, MAX_EQ_Q)?;
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_u16(self.band_index);
        hasher.write_bool(self.enabled);
        hasher.write_f64(self.freq_hz);
        hasher.write_f64(self.gain_db);
        hasher.write_f64(self.q_factor);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackRoutingSnapshot {
    pub input_source: String,
    pub output_bus_id: BusId,
    pub sidechain_source: Option<String>,
    pub delay_comp_samples: u32,
    pub group_ids: BTreeSet<String>,
}

impl TrackRoutingSnapshot {
    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_str(&self.input_source);
        hasher.write_str(self.output_bus_id.as_str());
        match &self.sidechain_source {
            Some(src) => {
                hasher.write_bool(true);
                hasher.write_str(src);
            }
            None => hasher.write_bool(false),
        }
        hasher.write_u32(self.delay_comp_samples);
        hasher.write_u64(self.group_ids.len() as u64);
        for grp in &self.group_ids {
            hasher.write_str(grp);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackSnapshot {
    pub track_id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub color_tag: String,
    pub display_order: u32,
    pub fader: FaderSnapshot,
    pub pan: PanSnapshot,
    pub routing: TrackRoutingSnapshot,
    pub sends: BTreeMap<SendSlotIndex, SendSnapshot>,
    pub inserts: BTreeMap<InsertSlotIndex, InsertSlotSnapshot>,
    pub eq_bands: BTreeMap<u16, EqBandSnapshot>,
    pub tags: BTreeSet<String>,
}

impl TrackSnapshot {
    pub fn total_insert_latency_samples(&self) -> u32 {
        self.inserts
            .values()
            .filter(|slot| !slot.bypassed)
            .map(|slot| slot.latency_samples)
            .sum()
    }

    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        if self.name.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier {
                field: "track_name",
            });
        }
        self.fader.validate()?;
        self.pan.validate()?;
        for send in self.sends.values() {
            send.validate()?;
        }
        for insert in self.inserts.values() {
            insert.validate()?;
        }
        for band in self.eq_bands.values() {
            band.validate()?;
        }
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher, ignore_display_order: bool, ignore_color_tags: bool) {
        hasher.write_str(self.track_id.as_str());
        hasher.write_str(&self.name);
        let kind_code = match self.kind {
            TrackKind::Audio => 1_u16,
            TrackKind::Instrument => 2_u16,
            TrackKind::Aux => 3_u16,
            TrackKind::Group => 4_u16,
            TrackKind::Vca => 5_u16,
            TrackKind::Master => 6_u16,
        };
        hasher.write_u16(kind_code);
        if !ignore_color_tags {
            hasher.write_str(&self.color_tag);
        }
        if !ignore_display_order {
            hasher.write_u32(self.display_order);
        }
        self.fader.hash_into(hasher);
        self.pan.hash_into(hasher);
        self.routing.hash_into(hasher);
        hasher.write_u64(self.sends.len() as u64);
        for (slot, send) in &self.sends {
            hasher.write_u16(slot.0);
            send.hash_into(hasher);
        }
        hasher.write_u64(self.inserts.len() as u64);
        for (slot, ins) in &self.inserts {
            hasher.write_u16(slot.0);
            ins.hash_into(hasher);
        }
        hasher.write_u64(self.eq_bands.len() as u64);
        for (idx, band) in &self.eq_bands {
            hasher.write_u16(*idx);
            band.hash_into(hasher);
        }
        hasher.write_u64(self.tags.len() as u64);
        for tag in &self.tags {
            hasher.write_str(tag);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BusSnapshot {
    pub bus_id: BusId,
    pub name: String,
    pub gain_db: f64,
    pub mute: bool,
    pub solo: bool,
    pub pan: PanSnapshot,
    pub inserts: BTreeMap<InsertSlotIndex, InsertSlotSnapshot>,
    pub feed_track_ids: BTreeSet<TrackId>,
}

impl BusSnapshot {
    pub fn total_insert_latency_samples(&self) -> u32 {
        self.inserts
            .values()
            .filter(|slot| !slot.bypassed)
            .map(|slot| slot.latency_samples)
            .sum()
    }

    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        if self.name.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier { field: "bus_name" });
        }
        validate_range("bus_gain_db", self.gain_db, MIN_GAIN_DB, MAX_GAIN_DB)?;
        self.pan.validate()?;
        for insert in self.inserts.values() {
            insert.validate()?;
        }
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_str(self.bus_id.as_str());
        hasher.write_str(&self.name);
        hasher.write_f64(self.gain_db);
        hasher.write_bool(self.mute);
        hasher.write_bool(self.solo);
        self.pan.hash_into(hasher);
        hasher.write_u64(self.inserts.len() as u64);
        for (slot, ins) in &self.inserts {
            hasher.write_u16(slot.0);
            ins.hash_into(hasher);
        }
        hasher.write_u64(self.feed_track_ids.len() as u64);
        for track_id in &self.feed_track_ids {
            hasher.write_str(track_id.as_str());
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MasterSnapshot {
    pub gain_db: f64,
    pub limiter_ceiling_db: f64,
    pub limiter_enabled: bool,
    pub mono_sum: bool,
    pub dim_enabled: bool,
    pub dim_amount_db: f64,
    pub dither_bits: u16,
    pub reference_offset_db: f64,
    pub inserts: BTreeMap<InsertSlotIndex, InsertSlotSnapshot>,
}

impl Default for MasterSnapshot {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            limiter_ceiling_db: -0.3,
            limiter_enabled: false,
            mono_sum: false,
            dim_enabled: false,
            dim_amount_db: -12.0,
            dither_bits: 24,
            reference_offset_db: 0.0,
            inserts: BTreeMap::new(),
        }
    }
}

impl MasterSnapshot {
    pub fn total_insert_latency_samples(&self) -> u32 {
        self.inserts
            .values()
            .filter(|slot| !slot.bypassed)
            .map(|slot| slot.latency_samples)
            .sum()
    }

    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_range("master_gain_db", self.gain_db, MIN_GAIN_DB, MAX_GAIN_DB)?;
        validate_range("limiter_ceiling_db", self.limiter_ceiling_db, -24.0, 0.0)?;
        validate_range("dim_amount_db", self.dim_amount_db, -48.0, 0.0)?;
        validate_range(
            "reference_offset_db",
            self.reference_offset_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        for insert in self.inserts.values() {
            insert.validate()?;
        }
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher) {
        hasher.write_f64(self.gain_db);
        hasher.write_f64(self.limiter_ceiling_db);
        hasher.write_bool(self.limiter_enabled);
        hasher.write_bool(self.mono_sum);
        hasher.write_bool(self.dim_enabled);
        hasher.write_f64(self.dim_amount_db);
        hasher.write_u16(self.dither_bits);
        hasher.write_f64(self.reference_offset_db);
        hasher.write_u64(self.inserts.len() as u64);
        for (slot, ins) in &self.inserts {
            hasher.write_u16(slot.0);
            ins.hash_into(hasher);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionMetadata {
    pub session_name: String,
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub time_sig_num: u16,
    pub time_sig_den: u16,
    pub author: String,
    pub revision_number: u64,
    pub timestamp_epoch_ms: u64,
    pub notes: String,
}

impl SessionMetadata {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        if self.session_name.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier {
                field: "session_name",
            });
        }
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 384_000 {
            return Err(SnapshotSpecError::InvalidSampleRate {
                value_hz: self.sample_rate_hz,
            });
        }
        validate_range("tempo_bpm", self.tempo_bpm, 20.0, 400.0)?;
        if self.time_sig_num == 0 || self.time_sig_den == 0 {
            return Err(SnapshotSpecError::InvalidMetadata {
                field: "time_signature",
                reason: "拍号分子与分母必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Hasher, ignore_timestamps: bool) {
        hasher.write_str(&self.session_name);
        hasher.write_u32(self.sample_rate_hz);
        hasher.write_f64(self.tempo_bpm);
        hasher.write_u16(self.time_sig_num);
        hasher.write_u16(self.time_sig_den);
        hasher.write_str(&self.author);
        hasher.write_u64(self.revision_number);
        if !ignore_timestamps {
            hasher.write_u64(self.timestamp_epoch_ms);
        }
        hasher.write_str(&self.notes);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotStats {
    pub track_count: usize,
    pub bus_count: usize,
    pub send_count: usize,
    pub insert_count: usize,
    pub insert_param_count: usize,
    pub eq_band_count: usize,
    pub max_latency_samples: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionSnapshot {
    pub snapshot_id: SnapshotId,
    pub metadata: SessionMetadata,
    pub tracks: BTreeMap<TrackId, TrackSnapshot>,
    pub buses: BTreeMap<BusId, BusSnapshot>,
    pub master: MasterSnapshot,
}

impl SessionSnapshot {
    pub fn new(
        snapshot_id: SnapshotId,
        metadata: SessionMetadata,
        tracks: BTreeMap<TrackId, TrackSnapshot>,
        buses: BTreeMap<BusId, BusSnapshot>,
        master: MasterSnapshot,
    ) -> Result<Self, SnapshotSpecError> {
        let snapshot = Self {
            snapshot_id,
            metadata,
            tracks,
            buses,
            master,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        self.metadata.validate()?;
        self.master.validate()?;
        for bus in self.buses.values() {
            bus.validate()?;
        }
        for track in self.tracks.values() {
            track.validate()?;
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        self.fingerprint_with_options(false, false, false)
    }

    pub fn fingerprint_with_options(
        &self,
        ignore_timestamps: bool,
        ignore_display_order: bool,
        ignore_color_tags: bool,
    ) -> u64 {
        let mut hasher = Hasher::new();
        hasher.write_str(self.snapshot_id.as_str());
        self.metadata.hash_into(&mut hasher, ignore_timestamps);
        hasher.write_u64(self.tracks.len() as u64);
        for (id, track) in &self.tracks {
            hasher.write_str(id.as_str());
            track.hash_into(&mut hasher, ignore_display_order, ignore_color_tags);
        }
        hasher.write_u64(self.buses.len() as u64);
        for (id, bus) in &self.buses {
            hasher.write_str(id.as_str());
            bus.hash_into(&mut hasher);
        }
        self.master.hash_into(&mut hasher);
        hasher.finish()
    }

    pub fn stats(&self) -> SnapshotStats {
        let mut send_count = 0_usize;
        let mut insert_count = self.master.inserts.len();
        let mut insert_param_count: usize = self
            .master
            .inserts
            .values()
            .map(|slot| slot.params.len())
            .sum();
        let mut eq_band_count = 0_usize;
        let mut max_track_latency = 0_u32;

        for track in self.tracks.values() {
            send_count += track.sends.len();
            insert_count += track.inserts.len();
            insert_param_count += track
                .inserts
                .values()
                .map(|slot| slot.params.len())
                .sum::<usize>();
            eq_band_count += track.eq_bands.len();
            let track_lat = track.total_insert_latency_samples() + track.routing.delay_comp_samples;
            if track_lat > max_track_latency {
                max_track_latency = track_lat;
            }
        }
        let mut max_bus_latency = 0_u32;
        for bus in self.buses.values() {
            insert_count += bus.inserts.len();
            insert_param_count += bus
                .inserts
                .values()
                .map(|slot| slot.params.len())
                .sum::<usize>();
            let bus_lat = bus.total_insert_latency_samples();
            if bus_lat > max_bus_latency {
                max_bus_latency = bus_lat;
            }
        }
        let max_latency_samples =
            max_track_latency + max_bus_latency + self.master.total_insert_latency_samples();

        SnapshotStats {
            track_count: self.tracks.len(),
            bus_count: self.buses.len(),
            send_count,
            insert_count,
            insert_param_count,
            eq_band_count,
            max_latency_samples,
        }
    }

    pub fn total_latency_samples(&self) -> u32 {
        self.stats().max_latency_samples
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffToleranceConfig {
    pub gain_db_eps: f64,
    pub pan_eps: f64,
    pub param_norm_eps: f64,
    pub freq_hz_eps: f64,
    pub q_eps: f64,
    pub tempo_eps: f64,
    pub ignore_metadata_timestamps: bool,
    pub ignore_display_order: bool,
    pub ignore_color_tags: bool,
}

impl Default for DiffToleranceConfig {
    fn default() -> Self {
        Self {
            gain_db_eps: EPS_DEFAULT_DB,
            pan_eps: EPS_DEFAULT_PAN,
            param_norm_eps: EPS_DEFAULT_NORM,
            freq_hz_eps: EPS_DEFAULT_FREQ,
            q_eps: EPS_DEFAULT_Q,
            tempo_eps: EPS_DEFAULT_TEMPO,
            ignore_metadata_timestamps: true,
            ignore_display_order: false,
            ignore_color_tags: false,
        }
    }
}

impl DiffToleranceConfig {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_non_negative("gain_db_eps", self.gain_db_eps)?;
        validate_non_negative("pan_eps", self.pan_eps)?;
        validate_non_negative("param_norm_eps", self.param_norm_eps)?;
        validate_non_negative("freq_hz_eps", self.freq_hz_eps)?;
        validate_non_negative("q_eps", self.q_eps)?;
        validate_non_negative("tempo_eps", self.tempo_eps)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffCategory {
    Fader,
    Pan,
    MuteSolo,
    Polarity,
    Routing,
    Send,
    InsertSlot,
    InsertParam,
    EqBand,
    Bus,
    Master,
    TrackStructure,
    Metadata,
}

impl DiffCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fader => "推子电平",
            Self::Pan => "声像",
            Self::MuteSolo => "静音与独奏",
            Self::Polarity => "极性",
            Self::Routing => "路由",
            Self::Send => "发送",
            Self::InsertSlot => "插槽插件",
            Self::InsertParam => "插槽参数",
            Self::EqBand => "均衡频段",
            Self::Bus => "总线",
            Self::Master => "主总线",
            Self::TrackStructure => "轨道结构",
            Self::Metadata => "元数据",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffSeverity {
    Cosmetic,
    Routing,
    GainLevel,
    Processing,
    Structural,
}

impl DiffSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Cosmetic => "外观信息",
            Self::Routing => "路由变化",
            Self::GainLevel => "电平声像",
            Self::Processing => "效果处理",
            Self::Structural => "结构变更",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffOpKind {
    Added,
    Removed,
    Modified,
}

impl DiffOpKind {
    pub fn invert(self) -> Self {
        match self {
            Self::Added => Self::Removed,
            Self::Removed => Self::Added,
            Self::Modified => Self::Modified,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Added => "新增",
            Self::Removed => "移除",
            Self::Modified => "修改",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DiffValue {
    None,
    Bool(bool),
    Float(f64),
    Uint(u64),
    Text(String),
    PanMode(PanMode),
    Polarity(PolarityState),
    TapPoint(SendTapPoint),
    TrackKind(TrackKind),
    TextSet(BTreeSet<String>),
}

impl DiffValue {
    pub fn invert_pair(before: &Self, after: &Self) -> (Self, Self) {
        (after.clone(), before.clone())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffEntry {
    pub path: String,
    pub category: DiffCategory,
    pub severity: DiffSeverity,
    pub op_kind: DiffOpKind,
    pub track_id: Option<TrackId>,
    pub bus_id: Option<BusId>,
    pub slot_index: Option<u16>,
    pub field_name: String,
    pub before: DiffValue,
    pub after: DiffValue,
    pub summary_zh: String,
}

impl DiffEntry {
    pub fn invert(&self) -> Self {
        let (before, after) = DiffValue::invert_pair(&self.before, &self.after);
        Self {
            path: self.path.clone(),
            category: self.category,
            severity: self.severity,
            op_kind: self.op_kind.invert(),
            track_id: self.track_id.clone(),
            bus_id: self.bus_id.clone(),
            slot_index: self.slot_index,
            field_name: self.field_name.clone(),
            before,
            after,
            summary_zh: format!("撤销：{}", self.summary_zh),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DiffSummary {
    pub total_entries: usize,
    pub by_category: BTreeMap<DiffCategory, usize>,
    pub by_severity: BTreeMap<DiffSeverity, usize>,
    pub by_op: BTreeMap<DiffOpKind, usize>,
    pub affected_tracks: BTreeSet<TrackId>,
    pub affected_buses: BTreeSet<BusId>,
}

impl DiffSummary {
    pub fn from_entries(entries: &[DiffEntry]) -> Self {
        let mut summary = Self {
            total_entries: entries.len(),
            ..Self::default()
        };
        for entry in entries {
            *summary.by_category.entry(entry.category).or_insert(0) += 1;
            *summary.by_severity.entry(entry.severity).or_insert(0) += 1;
            *summary.by_op.entry(entry.op_kind).or_insert(0) += 1;
            if let Some(track_id) = &entry.track_id {
                summary.affected_tracks.insert(track_id.clone());
            }
            if let Some(bus_id) = &entry.bus_id {
                summary.affected_buses.insert(bus_id.clone());
            }
        }
        summary
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotDiffPatch {
    pub source_id: SnapshotId,
    pub target_id: SnapshotId,
    pub source_fingerprint: u64,
    pub target_fingerprint: u64,
    pub tolerance: DiffToleranceConfig,
    pub entries: Vec<DiffEntry>,
    pub summary: DiffSummary,
}

impl SnapshotDiffPatch {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn from_entries(
        source_id: SnapshotId,
        target_id: SnapshotId,
        source_fingerprint: u64,
        target_fingerprint: u64,
        tolerance: DiffToleranceConfig,
        entries: Vec<DiffEntry>,
    ) -> Self {
        let summary = DiffSummary::from_entries(&entries);
        Self {
            source_id,
            target_id,
            source_fingerprint,
            target_fingerprint,
            tolerance,
            entries,
            summary,
        }
    }

    pub fn format_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "快照差异报告：{} -> {}（共 {} 项变更，影响轨道 {} 条，影响总线 {} 条）",
            self.source_id.as_str(),
            self.target_id.as_str(),
            self.summary.total_entries,
            self.summary.affected_tracks.len(),
            self.summary.affected_buses.len()
        ));
        for entry in &self.entries {
            lines.push(format!(
                "- [{} / {} / {}] {}",
                entry.severity.label_zh(),
                entry.category.label_zh(),
                entry.op_kind.label_zh(),
                entry.summary_zh
            ));
        }
        lines.join("\n")
    }
}

fn push_float_diff(
    entries: &mut Vec<DiffEntry>,
    path: String,
    category: DiffCategory,
    severity: DiffSeverity,
    track_id: Option<TrackId>,
    bus_id: Option<BusId>,
    slot_index: Option<u16>,
    field_name: &str,
    before: f64,
    after: f64,
    eps: f64,
    label_zh: &str,
) {
    if !approx_eq(before, after, eps) {
        let delta = after - before;
        entries.push(DiffEntry {
            path,
            category,
            severity,
            op_kind: DiffOpKind::Modified,
            track_id,
            bus_id,
            slot_index,
            field_name: field_name.to_string(),
            before: DiffValue::Float(before),
            after: DiffValue::Float(after),
            summary_zh: format!("{label_zh}从 {before:.4} 变更为 {after:.4}（差值 {delta:+.4}）"),
        });
    }
}

fn push_bool_diff(
    entries: &mut Vec<DiffEntry>,
    path: String,
    category: DiffCategory,
    severity: DiffSeverity,
    track_id: Option<TrackId>,
    bus_id: Option<BusId>,
    slot_index: Option<u16>,
    field_name: &str,
    before: bool,
    after: bool,
    label_zh: &str,
) {
    if before != after {
        entries.push(DiffEntry {
            path,
            category,
            severity,
            op_kind: DiffOpKind::Modified,
            track_id,
            bus_id,
            slot_index,
            field_name: field_name.to_string(),
            before: DiffValue::Bool(before),
            after: DiffValue::Bool(after),
            summary_zh: format!("{label_zh}从 {before} 切换为 {after}"),
        });
    }
}

fn push_text_diff(
    entries: &mut Vec<DiffEntry>,
    path: String,
    category: DiffCategory,
    severity: DiffSeverity,
    track_id: Option<TrackId>,
    bus_id: Option<BusId>,
    slot_index: Option<u16>,
    field_name: &str,
    before: &str,
    after: &str,
    label_zh: &str,
) {
    if before != after {
        entries.push(DiffEntry {
            path,
            category,
            severity,
            op_kind: DiffOpKind::Modified,
            track_id,
            bus_id,
            slot_index,
            field_name: field_name.to_string(),
            before: DiffValue::Text(before.to_string()),
            after: DiffValue::Text(after.to_string()),
            summary_zh: format!("{label_zh}从「{before}」变更为「{after}」"),
        });
    }
}

fn diff_pan(
    entries: &mut Vec<DiffEntry>,
    prefix: &str,
    track_id: Option<&TrackId>,
    bus_id: Option<&BusId>,
    a: &PanSnapshot,
    b: &PanSnapshot,
    tol: &DiffToleranceConfig,
) {
    if a.mode != b.mode {
        entries.push(DiffEntry {
            path: format!("{prefix}.pan.mode"),
            category: DiffCategory::Pan,
            severity: DiffSeverity::GainLevel,
            op_kind: DiffOpKind::Modified,
            track_id: track_id.cloned(),
            bus_id: bus_id.cloned(),
            slot_index: None,
            field_name: "pan.mode".to_string(),
            before: DiffValue::PanMode(a.mode),
            after: DiffValue::PanMode(b.mode),
            summary_zh: format!(
                "声像模式从 {} 切换为 {}",
                a.mode.label_zh(),
                b.mode.label_zh()
            ),
        });
    }
    push_float_diff(
        entries,
        format!("{prefix}.pan.pan_main"),
        DiffCategory::Pan,
        DiffSeverity::GainLevel,
        track_id.cloned(),
        bus_id.cloned(),
        None,
        "pan.pan_main",
        a.pan_main,
        b.pan_main,
        tol.pan_eps,
        "主声像",
    );
    push_float_diff(
        entries,
        format!("{prefix}.pan.pan_left"),
        DiffCategory::Pan,
        DiffSeverity::GainLevel,
        track_id.cloned(),
        bus_id.cloned(),
        None,
        "pan.pan_left",
        a.pan_left,
        b.pan_left,
        tol.pan_eps,
        "左声像",
    );
    push_float_diff(
        entries,
        format!("{prefix}.pan.pan_right"),
        DiffCategory::Pan,
        DiffSeverity::GainLevel,
        track_id.cloned(),
        bus_id.cloned(),
        None,
        "pan.pan_right",
        a.pan_right,
        b.pan_right,
        tol.pan_eps,
        "右声像",
    );
    push_float_diff(
        entries,
        format!("{prefix}.pan.stereo_width"),
        DiffCategory::Pan,
        DiffSeverity::GainLevel,
        track_id.cloned(),
        bus_id.cloned(),
        None,
        "pan.stereo_width",
        a.stereo_width,
        b.stereo_width,
        tol.pan_eps,
        "立体声宽度",
    );
    push_float_diff(
        entries,
        format!("{prefix}.pan.mid_side_ratio"),
        DiffCategory::Pan,
        DiffSeverity::GainLevel,
        track_id.cloned(),
        bus_id.cloned(),
        None,
        "pan.mid_side_ratio",
        a.mid_side_ratio,
        b.mid_side_ratio,
        tol.pan_eps,
        "中侧比例",
    );
    push_float_diff(
        entries,
        format!("{prefix}.pan.lfe_send_db"),
        DiffCategory::Pan,
        DiffSeverity::GainLevel,
        track_id.cloned(),
        bus_id.cloned(),
        None,
        "pan.lfe_send_db",
        a.lfe_send_db,
        b.lfe_send_db,
        tol.gain_db_eps,
        "超低音发送电平",
    );
    push_float_diff(
        entries,
        format!("{prefix}.pan.divergence"),
        DiffCategory::Pan,
        DiffSeverity::GainLevel,
        track_id.cloned(),
        bus_id.cloned(),
        None,
        "pan.divergence",
        a.divergence,
        b.divergence,
        tol.pan_eps,
        "环绕发散度",
    );
}

fn diff_insert_map(
    entries: &mut Vec<DiffEntry>,
    prefix: &str,
    track_id: Option<&TrackId>,
    bus_id: Option<&BusId>,
    a: &BTreeMap<InsertSlotIndex, InsertSlotSnapshot>,
    b: &BTreeMap<InsertSlotIndex, InsertSlotSnapshot>,
    tol: &DiffToleranceConfig,
) {
    let mut all_slots = BTreeSet::new();
    for slot in a.keys().chain(b.keys()) {
        all_slots.insert(*slot);
    }
    for slot in all_slots {
        match (a.get(&slot), b.get(&slot)) {
            (None, Some(ins)) => {
                entries.push(DiffEntry {
                    path: format!("{prefix}.inserts.{}", slot.0),
                    category: DiffCategory::InsertSlot,
                    severity: DiffSeverity::Processing,
                    op_kind: DiffOpKind::Added,
                    track_id: track_id.cloned(),
                    bus_id: bus_id.cloned(),
                    slot_index: Some(slot.0),
                    field_name: "insert_slot".to_string(),
                    before: DiffValue::None,
                    after: DiffValue::Text(ins.plugin_id.clone()),
                    summary_zh: format!("新增插槽 {} 插件「{}」", slot.0, ins.plugin_name),
                });
            }
            (Some(ins), None) => {
                entries.push(DiffEntry {
                    path: format!("{prefix}.inserts.{}", slot.0),
                    category: DiffCategory::InsertSlot,
                    severity: DiffSeverity::Processing,
                    op_kind: DiffOpKind::Removed,
                    track_id: track_id.cloned(),
                    bus_id: bus_id.cloned(),
                    slot_index: Some(slot.0),
                    field_name: "insert_slot".to_string(),
                    before: DiffValue::Text(ins.plugin_id.clone()),
                    after: DiffValue::None,
                    summary_zh: format!("移除插槽 {} 插件「{}」", slot.0, ins.plugin_name),
                });
            }
            (Some(ins_a), Some(ins_b)) => {
                let slot_prefix = format!("{prefix}.inserts.{}", slot.0);
                push_text_diff(
                    entries,
                    format!("{slot_prefix}.plugin_id"),
                    DiffCategory::InsertSlot,
                    DiffSeverity::Processing,
                    track_id.cloned(),
                    bus_id.cloned(),
                    Some(slot.0),
                    "plugin_id",
                    &ins_a.plugin_id,
                    &ins_b.plugin_id,
                    "插件标识",
                );
                push_text_diff(
                    entries,
                    format!("{slot_prefix}.preset_name"),
                    DiffCategory::InsertSlot,
                    DiffSeverity::Processing,
                    track_id.cloned(),
                    bus_id.cloned(),
                    Some(slot.0),
                    "preset_name",
                    &ins_a.preset_name,
                    &ins_b.preset_name,
                    "插件预设",
                );
                push_bool_diff(
                    entries,
                    format!("{slot_prefix}.bypassed"),
                    DiffCategory::InsertSlot,
                    DiffSeverity::Processing,
                    track_id.cloned(),
                    bus_id.cloned(),
                    Some(slot.0),
                    "bypassed",
                    ins_a.bypassed,
                    ins_b.bypassed,
                    "插槽旁通",
                );
                push_float_diff(
                    entries,
                    format!("{slot_prefix}.mix_ratio"),
                    DiffCategory::InsertSlot,
                    DiffSeverity::Processing,
                    track_id.cloned(),
                    bus_id.cloned(),
                    Some(slot.0),
                    "mix_ratio",
                    ins_a.mix_ratio,
                    ins_b.mix_ratio,
                    tol.param_norm_eps,
                    "干湿比",
                );
                if ins_a.latency_samples != ins_b.latency_samples {
                    entries.push(DiffEntry {
                        path: format!("{slot_prefix}.latency_samples"),
                        category: DiffCategory::InsertSlot,
                        severity: DiffSeverity::Routing,
                        op_kind: DiffOpKind::Modified,
                        track_id: track_id.cloned(),
                        bus_id: bus_id.cloned(),
                        slot_index: Some(slot.0),
                        field_name: "latency_samples".to_string(),
                        before: DiffValue::Uint(u64::from(ins_a.latency_samples)),
                        after: DiffValue::Uint(u64::from(ins_b.latency_samples)),
                        summary_zh: format!(
                            "插槽 {} 延迟从 {} 采样变更为 {} 采样",
                            slot.0, ins_a.latency_samples, ins_b.latency_samples
                        ),
                    });
                }
                let mut all_params = BTreeSet::new();
                for param_id in ins_a.params.keys().chain(ins_b.params.keys()) {
                    all_params.insert(param_id.clone());
                }
                for param_id in all_params {
                    match (ins_a.params.get(&param_id), ins_b.params.get(&param_id)) {
                        (None, Some(param)) => {
                            entries.push(DiffEntry {
                                path: format!("{slot_prefix}.params.{}", param_id.as_str()),
                                category: DiffCategory::InsertParam,
                                severity: DiffSeverity::Processing,
                                op_kind: DiffOpKind::Added,
                                track_id: track_id.cloned(),
                                bus_id: bus_id.cloned(),
                                slot_index: Some(slot.0),
                                field_name: param_id.as_str().to_string(),
                                before: DiffValue::None,
                                after: DiffValue::Float(param.normalized_value),
                                summary_zh: format!(
                                    "插槽 {} 新增参数「{}」={:.4}",
                                    slot.0,
                                    param_id.as_str(),
                                    param.normalized_value
                                ),
                            });
                        }
                        (Some(param), None) => {
                            entries.push(DiffEntry {
                                path: format!("{slot_prefix}.params.{}", param_id.as_str()),
                                category: DiffCategory::InsertParam,
                                severity: DiffSeverity::Processing,
                                op_kind: DiffOpKind::Removed,
                                track_id: track_id.cloned(),
                                bus_id: bus_id.cloned(),
                                slot_index: Some(slot.0),
                                field_name: param_id.as_str().to_string(),
                                before: DiffValue::Float(param.normalized_value),
                                after: DiffValue::None,
                                summary_zh: format!(
                                    "插槽 {} 移除参数「{}」",
                                    slot.0,
                                    param_id.as_str()
                                ),
                            });
                        }
                        (Some(pa), Some(pb)) => {
                            push_float_diff(
                                entries,
                                format!("{slot_prefix}.params.{}", param_id.as_str()),
                                DiffCategory::InsertParam,
                                DiffSeverity::Processing,
                                track_id.cloned(),
                                bus_id.cloned(),
                                Some(slot.0),
                                param_id.as_str(),
                                pa.normalized_value,
                                pb.normalized_value,
                                tol.param_norm_eps,
                                &format!("插槽 {} 参数「{}」", slot.0, param_id.as_str()),
                            );
                        }
                        (None, None) => {}
                    }
                }
            }
            (None, None) => {}
        }
    }
}

pub fn diff_snapshots(
    source: &SessionSnapshot,
    target: &SessionSnapshot,
    tolerance: &DiffToleranceConfig,
) -> Result<SnapshotDiffPatch, SnapshotSpecError> {
    source.validate()?;
    target.validate()?;
    tolerance.validate()?;
    if source.metadata.sample_rate_hz != target.metadata.sample_rate_hz {
        return Err(SnapshotSpecError::SampleRateMismatch {
            source_hz: source.metadata.sample_rate_hz,
            target_hz: target.metadata.sample_rate_hz,
        });
    }

    let mut entries = Vec::new();

    push_text_diff(
        &mut entries,
        "metadata.session_name".to_string(),
        DiffCategory::Metadata,
        DiffSeverity::Cosmetic,
        None,
        None,
        None,
        "session_name",
        &source.metadata.session_name,
        &target.metadata.session_name,
        "工程名称",
    );
    push_float_diff(
        &mut entries,
        "metadata.tempo_bpm".to_string(),
        DiffCategory::Metadata,
        DiffSeverity::Structural,
        None,
        None,
        None,
        "tempo_bpm",
        source.metadata.tempo_bpm,
        target.metadata.tempo_bpm,
        tolerance.tempo_eps,
        "工程速度",
    );
    push_text_diff(
        &mut entries,
        "metadata.author".to_string(),
        DiffCategory::Metadata,
        DiffSeverity::Cosmetic,
        None,
        None,
        None,
        "author",
        &source.metadata.author,
        &target.metadata.author,
        "作者",
    );
    push_text_diff(
        &mut entries,
        "metadata.notes".to_string(),
        DiffCategory::Metadata,
        DiffSeverity::Cosmetic,
        None,
        None,
        None,
        "notes",
        &source.metadata.notes,
        &target.metadata.notes,
        "备注",
    );
    if !tolerance.ignore_metadata_timestamps
        && source.metadata.timestamp_epoch_ms != target.metadata.timestamp_epoch_ms
    {
        entries.push(DiffEntry {
            path: "metadata.timestamp_epoch_ms".to_string(),
            category: DiffCategory::Metadata,
            severity: DiffSeverity::Cosmetic,
            op_kind: DiffOpKind::Modified,
            track_id: None,
            bus_id: None,
            slot_index: None,
            field_name: "timestamp_epoch_ms".to_string(),
            before: DiffValue::Uint(source.metadata.timestamp_epoch_ms),
            after: DiffValue::Uint(target.metadata.timestamp_epoch_ms),
            summary_zh: format!(
                "时间戳从 {} 变更为 {}",
                source.metadata.timestamp_epoch_ms, target.metadata.timestamp_epoch_ms
            ),
        });
    }

    let mut all_tracks = BTreeSet::new();
    for id in source.tracks.keys().chain(target.tracks.keys()) {
        all_tracks.insert(id.clone());
    }
    for track_id in all_tracks {
        match (source.tracks.get(&track_id), target.tracks.get(&track_id)) {
            (None, Some(tr)) => {
                entries.push(DiffEntry {
                    path: format!("tracks.{}", track_id.as_str()),
                    category: DiffCategory::TrackStructure,
                    severity: DiffSeverity::Structural,
                    op_kind: DiffOpKind::Added,
                    track_id: Some(track_id.clone()),
                    bus_id: None,
                    slot_index: None,
                    field_name: "track".to_string(),
                    before: DiffValue::None,
                    after: DiffValue::Text(tr.name.clone()),
                    summary_zh: format!("新增轨道「{}」（{}）", tr.name, tr.kind.label_zh()),
                });
            }
            (Some(tr), None) => {
                entries.push(DiffEntry {
                    path: format!("tracks.{}", track_id.as_str()),
                    category: DiffCategory::TrackStructure,
                    severity: DiffSeverity::Structural,
                    op_kind: DiffOpKind::Removed,
                    track_id: Some(track_id.clone()),
                    bus_id: None,
                    slot_index: None,
                    field_name: "track".to_string(),
                    before: DiffValue::Text(tr.name.clone()),
                    after: DiffValue::None,
                    summary_zh: format!("移除轨道「{}」（{}）", tr.name, tr.kind.label_zh()),
                });
            }
            (Some(ta), Some(tb)) => {
                let prefix = format!("tracks.{}", track_id.as_str());
                push_text_diff(
                    &mut entries,
                    format!("{prefix}.name"),
                    DiffCategory::TrackStructure,
                    DiffSeverity::Cosmetic,
                    Some(track_id.clone()),
                    None,
                    None,
                    "name",
                    &ta.name,
                    &tb.name,
                    "轨道名称",
                );
                if !tolerance.ignore_color_tags {
                    push_text_diff(
                        &mut entries,
                        format!("{prefix}.color_tag"),
                        DiffCategory::TrackStructure,
                        DiffSeverity::Cosmetic,
                        Some(track_id.clone()),
                        None,
                        None,
                        "color_tag",
                        &ta.color_tag,
                        &tb.color_tag,
                        "轨道颜色标签",
                    );
                }
                if !tolerance.ignore_display_order && ta.display_order != tb.display_order {
                    entries.push(DiffEntry {
                        path: format!("{prefix}.display_order"),
                        category: DiffCategory::TrackStructure,
                        severity: DiffSeverity::Cosmetic,
                        op_kind: DiffOpKind::Modified,
                        track_id: Some(track_id.clone()),
                        bus_id: None,
                        slot_index: None,
                        field_name: "display_order".to_string(),
                        before: DiffValue::Uint(u64::from(ta.display_order)),
                        after: DiffValue::Uint(u64::from(tb.display_order)),
                        summary_zh: format!(
                            "轨道显示顺序从 {} 变更为 {}",
                            ta.display_order, tb.display_order
                        ),
                    });
                }
                push_float_diff(
                    &mut entries,
                    format!("{prefix}.fader.gain_db"),
                    DiffCategory::Fader,
                    DiffSeverity::GainLevel,
                    Some(track_id.clone()),
                    None,
                    None,
                    "fader.gain_db",
                    ta.fader.gain_db,
                    tb.fader.gain_db,
                    tolerance.gain_db_eps,
                    "推子电平(dB)",
                );
                push_float_diff(
                    &mut entries,
                    format!("{prefix}.fader.trim_db"),
                    DiffCategory::Fader,
                    DiffSeverity::GainLevel,
                    Some(track_id.clone()),
                    None,
                    None,
                    "fader.trim_db",
                    ta.fader.trim_db,
                    tb.fader.trim_db,
                    tolerance.gain_db_eps,
                    "增益微调(dB)",
                );
                push_bool_diff(
                    &mut entries,
                    format!("{prefix}.fader.mute"),
                    DiffCategory::MuteSolo,
                    DiffSeverity::GainLevel,
                    Some(track_id.clone()),
                    None,
                    None,
                    "fader.mute",
                    ta.fader.mute,
                    tb.fader.mute,
                    "静音状态",
                );
                push_bool_diff(
                    &mut entries,
                    format!("{prefix}.fader.solo"),
                    DiffCategory::MuteSolo,
                    DiffSeverity::GainLevel,
                    Some(track_id.clone()),
                    None,
                    None,
                    "fader.solo",
                    ta.fader.solo,
                    tb.fader.solo,
                    "独奏状态",
                );
                push_bool_diff(
                    &mut entries,
                    format!("{prefix}.fader.solo_safe"),
                    DiffCategory::MuteSolo,
                    DiffSeverity::Routing,
                    Some(track_id.clone()),
                    None,
                    None,
                    "fader.solo_safe",
                    ta.fader.solo_safe,
                    tb.fader.solo_safe,
                    "独奏保护",
                );
                if ta.fader.polarity != tb.fader.polarity {
                    entries.push(DiffEntry {
                        path: format!("{prefix}.fader.polarity"),
                        category: DiffCategory::Polarity,
                        severity: DiffSeverity::Processing,
                        op_kind: DiffOpKind::Modified,
                        track_id: Some(track_id.clone()),
                        bus_id: None,
                        slot_index: None,
                        field_name: "fader.polarity".to_string(),
                        before: DiffValue::Polarity(ta.fader.polarity),
                        after: DiffValue::Polarity(tb.fader.polarity),
                        summary_zh: format!(
                            "极性从 {} 切换为 {}",
                            ta.fader.polarity.label_zh(),
                            tb.fader.polarity.label_zh()
                        ),
                    });
                }
                diff_pan(
                    &mut entries,
                    &prefix,
                    Some(&track_id),
                    None,
                    &ta.pan,
                    &tb.pan,
                    tolerance,
                );
                push_text_diff(
                    &mut entries,
                    format!("{prefix}.routing.input_source"),
                    DiffCategory::Routing,
                    DiffSeverity::Routing,
                    Some(track_id.clone()),
                    None,
                    None,
                    "routing.input_source",
                    &ta.routing.input_source,
                    &tb.routing.input_source,
                    "输入源",
                );
                push_text_diff(
                    &mut entries,
                    format!("{prefix}.routing.output_bus_id"),
                    DiffCategory::Routing,
                    DiffSeverity::Routing,
                    Some(track_id.clone()),
                    None,
                    None,
                    "routing.output_bus_id",
                    ta.routing.output_bus_id.as_str(),
                    tb.routing.output_bus_id.as_str(),
                    "输出总线",
                );
                if ta.routing.delay_comp_samples != tb.routing.delay_comp_samples {
                    entries.push(DiffEntry {
                        path: format!("{prefix}.routing.delay_comp_samples"),
                        category: DiffCategory::Routing,
                        severity: DiffSeverity::Routing,
                        op_kind: DiffOpKind::Modified,
                        track_id: Some(track_id.clone()),
                        bus_id: None,
                        slot_index: None,
                        field_name: "routing.delay_comp_samples".to_string(),
                        before: DiffValue::Uint(u64::from(ta.routing.delay_comp_samples)),
                        after: DiffValue::Uint(u64::from(tb.routing.delay_comp_samples)),
                        summary_zh: format!(
                            "延迟补偿从 {} 采样变更为 {} 采样",
                            ta.routing.delay_comp_samples, tb.routing.delay_comp_samples
                        ),
                    });
                }
                let mut all_sends = BTreeSet::new();
                for s in ta.sends.keys().chain(tb.sends.keys()) {
                    all_sends.insert(*s);
                }
                for slot in all_sends {
                    match (ta.sends.get(&slot), tb.sends.get(&slot)) {
                        (None, Some(s)) => {
                            entries.push(DiffEntry {
                                path: format!("{prefix}.sends.{}", slot.0),
                                category: DiffCategory::Send,
                                severity: DiffSeverity::Routing,
                                op_kind: DiffOpKind::Added,
                                track_id: Some(track_id.clone()),
                                bus_id: Some(s.target_bus_id.clone()),
                                slot_index: Some(slot.0),
                                field_name: "send".to_string(),
                                before: DiffValue::None,
                                after: DiffValue::Text(s.target_bus_id.as_str().to_string()),
                                summary_zh: format!(
                                    "新增发送 {} 指向总线「{}」",
                                    slot.0,
                                    s.target_bus_id.as_str()
                                ),
                            });
                        }
                        (Some(s), None) => {
                            entries.push(DiffEntry {
                                path: format!("{prefix}.sends.{}", slot.0),
                                category: DiffCategory::Send,
                                severity: DiffSeverity::Routing,
                                op_kind: DiffOpKind::Removed,
                                track_id: Some(track_id.clone()),
                                bus_id: Some(s.target_bus_id.clone()),
                                slot_index: Some(slot.0),
                                field_name: "send".to_string(),
                                before: DiffValue::Text(s.target_bus_id.as_str().to_string()),
                                after: DiffValue::None,
                                summary_zh: format!(
                                    "移除发送 {}（原目标总线「{}」）",
                                    slot.0,
                                    s.target_bus_id.as_str()
                                ),
                            });
                        }
                        (Some(sa), Some(sb)) => {
                            let sp = format!("{prefix}.sends.{}", slot.0);
                            push_text_diff(
                                &mut entries,
                                format!("{sp}.target_bus_id"),
                                DiffCategory::Send,
                                DiffSeverity::Routing,
                                Some(track_id.clone()),
                                Some(sb.target_bus_id.clone()),
                                Some(slot.0),
                                "send.target_bus_id",
                                sa.target_bus_id.as_str(),
                                sb.target_bus_id.as_str(),
                                "发送目标总线",
                            );
                            push_float_diff(
                                &mut entries,
                                format!("{sp}.level_db"),
                                DiffCategory::Send,
                                DiffSeverity::GainLevel,
                                Some(track_id.clone()),
                                Some(sb.target_bus_id.clone()),
                                Some(slot.0),
                                "send.level_db",
                                sa.level_db,
                                sb.level_db,
                                tolerance.gain_db_eps,
                                "发送电平(dB)",
                            );
                            push_float_diff(
                                &mut entries,
                                format!("{sp}.pan"),
                                DiffCategory::Send,
                                DiffSeverity::GainLevel,
                                Some(track_id.clone()),
                                Some(sb.target_bus_id.clone()),
                                Some(slot.0),
                                "send.pan",
                                sa.pan,
                                sb.pan,
                                tolerance.pan_eps,
                                "发送声像",
                            );
                            push_bool_diff(
                                &mut entries,
                                format!("{sp}.enabled"),
                                DiffCategory::Send,
                                DiffSeverity::Routing,
                                Some(track_id.clone()),
                                Some(sb.target_bus_id.clone()),
                                Some(slot.0),
                                "send.enabled",
                                sa.enabled,
                                sb.enabled,
                                "发送启用",
                            );
                            if sa.tap_point != sb.tap_point {
                                entries.push(DiffEntry {
                                    path: format!("{sp}.tap_point"),
                                    category: DiffCategory::Send,
                                    severity: DiffSeverity::Routing,
                                    op_kind: DiffOpKind::Modified,
                                    track_id: Some(track_id.clone()),
                                    bus_id: Some(sb.target_bus_id.clone()),
                                    slot_index: Some(slot.0),
                                    field_name: "send.tap_point".to_string(),
                                    before: DiffValue::TapPoint(sa.tap_point),
                                    after: DiffValue::TapPoint(sb.tap_point),
                                    summary_zh: format!(
                                        "发送取点从 {} 变更为 {}",
                                        sa.tap_point.label_zh(),
                                        sb.tap_point.label_zh()
                                    ),
                                });
                            }
                        }
                        (None, None) => {}
                    }
                }
                diff_insert_map(
                    &mut entries,
                    &prefix,
                    Some(&track_id),
                    None,
                    &ta.inserts,
                    &tb.inserts,
                    tolerance,
                );
                let mut all_bands = BTreeSet::new();
                for idx in ta.eq_bands.keys().chain(tb.eq_bands.keys()) {
                    all_bands.insert(*idx);
                }
                for idx in all_bands {
                    match (ta.eq_bands.get(&idx), tb.eq_bands.get(&idx)) {
                        (None, Some(band)) => {
                            entries.push(DiffEntry {
                                path: format!("{prefix}.eq.{idx}"),
                                category: DiffCategory::EqBand,
                                severity: DiffSeverity::Processing,
                                op_kind: DiffOpKind::Added,
                                track_id: Some(track_id.clone()),
                                bus_id: None,
                                slot_index: Some(idx),
                                field_name: "eq_band".to_string(),
                                before: DiffValue::None,
                                after: DiffValue::Float(band.gain_db),
                                summary_zh: format!("新增均衡频段 {idx}（{:.1} Hz）", band.freq_hz),
                            });
                        }
                        (Some(band), None) => {
                            entries.push(DiffEntry {
                                path: format!("{prefix}.eq.{idx}"),
                                category: DiffCategory::EqBand,
                                severity: DiffSeverity::Processing,
                                op_kind: DiffOpKind::Removed,
                                track_id: Some(track_id.clone()),
                                bus_id: None,
                                slot_index: Some(idx),
                                field_name: "eq_band".to_string(),
                                before: DiffValue::Float(band.gain_db),
                                after: DiffValue::None,
                                summary_zh: format!("移除均衡频段 {idx}（{:.1} Hz）", band.freq_hz),
                            });
                        }
                        (Some(ba), Some(bb)) => {
                            let ep = format!("{prefix}.eq.{idx}");
                            push_bool_diff(
                                &mut entries,
                                format!("{ep}.enabled"),
                                DiffCategory::EqBand,
                                DiffSeverity::Processing,
                                Some(track_id.clone()),
                                None,
                                Some(idx),
                                "eq.enabled",
                                ba.enabled,
                                bb.enabled,
                                &format!("均衡频段 {idx} 启用"),
                            );
                            push_float_diff(
                                &mut entries,
                                format!("{ep}.freq_hz"),
                                DiffCategory::EqBand,
                                DiffSeverity::Processing,
                                Some(track_id.clone()),
                                None,
                                Some(idx),
                                "eq.freq_hz",
                                ba.freq_hz,
                                bb.freq_hz,
                                tolerance.freq_hz_eps,
                                &format!("均衡频段 {idx} 频率(Hz)"),
                            );
                            push_float_diff(
                                &mut entries,
                                format!("{ep}.gain_db"),
                                DiffCategory::EqBand,
                                DiffSeverity::Processing,
                                Some(track_id.clone()),
                                None,
                                Some(idx),
                                "eq.gain_db",
                                ba.gain_db,
                                bb.gain_db,
                                tolerance.gain_db_eps,
                                &format!("均衡频段 {idx} 增益(dB)"),
                            );
                            push_float_diff(
                                &mut entries,
                                format!("{ep}.q_factor"),
                                DiffCategory::EqBand,
                                DiffSeverity::Processing,
                                Some(track_id.clone()),
                                None,
                                Some(idx),
                                "eq.q_factor",
                                ba.q_factor,
                                bb.q_factor,
                                tolerance.q_eps,
                                &format!("均衡频段 {idx} 品质因数"),
                            );
                        }
                        (None, None) => {}
                    }
                }
            }
            (None, None) => {}
        }
    }

    let mut all_buses = BTreeSet::new();
    for id in source.buses.keys().chain(target.buses.keys()) {
        all_buses.insert(id.clone());
    }
    for bus_id in all_buses {
        match (source.buses.get(&bus_id), target.buses.get(&bus_id)) {
            (None, Some(bus)) => {
                entries.push(DiffEntry {
                    path: format!("buses.{}", bus_id.as_str()),
                    category: DiffCategory::Bus,
                    severity: DiffSeverity::Structural,
                    op_kind: DiffOpKind::Added,
                    track_id: None,
                    bus_id: Some(bus_id.clone()),
                    slot_index: None,
                    field_name: "bus".to_string(),
                    before: DiffValue::None,
                    after: DiffValue::Text(bus.name.clone()),
                    summary_zh: format!("新增总线「{}」", bus.name),
                });
            }
            (Some(bus), None) => {
                entries.push(DiffEntry {
                    path: format!("buses.{}", bus_id.as_str()),
                    category: DiffCategory::Bus,
                    severity: DiffSeverity::Structural,
                    op_kind: DiffOpKind::Removed,
                    track_id: None,
                    bus_id: Some(bus_id.clone()),
                    slot_index: None,
                    field_name: "bus".to_string(),
                    before: DiffValue::Text(bus.name.clone()),
                    after: DiffValue::None,
                    summary_zh: format!("移除总线「{}」", bus.name),
                });
            }
            (Some(ba), Some(bb)) => {
                let bp = format!("buses.{}", bus_id.as_str());
                push_float_diff(
                    &mut entries,
                    format!("{bp}.gain_db"),
                    DiffCategory::Bus,
                    DiffSeverity::GainLevel,
                    None,
                    Some(bus_id.clone()),
                    None,
                    "bus.gain_db",
                    ba.gain_db,
                    bb.gain_db,
                    tolerance.gain_db_eps,
                    "总线电平(dB)",
                );
                push_bool_diff(
                    &mut entries,
                    format!("{bp}.mute"),
                    DiffCategory::Bus,
                    DiffSeverity::GainLevel,
                    None,
                    Some(bus_id.clone()),
                    None,
                    "bus.mute",
                    ba.mute,
                    bb.mute,
                    "总线静音",
                );
                push_bool_diff(
                    &mut entries,
                    format!("{bp}.solo"),
                    DiffCategory::Bus,
                    DiffSeverity::GainLevel,
                    None,
                    Some(bus_id.clone()),
                    None,
                    "bus.solo",
                    ba.solo,
                    bb.solo,
                    "总线独奏",
                );
                diff_pan(
                    &mut entries,
                    &bp,
                    None,
                    Some(&bus_id),
                    &ba.pan,
                    &bb.pan,
                    tolerance,
                );
                diff_insert_map(
                    &mut entries,
                    &bp,
                    None,
                    Some(&bus_id),
                    &ba.inserts,
                    &bb.inserts,
                    tolerance,
                );
            }
            (None, None) => {}
        }
    }

    push_float_diff(
        &mut entries,
        "master.gain_db".to_string(),
        DiffCategory::Master,
        DiffSeverity::GainLevel,
        None,
        None,
        None,
        "master.gain_db",
        source.master.gain_db,
        target.master.gain_db,
        tolerance.gain_db_eps,
        "主总线电平(dB)",
    );
    push_float_diff(
        &mut entries,
        "master.limiter_ceiling_db".to_string(),
        DiffCategory::Master,
        DiffSeverity::Processing,
        None,
        None,
        None,
        "master.limiter_ceiling_db",
        source.master.limiter_ceiling_db,
        target.master.limiter_ceiling_db,
        tolerance.gain_db_eps,
        "主总线限制器天花板(dB)",
    );
    push_bool_diff(
        &mut entries,
        "master.limiter_enabled".to_string(),
        DiffCategory::Master,
        DiffSeverity::Processing,
        None,
        None,
        None,
        "master.limiter_enabled",
        source.master.limiter_enabled,
        target.master.limiter_enabled,
        "主总线限制器开关",
    );
    push_bool_diff(
        &mut entries,
        "master.mono_sum".to_string(),
        DiffCategory::Master,
        DiffSeverity::Routing,
        None,
        None,
        None,
        "master.mono_sum",
        source.master.mono_sum,
        target.master.mono_sum,
        "主总线单声道合并",
    );
    push_bool_diff(
        &mut entries,
        "master.dim_enabled".to_string(),
        DiffCategory::Master,
        DiffSeverity::GainLevel,
        None,
        None,
        None,
        "master.dim_enabled",
        source.master.dim_enabled,
        target.master.dim_enabled,
        "主总线衰减开关",
    );
    diff_insert_map(
        &mut entries,
        "master",
        None,
        None,
        &source.master.inserts,
        &target.master.inserts,
        tolerance,
    );

    let src_fp = source.fingerprint_with_options(
        tolerance.ignore_metadata_timestamps,
        tolerance.ignore_display_order,
        tolerance.ignore_color_tags,
    );
    let dst_fp = target.fingerprint_with_options(
        tolerance.ignore_metadata_timestamps,
        tolerance.ignore_display_order,
        tolerance.ignore_color_tags,
    );

    Ok(SnapshotDiffPatch::from_entries(
        source.snapshot_id.clone(),
        target.snapshot_id.clone(),
        src_fp,
        dst_fp,
        tolerance.clone(),
        entries,
    ))
}

pub fn invert_patch(patch: &SnapshotDiffPatch) -> SnapshotDiffPatch {
    let entries = patch.entries.iter().rev().map(DiffEntry::invert).collect();
    SnapshotDiffPatch::from_entries(
        patch.target_id.clone(),
        patch.source_id.clone(),
        patch.target_fingerprint,
        patch.source_fingerprint,
        patch.tolerance.clone(),
        entries,
    )
}

pub fn merge_patches(
    first: &SnapshotDiffPatch,
    second: &SnapshotDiffPatch,
) -> Result<SnapshotDiffPatch, SnapshotSpecError> {
    if first.target_fingerprint != second.source_fingerprint {
        return Err(SnapshotSpecError::PatchFingerprintMismatch {
            expected: first.target_fingerprint,
            actual: second.source_fingerprint,
        });
    }
    let mut by_path: BTreeMap<String, DiffEntry> = BTreeMap::new();
    for entry in &first.entries {
        by_path.insert(entry.path.clone(), entry.clone());
    }
    for entry in &second.entries {
        if let Some(prev) = by_path.get(&entry.path) {
            if prev.before == entry.after && prev.op_kind == entry.op_kind.invert() {
                by_path.remove(&entry.path);
            } else {
                let mut merged = entry.clone();
                merged.before = prev.before.clone();
                merged.summary_zh =
                    format!("合并变更：{} -> {}", prev.summary_zh, entry.summary_zh);
                by_path.insert(entry.path.clone(), merged);
            }
        } else {
            by_path.insert(entry.path.clone(), entry.clone());
        }
    }
    let entries: Vec<DiffEntry> = by_path.into_values().collect();
    Ok(SnapshotDiffPatch::from_entries(
        first.source_id.clone(),
        second.target_id.clone(),
        first.source_fingerprint,
        second.target_fingerprint,
        first.tolerance.clone(),
        entries,
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeFlagSet {
    pub include_fader_gain: bool,
    pub include_mute_solo: bool,
    pub include_polarity: bool,
    pub include_pan: bool,
    pub include_routing: bool,
    pub include_sends: bool,
    pub include_inserts: bool,
    pub include_insert_params: bool,
    pub include_eq_bands: bool,
    pub include_buses: bool,
    pub include_master: bool,
    pub include_track_structure: bool,
    pub include_metadata: bool,
}

impl ScopeFlagSet {
    pub fn all_enabled() -> Self {
        Self {
            include_fader_gain: true,
            include_mute_solo: true,
            include_polarity: true,
            include_pan: true,
            include_routing: true,
            include_sends: true,
            include_inserts: true,
            include_insert_params: true,
            include_eq_bands: true,
            include_buses: true,
            include_master: true,
            include_track_structure: true,
            include_metadata: true,
        }
    }

    pub fn all_disabled() -> Self {
        Self {
            include_fader_gain: false,
            include_mute_solo: false,
            include_polarity: false,
            include_pan: false,
            include_routing: false,
            include_sends: false,
            include_inserts: false,
            include_insert_params: false,
            include_eq_bands: false,
            include_buses: false,
            include_master: false,
            include_track_structure: false,
            include_metadata: false,
        }
    }

    pub fn allows_category(&self, category: DiffCategory) -> bool {
        match category {
            DiffCategory::Fader => self.include_fader_gain,
            DiffCategory::MuteSolo => self.include_mute_solo,
            DiffCategory::Polarity => self.include_polarity,
            DiffCategory::Pan => self.include_pan,
            DiffCategory::Routing => self.include_routing,
            DiffCategory::Send => self.include_sends,
            DiffCategory::InsertSlot => self.include_inserts,
            DiffCategory::InsertParam => self.include_insert_params,
            DiffCategory::EqBand => self.include_eq_bands,
            DiffCategory::Bus => self.include_buses,
            DiffCategory::Master => self.include_master,
            DiffCategory::TrackStructure => self.include_track_structure,
            DiffCategory::Metadata => self.include_metadata,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScopeTrackFilter {
    AllTracks,
    OnlyTracks(BTreeSet<TrackId>),
    ExcludeTracks(BTreeSet<TrackId>),
    ByKind(BTreeSet<TrackKind>),
    ByTag(BTreeSet<String>),
}

impl ScopeTrackFilter {
    pub fn allows_track_id(&self, track_id: &TrackId) -> bool {
        match self {
            Self::AllTracks | Self::ByKind(_) | Self::ByTag(_) => true,
            Self::OnlyTracks(ids) => ids.contains(track_id),
            Self::ExcludeTracks(ids) => !ids.contains(track_id),
        }
    }

    pub fn allows_track(&self, track: &TrackSnapshot) -> bool {
        match self {
            Self::AllTracks => true,
            Self::OnlyTracks(ids) => ids.contains(&track.track_id),
            Self::ExcludeTracks(ids) => !ids.contains(&track.track_id),
            Self::ByKind(kinds) => kinds.contains(&track.kind),
            Self::ByTag(tags) => track.tags.iter().any(|tag| tags.contains(tag)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScopeBusFilter {
    AllBuses,
    OnlyBuses(BTreeSet<BusId>),
    ExcludeBuses(BTreeSet<BusId>),
}

impl ScopeBusFilter {
    pub fn allows_bus(&self, bus_id: &BusId) -> bool {
        match self {
            Self::AllBuses => true,
            Self::OnlyBuses(ids) => ids.contains(bus_id),
            Self::ExcludeBuses(ids) => !ids.contains(bus_id),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecallScope {
    pub name: String,
    pub flags: ScopeFlagSet,
    pub track_filter: ScopeTrackFilter,
    pub bus_filter: ScopeBusFilter,
    pub max_severity: Option<DiffSeverity>,
}

impl RecallScope {
    pub fn full_mix() -> Self {
        Self {
            name: "完整混音召回".to_string(),
            flags: ScopeFlagSet::all_enabled(),
            track_filter: ScopeTrackFilter::AllTracks,
            bus_filter: ScopeBusFilter::AllBuses,
            max_severity: None,
        }
    }

    pub fn levels_and_pan_only() -> Self {
        let mut flags = ScopeFlagSet::all_disabled();
        flags.include_fader_gain = true;
        flags.include_mute_solo = true;
        flags.include_pan = true;
        Self {
            name: "仅电平与声像".to_string(),
            flags,
            track_filter: ScopeTrackFilter::AllTracks,
            bus_filter: ScopeBusFilter::AllBuses,
            max_severity: None,
        }
    }

    pub fn sends_only() -> Self {
        let mut flags = ScopeFlagSet::all_disabled();
        flags.include_sends = true;
        Self {
            name: "仅发送路由".to_string(),
            flags,
            track_filter: ScopeTrackFilter::AllTracks,
            bus_filter: ScopeBusFilter::AllBuses,
            max_severity: None,
        }
    }

    pub fn inserts_and_eq_only() -> Self {
        let mut flags = ScopeFlagSet::all_disabled();
        flags.include_inserts = true;
        flags.include_insert_params = true;
        flags.include_eq_bands = true;
        flags.include_polarity = true;
        Self {
            name: "仅插槽与均衡".to_string(),
            flags,
            track_filter: ScopeTrackFilter::AllTracks,
            bus_filter: ScopeBusFilter::AllBuses,
            max_severity: None,
        }
    }

    pub fn master_only() -> Self {
        let mut flags = ScopeFlagSet::all_disabled();
        flags.include_master = true;
        Self {
            name: "仅主总线".to_string(),
            flags,
            track_filter: ScopeTrackFilter::AllTracks,
            bus_filter: ScopeBusFilter::AllBuses,
            max_severity: None,
        }
    }

    pub fn routing_safe() -> Self {
        let mut flags = ScopeFlagSet::all_enabled();
        flags.include_routing = false;
        flags.include_track_structure = false;
        flags.include_buses = false;
        flags.include_metadata = false;
        Self {
            name: "路由安全召回".to_string(),
            flags,
            track_filter: ScopeTrackFilter::AllTracks,
            bus_filter: ScopeBusFilter::AllBuses,
            max_severity: None,
        }
    }

    pub fn with_tracks(mut self, track_filter: ScopeTrackFilter) -> Self {
        self.track_filter = track_filter;
        self
    }

    pub fn with_buses(mut self, bus_filter: ScopeBusFilter) -> Self {
        self.bus_filter = bus_filter;
        self
    }

    pub fn allows_entry(&self, entry: &DiffEntry) -> bool {
        if !self.flags.allows_category(entry.category) {
            return false;
        }
        if let Some(track_id) = &entry.track_id
            && !self.track_filter.allows_track_id(track_id)
        {
            return false;
        }
        if let Some(bus_id) = &entry.bus_id
            && !self.bus_filter.allows_bus(bus_id)
        {
            return false;
        }
        if let Some(max_sev) = self.max_severity
            && severity_rank(entry.severity) > severity_rank(max_sev)
        {
            return false;
        }
        true
    }
}

fn severity_rank(sev: DiffSeverity) -> u8 {
    match sev {
        DiffSeverity::Cosmetic => 0,
        DiffSeverity::GainLevel => 1,
        DiffSeverity::Processing => 2,
        DiffSeverity::Routing => 3,
        DiffSeverity::Structural => 4,
    }
}

pub fn filter_patch_by_scope(patch: &SnapshotDiffPatch, scope: &RecallScope) -> SnapshotDiffPatch {
    let entries: Vec<DiffEntry> = patch
        .entries
        .iter()
        .filter(|entry| scope.allows_entry(entry))
        .cloned()
        .collect();
    SnapshotDiffPatch::from_entries(
        patch.source_id.clone(),
        patch.target_id.clone(),
        patch.source_fingerprint,
        patch.target_fingerprint,
        patch.tolerance.clone(),
        entries,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecallConflict {
    OrphanedSendTarget {
        track_id: TrackId,
        slot_index: SendSlotIndex,
        missing_bus_id: BusId,
    },
    MissingOutputBus {
        track_id: TrackId,
        missing_bus_id: BusId,
    },
    LatencyDeltaWarning {
        track_id: Option<TrackId>,
        delta_samples: i64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScopedRecallResult {
    pub resulting_snapshot: SessionSnapshot,
    pub applied_patch: SnapshotDiffPatch,
    pub skipped_count: usize,
    pub conflicts: Vec<RecallConflict>,
}

pub fn apply_scoped_recall(
    base: &SessionSnapshot,
    candidate: &SessionSnapshot,
    scope: &RecallScope,
    tolerance: &DiffToleranceConfig,
) -> Result<ScopedRecallResult, SnapshotSpecError> {
    let full_patch = diff_snapshots(base, candidate, tolerance)?;
    let filtered = filter_patch_by_scope(&full_patch, scope);
    let skipped_count = full_patch
        .entries
        .len()
        .saturating_sub(filtered.entries.len());

    let mut result = base.clone();
    result.snapshot_id = candidate.snapshot_id.clone();

    if scope.flags.include_metadata {
        result.metadata = candidate.metadata.clone();
    }

    if scope.flags.include_buses {
        let mut all_buses = BTreeSet::new();
        for id in result.buses.keys().chain(candidate.buses.keys()) {
            all_buses.insert(id.clone());
        }
        for bus_id in all_buses {
            if !scope.bus_filter.allows_bus(&bus_id) {
                continue;
            }
            match candidate.buses.get(&bus_id) {
                Some(bus) => {
                    result.buses.insert(bus_id, bus.clone());
                }
                None => {
                    result.buses.remove(&bus_id);
                }
            }
        }
    }

    if scope.flags.include_master {
        result.master = candidate.master.clone();
    }

    let mut all_tracks = BTreeSet::new();
    for id in result.tracks.keys().chain(candidate.tracks.keys()) {
        all_tracks.insert(id.clone());
    }
    for track_id in all_tracks {
        match (
            result.tracks.get_mut(&track_id),
            candidate.tracks.get(&track_id),
        ) {
            (Some(base_track), Some(cand_track)) => {
                if !scope.track_filter.allows_track(cand_track)
                    && !scope.track_filter.allows_track(base_track)
                {
                    continue;
                }
                if scope.flags.include_fader_gain {
                    base_track.fader.gain_db = cand_track.fader.gain_db;
                    base_track.fader.trim_db = cand_track.fader.trim_db;
                }
                if scope.flags.include_mute_solo {
                    base_track.fader.mute = cand_track.fader.mute;
                    base_track.fader.solo = cand_track.fader.solo;
                    base_track.fader.solo_safe = cand_track.fader.solo_safe;
                }
                if scope.flags.include_polarity {
                    base_track.fader.polarity = cand_track.fader.polarity;
                }
                if scope.flags.include_pan {
                    base_track.pan = cand_track.pan.clone();
                }
                if scope.flags.include_routing {
                    base_track.routing = cand_track.routing.clone();
                }
                if scope.flags.include_sends {
                    base_track.sends = cand_track.sends.clone();
                }
                if scope.flags.include_inserts {
                    base_track.inserts = cand_track.inserts.clone();
                } else if scope.flags.include_insert_params {
                    for (slot_idx, base_ins) in &mut base_track.inserts {
                        if let Some(cand_ins) = cand_track.inserts.get(slot_idx)
                            && base_ins.plugin_id == cand_ins.plugin_id
                        {
                            base_ins.params = cand_ins.params.clone();
                        }
                    }
                }
                if scope.flags.include_eq_bands {
                    base_track.eq_bands = cand_track.eq_bands.clone();
                }
                if scope.flags.include_track_structure {
                    base_track.name = cand_track.name.clone();
                    base_track.color_tag = cand_track.color_tag.clone();
                    base_track.display_order = cand_track.display_order;
                }
            }
            (None, Some(cand_track)) => {
                if scope.flags.include_track_structure
                    && scope.track_filter.allows_track(cand_track)
                {
                    result.tracks.insert(track_id, cand_track.clone());
                }
            }
            (Some(_), None) => {
                if scope.flags.include_track_structure
                    && scope.track_filter.allows_track_id(&track_id)
                {
                    result.tracks.remove(&track_id);
                }
            }
            (None, None) => {}
        }
    }

    let mut conflicts = Vec::new();
    for (track_id, track) in &result.tracks {
        if !result.buses.contains_key(&track.routing.output_bus_id)
            && track.routing.output_bus_id.as_str() != "master"
        {
            conflicts.push(RecallConflict::MissingOutputBus {
                track_id: track_id.clone(),
                missing_bus_id: track.routing.output_bus_id.clone(),
            });
        }
        for (slot_idx, send) in &track.sends {
            if !result.buses.contains_key(&send.target_bus_id) {
                conflicts.push(RecallConflict::OrphanedSendTarget {
                    track_id: track_id.clone(),
                    slot_index: *slot_idx,
                    missing_bus_id: send.target_bus_id.clone(),
                });
            }
        }
        if let Some(base_track) = base.tracks.get(track_id) {
            let delta = i64::from(track.total_insert_latency_samples())
                - i64::from(base_track.total_insert_latency_samples());
            if delta != 0 {
                conflicts.push(RecallConflict::LatencyDeltaWarning {
                    track_id: Some(track_id.clone()),
                    delta_samples: delta,
                });
            }
        }
    }

    result.validate()?;

    Ok(ScopedRecallResult {
        resulting_snapshot: result,
        applied_patch: filtered,
        skipped_count,
        conflicts,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoudnessEstimate {
    pub integrated_lufs: f64,
    pub short_term_lufs: f64,
    pub true_peak_dbtp: f64,
}

impl LoudnessEstimate {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        validate_range("integrated_lufs", self.integrated_lufs, -70.0, 6.0)?;
        validate_range("short_term_lufs", self.short_term_lufs, -70.0, 6.0)?;
        validate_range("true_peak_dbtp", self.true_peak_dbtp, -96.0, 12.0)?;
        Ok(())
    }

    pub fn match_trim_db(&self, reference: &Self, max_abs_db: f64) -> f64 {
        let raw_delta = reference.integrated_lufs - self.integrated_lufs;
        raw_delta.clamp(-max_abs_db.abs(), max_abs_db.abs())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbSwitchConfig {
    pub crossfade_samples: usize,
    pub sample_rate_hz: u32,
    pub curve: CrossfadeCurve,
    pub max_gain_step_db: f64,
    pub dc_block_enabled: bool,
    pub dc_block_coeff: f64,
    pub auto_loudness_match: bool,
    pub loudness_match_max_db: f64,
    pub phase_align_latency: bool,
    pub recall_scope: RecallScope,
    pub debounce_samples: usize,
}

impl Default for AbSwitchConfig {
    fn default() -> Self {
        Self {
            crossfade_samples: 512,
            sample_rate_hz: 48_000,
            curve: CrossfadeCurve::EqualPower,
            max_gain_step_db: 12.0,
            dc_block_enabled: true,
            dc_block_coeff: 0.995,
            auto_loudness_match: false,
            loudness_match_max_db: 6.0,
            phase_align_latency: true,
            recall_scope: RecallScope::full_mix(),
            debounce_samples: 64,
        }
    }
}

impl AbSwitchConfig {
    pub fn validate(&self) -> Result<(), SnapshotSpecError> {
        if self.crossfade_samples == 0 {
            return Err(SnapshotSpecError::InvalidCrossfadeLength {
                samples: self.crossfade_samples,
            });
        }
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 384_000 {
            return Err(SnapshotSpecError::InvalidSampleRate {
                value_hz: self.sample_rate_hz,
            });
        }
        if !self.dc_block_coeff.is_finite()
            || self.dc_block_coeff <= 0.9
            || self.dc_block_coeff >= 0.999_99
        {
            return Err(SnapshotSpecError::InvalidDcCoeff {
                coeff: self.dc_block_coeff,
            });
        }
        validate_non_negative("max_gain_step_db", self.max_gain_step_db)?;
        validate_non_negative("loudness_match_max_db", self.loudness_match_max_db)?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbSlotState {
    pub label: String,
    pub snapshot: SessionSnapshot,
    pub fingerprint: u64,
    pub loudness: Option<LoudnessEstimate>,
    pub pinned: bool,
}

impl AbSlotState {
    pub fn new(label: impl Into<String>, snapshot: SessionSnapshot) -> Self {
        let fingerprint = snapshot.fingerprint();
        Self {
            label: label.into(),
            snapshot,
            fingerprint,
            loudness: None,
            pinned: false,
        }
    }

    pub fn update_snapshot(&mut self, snapshot: SessionSnapshot) -> Result<(), SnapshotSpecError> {
        if self.pinned {
            return Err(SnapshotSpecError::InvalidSlotOperation {
                reason: format!("槽位「{}」已锁定，无法覆盖", self.label),
            });
        }
        snapshot.validate()?;
        self.fingerprint = snapshot.fingerprint();
        self.snapshot = snapshot;
        Ok(())
    }

    pub fn set_loudness(&mut self, estimate: LoudnessEstimate) -> Result<(), SnapshotSpecError> {
        estimate.validate()?;
        self.loudness = Some(estimate);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleFrame {
    pub left: f64,
    pub right: f64,
}

impl SampleFrame {
    pub fn zero() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn scaled(self, gain: f64) -> Self {
        Self {
            left: self.left * gain,
            right: self.right * gain,
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            left: self.left + other.left,
            right: self.right + other.right,
        }
    }

    pub fn peak(self) -> f64 {
        self.left.abs().max(self.right.abs())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfadeState {
    pub phase: SwitchPhase,
    pub from_slot: ComparisonSlot,
    pub to_slot: ComparisonSlot,
    pub cursor_samples: usize,
    pub total_samples: usize,
    pub weight_a: f64,
    pub weight_b: f64,
}

impl CrossfadeState {
    fn settled(active: ComparisonSlot) -> Self {
        let (weight_a, weight_b) = match active {
            ComparisonSlot::SlotA => (1.0, 0.0),
            ComparisonSlot::SlotB => (0.0, 1.0),
        };
        Self {
            phase: SwitchPhase::Idle,
            from_slot: active,
            to_slot: active,
            cursor_samples: 0,
            total_samples: 0,
            weight_a,
            weight_b,
        }
    }

    pub fn progress(&self) -> f64 {
        if self.total_samples == 0 {
            1.0
        } else {
            (self.cursor_samples as f64 / self.total_samples as f64).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransitionTelemetry {
    pub switch_count: u64,
    pub rejected_debounce_count: u64,
    pub peak_step_delta: f64,
    pub max_latency_delta_samples: i64,
    pub last_compensation_db: f64,
    pub last_transition_samples: usize,
    pub dc_offset_left: f64,
    pub dc_offset_right: f64,
}

impl Default for TransitionTelemetry {
    fn default() -> Self {
        Self {
            switch_count: 0,
            rejected_debounce_count: 0,
            peak_step_delta: 0.0,
            max_latency_delta_samples: 0,
            last_compensation_db: 0.0,
            last_transition_samples: 0,
            dc_offset_left: 0.0,
            dc_offset_right: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbSwitchPlan {
    pub from_slot: ComparisonSlot,
    pub to_slot: ComparisonSlot,
    pub crossfade_samples: usize,
    pub curve: CrossfadeCurve,
    pub latency_delta_samples: i64,
    pub loudness_trim_db: f64,
    pub scoped_diff_count: usize,
    pub affected_track_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbSwitchEvent {
    pub sequence: u64,
    pub from_slot: ComparisonSlot,
    pub to_slot: ComparisonSlot,
    pub crossfade_samples: usize,
    pub loudness_trim_db: f64,
    pub latency_delta_samples: i64,
}

pub struct AbCompareEngine {
    pub slot_a: AbSlotState,
    pub slot_b: AbSlotState,
    pub config: AbSwitchConfig,
    pub active_slot: ComparisonSlot,
    pub crossfade: CrossfadeState,
    pub telemetry: TransitionTelemetry,
    dc_prev_in: SampleFrame,
    dc_prev_out: SampleFrame,
    last_output: SampleFrame,
    cooldown_remaining: usize,
    active_trim_a: f64,
    active_trim_b: f64,
    pub history: Vec<AbSwitchEvent>,
}

impl AbCompareEngine {
    pub fn new(
        snapshot_a: SessionSnapshot,
        snapshot_b: SessionSnapshot,
        config: AbSwitchConfig,
    ) -> Result<Self, SnapshotSpecError> {
        snapshot_a.validate()?;
        snapshot_b.validate()?;
        config.validate()?;
        if snapshot_a.metadata.sample_rate_hz != snapshot_b.metadata.sample_rate_hz {
            return Err(SnapshotSpecError::SampleRateMismatch {
                source_hz: snapshot_a.metadata.sample_rate_hz,
                target_hz: snapshot_b.metadata.sample_rate_hz,
            });
        }
        Ok(Self {
            slot_a: AbSlotState::new("方案 A", snapshot_a),
            slot_b: AbSlotState::new("方案 B", snapshot_b),
            config,
            active_slot: ComparisonSlot::SlotA,
            crossfade: CrossfadeState::settled(ComparisonSlot::SlotA),
            telemetry: TransitionTelemetry::default(),
            dc_prev_in: SampleFrame::zero(),
            dc_prev_out: SampleFrame::zero(),
            last_output: SampleFrame::zero(),
            cooldown_remaining: 0,
            active_trim_a: 1.0,
            active_trim_b: 1.0,
            history: Vec::new(),
        })
    }

    pub fn active_snapshot(&self) -> &SessionSnapshot {
        match self.active_slot {
            ComparisonSlot::SlotA => &self.slot_a.snapshot,
            ComparisonSlot::SlotB => &self.slot_b.snapshot,
        }
    }

    pub fn inactive_snapshot(&self) -> &SessionSnapshot {
        match self.active_slot {
            ComparisonSlot::SlotA => &self.slot_b.snapshot,
            ComparisonSlot::SlotB => &self.slot_a.snapshot,
        }
    }

    pub fn compare_slots(
        &self,
        tolerance: &DiffToleranceConfig,
    ) -> Result<SnapshotDiffPatch, SnapshotSpecError> {
        diff_snapshots(&self.slot_a.snapshot, &self.slot_b.snapshot, tolerance)
    }

    pub fn compute_loudness_trim_db(&self, target_slot: ComparisonSlot) -> f64 {
        if !self.config.auto_loudness_match {
            return 0.0;
        }
        let (target_l, ref_l) = match target_slot {
            ComparisonSlot::SlotA => (self.slot_a.loudness, self.slot_b.loudness),
            ComparisonSlot::SlotB => (self.slot_b.loudness, self.slot_a.loudness),
        };
        match (target_l, ref_l) {
            (Some(t), Some(r)) => t.match_trim_db(&r, self.config.loudness_match_max_db),
            _ => 0.0,
        }
    }

    pub fn request_switch(
        &mut self,
        target_slot: ComparisonSlot,
        scope_override: Option<&RecallScope>,
    ) -> Result<AbSwitchPlan, SnapshotSpecError> {
        if self.cooldown_remaining > 0 && self.crossfade.phase == SwitchPhase::Idle {
            self.telemetry.rejected_debounce_count += 1;
            return Err(SnapshotSpecError::DebounceActive {
                remaining_samples: self.cooldown_remaining,
            });
        }
        let scope = scope_override.unwrap_or(&self.config.recall_scope);
        let diff = self.compare_slots(&DiffToleranceConfig::default())?;
        let scoped = filter_patch_by_scope(&diff, scope);

        let from_slot = self.active_slot;
        let lat_a = i64::from(self.slot_a.snapshot.total_latency_samples());
        let lat_b = i64::from(self.slot_b.snapshot.total_latency_samples());
        let latency_delta = match target_slot {
            ComparisonSlot::SlotA => lat_a - lat_b,
            ComparisonSlot::SlotB => lat_b - lat_a,
        };
        let loudness_trim_db = self.compute_loudness_trim_db(target_slot);

        match target_slot {
            ComparisonSlot::SlotA => {
                self.active_trim_a = db_to_linear(loudness_trim_db);
                self.active_trim_b = 1.0;
            }
            ComparisonSlot::SlotB => {
                self.active_trim_b = db_to_linear(loudness_trim_db);
                self.active_trim_a = 1.0;
            }
        }

        if target_slot != from_slot {
            self.crossfade = CrossfadeState {
                phase: SwitchPhase::Crossfading,
                from_slot,
                to_slot: target_slot,
                cursor_samples: 0,
                total_samples: self.config.crossfade_samples,
                weight_a: self.crossfade.weight_a,
                weight_b: self.crossfade.weight_b,
            };
            self.cooldown_remaining = self.config.debounce_samples;
            self.telemetry.switch_count += 1;
            self.telemetry.last_compensation_db = loudness_trim_db;
            self.telemetry.last_transition_samples = self.config.crossfade_samples;
            if latency_delta.abs() > self.telemetry.max_latency_delta_samples.abs() {
                self.telemetry.max_latency_delta_samples = latency_delta;
            }
            self.history.push(AbSwitchEvent {
                sequence: self.telemetry.switch_count,
                from_slot,
                to_slot: target_slot,
                crossfade_samples: self.config.crossfade_samples,
                loudness_trim_db,
                latency_delta_samples: latency_delta,
            });
        }

        Ok(AbSwitchPlan {
            from_slot,
            to_slot: target_slot,
            crossfade_samples: self.config.crossfade_samples,
            curve: self.config.curve,
            latency_delta_samples: latency_delta,
            loudness_trim_db,
            scoped_diff_count: scoped.entries.len(),
            affected_track_count: scoped.summary.affected_tracks.len(),
        })
    }

    pub fn advance_samples(&mut self, sample_count: usize) -> SwitchPhase {
        if self.cooldown_remaining > 0 {
            self.cooldown_remaining = self.cooldown_remaining.saturating_sub(sample_count);
        }
        if self.crossfade.phase == SwitchPhase::Crossfading {
            let next = self.crossfade.cursor_samples.saturating_add(sample_count);
            if next >= self.crossfade.total_samples {
                self.crossfade.cursor_samples = self.crossfade.total_samples;
                self.active_slot = self.crossfade.to_slot;
                let (wa, wb) = match self.active_slot {
                    ComparisonSlot::SlotA => (1.0, 0.0),
                    ComparisonSlot::SlotB => (0.0, 1.0),
                };
                self.crossfade.weight_a = wa;
                self.crossfade.weight_b = wb;
                self.crossfade.phase = SwitchPhase::Settled;
            } else {
                self.crossfade.cursor_samples = next;
                let progress = self.crossfade.progress();
                let (w_from, w_to) = self.config.curve.weights(progress);
                match (self.crossfade.from_slot, self.crossfade.to_slot) {
                    (ComparisonSlot::SlotA, ComparisonSlot::SlotB) => {
                        self.crossfade.weight_a = w_from;
                        self.crossfade.weight_b = w_to;
                    }
                    (ComparisonSlot::SlotB, ComparisonSlot::SlotA) => {
                        self.crossfade.weight_a = w_to;
                        self.crossfade.weight_b = w_from;
                    }
                    _ => {}
                }
            }
        }
        self.crossfade.phase
    }

    pub fn process_stereo_block(
        &mut self,
        input_a: &[SampleFrame],
        input_b: &[SampleFrame],
        output: &mut [SampleFrame],
    ) -> Result<(), SnapshotSpecError> {
        if input_a.len() != input_b.len() || input_a.len() != output.len() {
            return Err(SnapshotSpecError::BufferLengthMismatch {
                input_a: input_a.len(),
                input_b: input_b.len(),
                output: output.len(),
            });
        }

        let dc_coeff = self.config.dc_block_coeff;
        let dc_enabled = self.config.dc_block_enabled;

        for idx in 0..input_a.len() {
            let (wa, wb) = (self.crossfade.weight_a, self.crossfade.weight_b);
            let sample_a = input_a[idx].scaled(wa * self.active_trim_a);
            let sample_b = input_b[idx].scaled(wb * self.active_trim_b);
            let mixed = sample_a.add(sample_b);

            let filtered = if dc_enabled {
                let out_l = mixed.left - self.dc_prev_in.left + dc_coeff * self.dc_prev_out.left;
                let out_r = mixed.right - self.dc_prev_in.right + dc_coeff * self.dc_prev_out.right;
                self.dc_prev_in = mixed;
                self.dc_prev_out = SampleFrame {
                    left: out_l,
                    right: out_r,
                };
                self.telemetry.dc_offset_left = out_l;
                self.telemetry.dc_offset_right = out_r;
                self.dc_prev_out
            } else {
                mixed
            };

            let step_l = (filtered.left - self.last_output.left).abs();
            let step_r = (filtered.right - self.last_output.right).abs();
            let step = step_l.max(step_r);
            if step > self.telemetry.peak_step_delta {
                self.telemetry.peak_step_delta = step;
            }
            self.last_output = filtered;
            output[idx] = filtered;

            if self.crossfade.phase == SwitchPhase::Crossfading {
                self.advance_samples(1);
            } else if self.cooldown_remaining > 0 {
                self.cooldown_remaining -= 1;
            }
        }
        Ok(())
    }

    pub fn interpolate_fader_gain_db(&self, track_id: &TrackId) -> Result<f64, SnapshotSpecError> {
        let ta = self.slot_a.snapshot.tracks.get(track_id).ok_or_else(|| {
            SnapshotSpecError::MissingTrack {
                track_id: track_id.as_str().to_string(),
            }
        })?;
        let tb = self.slot_b.snapshot.tracks.get(track_id).ok_or_else(|| {
            SnapshotSpecError::MissingTrack {
                track_id: track_id.as_str().to_string(),
            }
        })?;
        let sum = self.crossfade.weight_a + self.crossfade.weight_b;
        let norm_a = if sum > 0.0 {
            self.crossfade.weight_a / sum
        } else {
            0.5
        };
        let norm_b = if sum > 0.0 {
            self.crossfade.weight_b / sum
        } else {
            0.5
        };
        Ok(ta.fader.gain_db * norm_a + tb.fader.gain_db * norm_b)
    }

    pub fn interpolate_pan(&self, track_id: &TrackId) -> Result<f64, SnapshotSpecError> {
        let ta = self.slot_a.snapshot.tracks.get(track_id).ok_or_else(|| {
            SnapshotSpecError::MissingTrack {
                track_id: track_id.as_str().to_string(),
            }
        })?;
        let tb = self.slot_b.snapshot.tracks.get(track_id).ok_or_else(|| {
            SnapshotSpecError::MissingTrack {
                track_id: track_id.as_str().to_string(),
            }
        })?;
        let sum = self.crossfade.weight_a + self.crossfade.weight_b;
        let norm_a = if sum > 0.0 {
            self.crossfade.weight_a / sum
        } else {
            0.5
        };
        let norm_b = if sum > 0.0 {
            self.crossfade.weight_b / sum
        } else {
            0.5
        };
        Ok(ta.pan.pan_main * norm_a + tb.pan.pan_main * norm_b)
    }

    pub fn copy_slot(
        &mut self,
        source: ComparisonSlot,
        target: ComparisonSlot,
        scope: &RecallScope,
        tolerance: &DiffToleranceConfig,
    ) -> Result<ScopedRecallResult, SnapshotSpecError> {
        if source == target {
            return Err(SnapshotSpecError::InvalidSlotOperation {
                reason: "源槽位与目标槽位不能相同".to_string(),
            });
        }
        let result = match (source, target) {
            (ComparisonSlot::SlotA, ComparisonSlot::SlotB) => {
                if self.slot_b.pinned {
                    return Err(SnapshotSpecError::InvalidSlotOperation {
                        reason: "槽位 B 已锁定，无法执行局部复制".to_string(),
                    });
                }
                let recalled = apply_scoped_recall(
                    &self.slot_b.snapshot,
                    &self.slot_a.snapshot,
                    scope,
                    tolerance,
                )?;
                self.slot_b
                    .update_snapshot(recalled.resulting_snapshot.clone())?;
                recalled
            }
            (ComparisonSlot::SlotB, ComparisonSlot::SlotA) => {
                if self.slot_a.pinned {
                    return Err(SnapshotSpecError::InvalidSlotOperation {
                        reason: "槽位 A 已锁定，无法执行局部复制".to_string(),
                    });
                }
                let recalled = apply_scoped_recall(
                    &self.slot_a.snapshot,
                    &self.slot_b.snapshot,
                    scope,
                    tolerance,
                )?;
                self.slot_a
                    .update_snapshot(recalled.resulting_snapshot.clone())?;
                recalled
            }
            _ => {
                return Err(SnapshotSpecError::InvalidSlotOperation {
                    reason: "非法的槽位复制组合".to_string(),
                });
            }
        };
        Ok(result)
    }

    pub fn swap_slots(&mut self) -> Result<(), SnapshotSpecError> {
        if self.slot_a.pinned || self.slot_b.pinned {
            return Err(SnapshotSpecError::InvalidSlotOperation {
                reason: "存在已锁定的槽位，无法执行交换".to_string(),
            });
        }
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
        self.active_slot = self.active_slot.other();
        std::mem::swap(&mut self.crossfade.weight_a, &mut self.crossfade.weight_b);
        Ok(())
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = TransitionTelemetry::default();
        self.dc_prev_in = SampleFrame::zero();
        self.dc_prev_out = SampleFrame::zero();
    }

    pub fn verify_continuity_bounds(signal: &[SampleFrame], max_step: f64) -> bool {
        if signal.len() <= 1 {
            return true;
        }
        for pair in signal.windows(2) {
            let dl = (pair[1].left - pair[0].left).abs();
            let dr = (pair[1].right - pair[0].right).abs();
            if dl > max_step || dr > max_step || !dl.is_finite() || !dr.is_finite() {
                return false;
            }
        }
        true
    }

    pub fn export_report_zh(&self) -> String {
        let diff_count = self
            .compare_slots(&DiffToleranceConfig::default())
            .map(|d| d.entries.len())
            .unwrap_or(0);
        format!(
            "A/B 切换引擎报告：当前激活={}，阶段={}，曲线={}，交叉淡化={} 采样，差异项={}，累计切换={} 次，峰值步进={:.6}，响度补偿={:+.2} dB",
            self.active_slot.label_zh(),
            self.crossfade.phase.label_zh(),
            self.config.curve.label_zh(),
            self.config.crossfade_samples,
            diff_count,
            self.telemetry.switch_count,
            self.telemetry.peak_step_delta,
            self.telemetry.last_compensation_db
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct SnapshotRegistry {
    snapshots: BTreeMap<SnapshotId, SessionSnapshot>,
    labels: BTreeMap<String, SnapshotId>,
}

impl SnapshotRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, snapshot: SessionSnapshot) -> Result<(), SnapshotSpecError> {
        snapshot.validate()?;
        if self.snapshots.contains_key(&snapshot.snapshot_id) {
            return Err(SnapshotSpecError::DuplicateSnapshot {
                snapshot_id: snapshot.snapshot_id.as_str().to_string(),
            });
        }
        self.snapshots
            .insert(snapshot.snapshot_id.clone(), snapshot);
        Ok(())
    }

    pub fn get(&self, id: &SnapshotId) -> Result<&SessionSnapshot, SnapshotSpecError> {
        self.snapshots
            .get(id)
            .ok_or_else(|| SnapshotSpecError::MissingSnapshot {
                snapshot_id: id.as_str().to_string(),
            })
    }

    pub fn remove(&mut self, id: &SnapshotId) -> Result<SessionSnapshot, SnapshotSpecError> {
        self.labels.retain(|_, v| v != id);
        self.snapshots
            .remove(id)
            .ok_or_else(|| SnapshotSpecError::MissingSnapshot {
                snapshot_id: id.as_str().to_string(),
            })
    }

    pub fn assign_label(
        &mut self,
        label: impl Into<String>,
        id: SnapshotId,
    ) -> Result<(), SnapshotSpecError> {
        if !self.snapshots.contains_key(&id) {
            return Err(SnapshotSpecError::MissingSnapshot {
                snapshot_id: id.as_str().to_string(),
            });
        }
        let key = label.into();
        if key.trim().is_empty() {
            return Err(SnapshotSpecError::EmptyIdentifier { field: "label" });
        }
        self.labels.insert(key, id);
        Ok(())
    }

    pub fn resolve_label(&self, label: &str) -> Result<&SessionSnapshot, SnapshotSpecError> {
        let id = self
            .labels
            .get(label)
            .ok_or_else(|| SnapshotSpecError::MissingSnapshot {
                snapshot_id: label.to_string(),
            })?;
        self.get(id)
    }

    pub fn list_ids(&self) -> Vec<SnapshotId> {
        self.snapshots.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    pub fn diff_pair(
        &self,
        source_id: &SnapshotId,
        target_id: &SnapshotId,
        tolerance: &DiffToleranceConfig,
    ) -> Result<SnapshotDiffPatch, SnapshotSpecError> {
        let src = self.get(source_id)?;
        let dst = self.get(target_id)?;
        diff_snapshots(src, dst, tolerance)
    }
}

#[cfg(test)]
mod tests;
