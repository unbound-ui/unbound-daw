use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MATRIX_SCHEMA_VERSION: u32 = 1;
const MIN_GAIN_FLOOR_DB: f64 = -120.0;
const MAX_SUPPORTED_CHANNELS: usize = 256;
const MAX_MATRIX_CROSSPOINTS: usize = 4096;
const MAX_PAN_VALUE: f64 = 1.0;
const MIN_PAN_VALUE: f64 = -1.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_TRIM_DB: f64 = -96.0;
const OPS_PER_ACTIVE_CROSSPOINT: u64 = 6;
const OPS_PER_STEREO_PAN_COMPUTE: u64 = 4;
const OPS_PER_POLARITY_INVERT: u64 = 1;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const SQRT_HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirectMonitorMode {
    Off,
    InputOnly,
    AutoOnRecord,
    AlwaysOn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLaw {
    Linear,
    EqualPowerMinus3Db,
    ConstantPowerMinus4_5Db,
    BalancedMinus6Db,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelPolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AsioMonitorError {
    EmptyName(&'static str),
    DuplicateInputChannel(u16),
    DuplicateOutputChannel(u16),
    UnknownInputChannel(u16),
    UnknownOutputChannel(u16),
    InvalidChannelCount {
        label: &'static str,
        count: usize,
        max: usize,
    },
    InvalidGainDb(f64),
    GainOutOfHardwareRange {
        requested_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidPan(f64),
    InvalidTrimDb(f64),
    InvalidLinearGain(f64),
    MatrixCapacityExceeded {
        current: usize,
        max: usize,
    },
    InvalidSampleRate(u32),
    UnsupportedSampleRate(u32),
    HardwareBufferNotSupported {
        requested: u32,
        min: u32,
        max: u32,
    },
    InvalidGainBounds {
        min_db: f64,
        max_db: f64,
    },
    InvalidBufferBounds {
        min: u32,
        max: u32,
    },
    EmptySampleRateSet,
    StereoPairMisaligned {
        left: u16,
        right: u16,
    },
    HardwareBudgetExceeded {
        required_ops: u64,
        max_ops: u64,
    },
    UnsupportedModeForDevice(DirectMonitorMode),
    UnsupportedFeature(&'static str),
    SnapshotVersionMismatch {
        expected: u32,
        actual: u32,
    },
}

impl fmt::Display for AsioMonitorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(label) => write!(f, "{label}名称不能为空"),
            Self::DuplicateInputChannel(ch) => write!(f, "输入通道 {ch} 重复注册"),
            Self::DuplicateOutputChannel(ch) => write!(f, "输出总线 {ch} 重复注册"),
            Self::UnknownInputChannel(ch) => write!(f, "未找到输入通道 {ch}"),
            Self::UnknownOutputChannel(ch) => write!(f, "未找到输出总线 {ch}"),
            Self::InvalidChannelCount { label, count, max } => {
                write!(f, "{label}数量非法：当前 {count}，允许上限 {max}")
            }
            Self::InvalidGainDb(db) => write!(f, "增益数值无效：{db} dB"),
            Self::GainOutOfHardwareRange {
                requested_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "增益 {requested_db} dB 超出硬件范围 [{min_db}, {max_db}] dB"
                )
            }
            Self::InvalidPan(pan) => write!(f, "声像参数超出 [-1.0, 1.0] 范围：{pan}"),
            Self::InvalidTrimDb(db) => write!(f, "输出微调增益超出有效范围：{db} dB"),
            Self::InvalidLinearGain(v) => write!(f, "线性增益数值非法：{v}"),
            Self::MatrixCapacityExceeded { current, max } => {
                write!(f, "直通监听矩阵交叉点已达上限：当前 {current}，上限 {max}")
            }
            Self::InvalidSampleRate(sr) => write!(f, "采样率非法：{sr} Hz"),
            Self::UnsupportedSampleRate(sr) => write!(f, "当前硬件不支持采样率：{sr} Hz"),
            Self::HardwareBufferNotSupported {
                requested,
                min,
                max,
            } => {
                write!(f, "缓冲帧数 {requested} 超出硬件支持范围 [{min}, {max}]")
            }
            Self::InvalidGainBounds { min_db, max_db } => {
                write!(f, "硬件增益上下限非法：min={min_db} dB，max={max_db} dB")
            }
            Self::InvalidBufferBounds { min, max } => {
                write!(f, "硬件缓冲帧数上下限非法：min={min}，max={max}")
            }
            Self::EmptySampleRateSet => write!(f, "硬件支持的采样率集合不能为空"),
            Self::StereoPairMisaligned { left, right } => {
                write!(f, "立体声配对通道未对齐：left={left}，right={right}")
            }
            Self::HardwareBudgetExceeded {
                required_ops,
                max_ops,
            } => {
                write!(
                    f,
                    "硬件混音算力预算超限：需要 {required_ops} ops/frame，上限 {max_ops} ops/frame"
                )
            }
            Self::UnsupportedModeForDevice(mode) => {
                write!(f, "当前设备不支持直通监听模式：{mode:?}")
            }
            Self::UnsupportedFeature(feature) => {
                write!(f, "当前硬件不支持特性：{feature}")
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                write!(f, "快照版本不匹配：期望 v{expected}，实际 v{actual}")
            }
        }
    }
}

impl std::error::Error for AsioMonitorError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioHardwareCapabilities {
    pub device_name: String,
    pub max_input_channels: u16,
    pub max_output_channels: u16,
    pub supports_input_monitor: bool,
    pub supports_gain_control: bool,
    pub supports_pan_control: bool,
    pub supports_phase_invert: bool,
    pub supports_hardware_mute: bool,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub supported_sample_rates: BTreeSet<u32>,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub max_dsp_ops_per_frame: u64,
}

impl AsioHardwareCapabilities {
    pub fn validate(&self) -> Result<(), AsioMonitorError> {
        if self.device_name.trim().is_empty() {
            return Err(AsioMonitorError::EmptyName("ASIO 设备"));
        }
        let in_count = usize::from(self.max_input_channels);
        if in_count == 0 || in_count > MAX_SUPPORTED_CHANNELS {
            return Err(AsioMonitorError::InvalidChannelCount {
                label: "输入通道",
                count: in_count,
                max: MAX_SUPPORTED_CHANNELS,
            });
        }
        let out_count = usize::from(self.max_output_channels);
        if out_count == 0 || out_count > MAX_SUPPORTED_CHANNELS {
            return Err(AsioMonitorError::InvalidChannelCount {
                label: "输出总线",
                count: out_count,
                max: MAX_SUPPORTED_CHANNELS,
            });
        }
        if !self.min_gain_db.is_finite()
            || !self.max_gain_db.is_finite()
            || self.min_gain_db >= self.max_gain_db
            || self.min_gain_db < MIN_GAIN_FLOOR_DB
        {
            return Err(AsioMonitorError::InvalidGainBounds {
                min_db: self.min_gain_db,
                max_db: self.max_gain_db,
            });
        }
        if self.supported_sample_rates.is_empty() {
            return Err(AsioMonitorError::EmptySampleRateSet);
        }
        for &rate in &self.supported_sample_rates {
            if rate == 0 {
                return Err(AsioMonitorError::InvalidSampleRate(rate));
            }
        }
        if self.min_buffer_frames == 0 || self.min_buffer_frames > self.max_buffer_frames {
            return Err(AsioMonitorError::InvalidBufferBounds {
                min: self.min_buffer_frames,
                max: self.max_buffer_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputChannelSpec {
    pub channel_index: u16,
    pub label: String,
    pub is_stereo_linked: bool,
    pub partner_index: Option<u16>,
    pub record_armed: bool,
    pub mode: DirectMonitorMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputBusSpec {
    pub output_index: u16,
    pub label: String,
    pub is_stereo_bus: bool,
    pub trim_db: f64,
    pub master_mute: bool,
    pub headphone_cue: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CrosspointId {
    pub input_index: u16,
    pub output_index: u16,
}

impl CrosspointId {
    pub fn new(input_index: u16, output_index: u16) -> Self {
        Self {
            input_index,
            output_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosspointState {
    pub enabled: bool,
    pub gain_db: f64,
    pub pan: f64,
    pub pan_law: PanLaw,
    pub polarity: ChannelPolarity,
    pub muted: bool,
    pub solo: bool,
}

impl Default for CrosspointState {
    fn default() -> Self {
        Self {
            enabled: true,
            gain_db: 0.0,
            pan: 0.0,
            pan_law: PanLaw::EqualPowerMinus3Db,
            polarity: ChannelPolarity::Normal,
            muted: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosspointGains {
    pub left_linear: f64,
    pub right_linear: f64,
}

impl CrosspointGains {
    pub fn silence() -> Self {
        Self {
            left_linear: 0.0,
            right_linear: 0.0,
        }
    }

    pub fn is_silent(&self) -> bool {
        self.left_linear == 0.0 && self.right_linear == 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixBudgetReport {
    pub active_crosspoints: usize,
    pub estimated_ops_per_frame: u64,
    pub max_ops_per_frame: u64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixSummary {
    pub input_count: usize,
    pub output_count: usize,
    pub crosspoint_count: usize,
    pub active_crosspoint_count: usize,
    pub solo_input_count: usize,
    pub muted_crosspoint_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSnapshot {
    pub schema_version: u32,
    pub sample_rate: u32,
    pub buffer_frames: u32,
    pub inputs: BTreeMap<u16, InputChannelSpec>,
    pub outputs: BTreeMap<u16, OutputBusSpec>,
    pub crosspoints: BTreeMap<CrosspointId, CrosspointState>,
}

#[derive(Debug, Clone)]
pub struct DirectMonitorMatrix {
    capabilities: AsioHardwareCapabilities,
    active_sample_rate: u32,
    active_buffer_frames: u32,
    inputs: BTreeMap<u16, InputChannelSpec>,
    outputs: BTreeMap<u16, OutputBusSpec>,
    crosspoints: BTreeMap<CrosspointId, CrosspointState>,
}

pub fn db_to_linear(db: f64) -> Result<f64, AsioMonitorError> {
    if !db.is_finite() {
        return Err(AsioMonitorError::InvalidGainDb(db));
    }
    if db <= MIN_GAIN_FLOOR_DB {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, AsioMonitorError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(AsioMonitorError::InvalidLinearGain(linear));
    }
    if linear == 0.0 {
        return Ok(MIN_GAIN_FLOOR_DB);
    }
    let db = 20.0 * linear.log10();
    Ok(db.max(MIN_GAIN_FLOOR_DB))
}

pub fn compute_pan_coefficients(pan: f64, law: PanLaw) -> Result<(f64, f64), AsioMonitorError> {
    if !pan.is_finite() || !(MIN_PAN_VALUE..=MAX_PAN_VALUE).contains(&pan) {
        return Err(AsioMonitorError::InvalidPan(pan));
    }
    let norm = (pan + 1.0) * 0.5;
    let pair = match law {
        PanLaw::Linear => (1.0 - norm, norm),
        PanLaw::EqualPowerMinus3Db => {
            let angle = norm * HALF_PI;
            (angle.cos(), angle.sin())
        }
        PanLaw::ConstantPowerMinus4_5Db => {
            let angle = norm * HALF_PI;
            let left_lin = 1.0 - norm;
            let right_lin = norm;
            let left = (angle.cos() * left_lin).sqrt();
            let right = (angle.sin() * right_lin).sqrt();
            (left, right)
        }
        PanLaw::BalancedMinus6Db => {
            let left = (1.0 - norm) * SQRT_HALF * core::f64::consts::SQRT_2;
            let right = norm * SQRT_HALF * core::f64::consts::SQRT_2;
            (left, right)
        }
    };
    Ok(pair)
}

pub fn compute_crosspoint_gains(
    state: &CrosspointState,
    output_trim_db: f64,
    effective_mute: bool,
) -> Result<CrosspointGains, AsioMonitorError> {
    if !state.gain_db.is_finite() {
        return Err(AsioMonitorError::InvalidGainDb(state.gain_db));
    }
    if !output_trim_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&output_trim_db) {
        return Err(AsioMonitorError::InvalidTrimDb(output_trim_db));
    }
    if !state.enabled || effective_mute || state.muted {
        return Ok(CrosspointGains::silence());
    }
    let base_gain = db_to_linear(state.gain_db + output_trim_db)?;
    let (pan_l, pan_r) = compute_pan_coefficients(state.pan, state.pan_law)?;
    let polarity_sign = match state.polarity {
        ChannelPolarity::Normal => 1.0,
        ChannelPolarity::Inverted => -1.0,
    };
    Ok(CrosspointGains {
        left_linear: base_gain * pan_l * polarity_sign,
        right_linear: base_gain * pan_r * polarity_sign,
    })
}

impl DirectMonitorMatrix {
    pub fn new(
        capabilities: AsioHardwareCapabilities,
        sample_rate: u32,
        buffer_frames: u32,
    ) -> Result<Self, AsioMonitorError> {
        capabilities.validate()?;
        if !capabilities.supported_sample_rates.contains(&sample_rate) {
            return Err(AsioMonitorError::UnsupportedSampleRate(sample_rate));
        }
        if buffer_frames < capabilities.min_buffer_frames
            || buffer_frames > capabilities.max_buffer_frames
        {
            return Err(AsioMonitorError::HardwareBufferNotSupported {
                requested: buffer_frames,
                min: capabilities.min_buffer_frames,
                max: capabilities.max_buffer_frames,
            });
        }
        Ok(Self {
            capabilities,
            active_sample_rate: sample_rate,
            active_buffer_frames: buffer_frames,
            inputs: BTreeMap::new(),
            outputs: BTreeMap::new(),
            crosspoints: BTreeMap::new(),
        })
    }

    pub fn capabilities(&self) -> &AsioHardwareCapabilities {
        &self.capabilities
    }

    pub fn active_sample_rate(&self) -> u32 {
        self.active_sample_rate
    }

    pub fn active_buffer_frames(&self) -> u32 {
        self.active_buffer_frames
    }

    pub fn register_input(&mut self, spec: InputChannelSpec) -> Result<(), AsioMonitorError> {
        if spec.label.trim().is_empty() {
            return Err(AsioMonitorError::EmptyName("输入通道"));
        }
        if spec.channel_index >= self.capabilities.max_input_channels {
            return Err(AsioMonitorError::InvalidChannelCount {
                label: "输入通道索引",
                count: usize::from(spec.channel_index) + 1,
                max: usize::from(self.capabilities.max_input_channels),
            });
        }
        if self.inputs.contains_key(&spec.channel_index) {
            return Err(AsioMonitorError::DuplicateInputChannel(spec.channel_index));
        }
        if spec.mode != DirectMonitorMode::Off && !self.capabilities.supports_input_monitor {
            return Err(AsioMonitorError::UnsupportedModeForDevice(spec.mode));
        }
        if spec.is_stereo_linked {
            match spec.partner_index {
                Some(partner) if partner != spec.channel_index => {
                    let diff = spec.channel_index.abs_diff(partner);
                    if diff != 1 {
                        return Err(AsioMonitorError::StereoPairMisaligned {
                            left: spec.channel_index.min(partner),
                            right: spec.channel_index.max(partner),
                        });
                    }
                    if partner >= self.capabilities.max_input_channels {
                        return Err(AsioMonitorError::StereoPairMisaligned {
                            left: spec.channel_index,
                            right: partner,
                        });
                    }
                }
                _ => {
                    return Err(AsioMonitorError::StereoPairMisaligned {
                        left: spec.channel_index,
                        right: spec.channel_index,
                    });
                }
            }
        }
        self.inputs.insert(spec.channel_index, spec);
        Ok(())
    }

    pub fn register_output(&mut self, spec: OutputBusSpec) -> Result<(), AsioMonitorError> {
        if spec.label.trim().is_empty() {
            return Err(AsioMonitorError::EmptyName("输出总线"));
        }
        if spec.output_index >= self.capabilities.max_output_channels {
            return Err(AsioMonitorError::InvalidChannelCount {
                label: "输出总线索引",
                count: usize::from(spec.output_index) + 1,
                max: usize::from(self.capabilities.max_output_channels),
            });
        }
        if self.outputs.contains_key(&spec.output_index) {
            return Err(AsioMonitorError::DuplicateOutputChannel(spec.output_index));
        }
        if !spec.trim_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&spec.trim_db) {
            return Err(AsioMonitorError::InvalidTrimDb(spec.trim_db));
        }
        self.outputs.insert(spec.output_index, spec);
        Ok(())
    }

    fn validate_crosspoint_state(&self, state: &CrosspointState) -> Result<(), AsioMonitorError> {
        if !state.gain_db.is_finite() {
            return Err(AsioMonitorError::InvalidGainDb(state.gain_db));
        }
        if state.gain_db < self.capabilities.min_gain_db
            || state.gain_db > self.capabilities.max_gain_db
        {
            return Err(AsioMonitorError::GainOutOfHardwareRange {
                requested_db: state.gain_db,
                min_db: self.capabilities.min_gain_db,
                max_db: self.capabilities.max_gain_db,
            });
        }
        if !self.capabilities.supports_gain_control && state.gain_db != 0.0 {
            return Err(AsioMonitorError::UnsupportedFeature("硬件增益控制"));
        }
        if !state.pan.is_finite() || !(MIN_PAN_VALUE..=MAX_PAN_VALUE).contains(&state.pan) {
            return Err(AsioMonitorError::InvalidPan(state.pan));
        }
        if !self.capabilities.supports_pan_control && state.pan != 0.0 {
            return Err(AsioMonitorError::UnsupportedFeature("硬件声像控制"));
        }
        if !self.capabilities.supports_phase_invert && state.polarity == ChannelPolarity::Inverted {
            return Err(AsioMonitorError::UnsupportedFeature("硬件反相控制"));
        }
        if !self.capabilities.supports_hardware_mute && state.muted {
            return Err(AsioMonitorError::UnsupportedFeature("硬件静音控制"));
        }
        Ok(())
    }

    pub fn set_crosspoint(
        &mut self,
        id: CrosspointId,
        state: CrosspointState,
    ) -> Result<(), AsioMonitorError> {
        if !self.inputs.contains_key(&id.input_index) {
            return Err(AsioMonitorError::UnknownInputChannel(id.input_index));
        }
        if !self.outputs.contains_key(&id.output_index) {
            return Err(AsioMonitorError::UnknownOutputChannel(id.output_index));
        }
        self.validate_crosspoint_state(&state)?;
        let is_new = !self.crosspoints.contains_key(&id);
        if is_new && self.crosspoints.len() >= MAX_MATRIX_CROSSPOINTS {
            return Err(AsioMonitorError::MatrixCapacityExceeded {
                current: self.crosspoints.len(),
                max: MAX_MATRIX_CROSSPOINTS,
            });
        }
        self.crosspoints.insert(id, state);
        Ok(())
    }

    pub fn remove_crosspoint(
        &mut self,
        id: CrosspointId,
    ) -> Result<Option<CrosspointState>, AsioMonitorError> {
        if !self.inputs.contains_key(&id.input_index) {
            return Err(AsioMonitorError::UnknownInputChannel(id.input_index));
        }
        if !self.outputs.contains_key(&id.output_index) {
            return Err(AsioMonitorError::UnknownOutputChannel(id.output_index));
        }
        Ok(self.crosspoints.remove(&id))
    }

    pub fn get_crosspoint(&self, id: CrosspointId) -> Option<&CrosspointState> {
        self.crosspoints.get(&id)
    }

    pub fn set_record_armed(
        &mut self,
        input_index: u16,
        armed: bool,
    ) -> Result<(), AsioMonitorError> {
        let input = self
            .inputs
            .get_mut(&input_index)
            .ok_or(AsioMonitorError::UnknownInputChannel(input_index))?;
        input.record_armed = armed;
        Ok(())
    }

    pub fn set_input_mode(
        &mut self,
        input_index: u16,
        mode: DirectMonitorMode,
    ) -> Result<(), AsioMonitorError> {
        if mode != DirectMonitorMode::Off && !self.capabilities.supports_input_monitor {
            return Err(AsioMonitorError::UnsupportedModeForDevice(mode));
        }
        let input = self
            .inputs
            .get_mut(&input_index)
            .ok_or(AsioMonitorError::UnknownInputChannel(input_index))?;
        input.mode = mode;
        Ok(())
    }

    pub fn set_output_mute(
        &mut self,
        output_index: u16,
        muted: bool,
    ) -> Result<(), AsioMonitorError> {
        let output = self
            .outputs
            .get_mut(&output_index)
            .ok_or(AsioMonitorError::UnknownOutputChannel(output_index))?;
        output.master_mute = muted;
        Ok(())
    }

    pub fn clear_all_solo(&mut self) {
        for state in self.crosspoints.values_mut() {
            state.solo = false;
        }
    }

    pub fn active_solo_inputs(&self) -> BTreeSet<u16> {
        let mut soloed = BTreeSet::new();
        for (id, state) in &self.crosspoints {
            if state.enabled && state.solo {
                soloed.insert(id.input_index);
            }
        }
        soloed
    }

    fn is_input_monitoring_active(input: &InputChannelSpec) -> bool {
        match input.mode {
            DirectMonitorMode::Off => false,
            DirectMonitorMode::InputOnly | DirectMonitorMode::AlwaysOn => true,
            DirectMonitorMode::AutoOnRecord => input.record_armed,
        }
    }

    pub fn evaluate_route(&self, id: CrosspointId) -> Result<CrosspointGains, AsioMonitorError> {
        let input = self
            .inputs
            .get(&id.input_index)
            .ok_or(AsioMonitorError::UnknownInputChannel(id.input_index))?;
        let output = self
            .outputs
            .get(&id.output_index)
            .ok_or(AsioMonitorError::UnknownOutputChannel(id.output_index))?;
        let Some(state) = self.crosspoints.get(&id) else {
            return Ok(CrosspointGains::silence());
        };
        let solo_set = self.active_solo_inputs();
        let muted_by_solo = !solo_set.is_empty() && !solo_set.contains(&id.input_index);
        let monitor_active = Self::is_input_monitoring_active(input);
        let effective_mute = !monitor_active || output.master_mute || muted_by_solo;
        compute_crosspoint_gains(state, output.trim_db, effective_mute)
    }

    pub fn compute_effective_matrix(
        &self,
    ) -> Result<BTreeMap<CrosspointId, CrosspointGains>, AsioMonitorError> {
        let mut result = BTreeMap::new();
        for &id in self.crosspoints.keys() {
            let gains = self.evaluate_route(id)?;
            result.insert(id, gains);
        }
        Ok(result)
    }

    pub fn estimate_dsp_ops_per_frame(&self) -> u64 {
        let solo_set = self.active_solo_inputs();
        let mut ops = 0_u64;
        for (id, state) in &self.crosspoints {
            let Some(input) = self.inputs.get(&id.input_index) else {
                continue;
            };
            let Some(output) = self.outputs.get(&id.output_index) else {
                continue;
            };
            let muted_by_solo = !solo_set.is_empty() && !solo_set.contains(&id.input_index);
            if !state.enabled
                || state.muted
                || output.master_mute
                || muted_by_solo
                || !Self::is_input_monitoring_active(input)
            {
                continue;
            }
            ops = ops.saturating_add(OPS_PER_ACTIVE_CROSSPOINT);
            if state.pan != 0.0 {
                ops = ops.saturating_add(OPS_PER_STEREO_PAN_COMPUTE);
            }
            if state.polarity == ChannelPolarity::Inverted {
                ops = ops.saturating_add(OPS_PER_POLARITY_INVERT);
            }
        }
        ops
    }

    pub fn validate_budget(&self) -> Result<MatrixBudgetReport, AsioMonitorError> {
        let effective = self.compute_effective_matrix()?;
        let active_crosspoints = effective.values().filter(|g| !g.is_silent()).count();
        let estimated_ops_per_frame = self.estimate_dsp_ops_per_frame();
        let max_ops_per_frame = self.capabilities.max_dsp_ops_per_frame;
        if estimated_ops_per_frame > max_ops_per_frame {
            return Err(AsioMonitorError::HardwareBudgetExceeded {
                required_ops: estimated_ops_per_frame,
                max_ops: max_ops_per_frame,
            });
        }
        Ok(MatrixBudgetReport {
            active_crosspoints,
            estimated_ops_per_frame,
            max_ops_per_frame,
            within_budget: true,
        })
    }

    pub fn mix_frame_stereo(
        &self,
        output_index: u16,
        input_samples: &BTreeMap<u16, f64>,
    ) -> Result<(f64, f64), AsioMonitorError> {
        if !self.outputs.contains_key(&output_index) {
            return Err(AsioMonitorError::UnknownOutputChannel(output_index));
        }
        let mut left_acc = 0.0_f64;
        let mut right_acc = 0.0_f64;
        for &id in self.crosspoints.keys() {
            if id.output_index != output_index {
                continue;
            }
            let sample = match input_samples.get(&id.input_index) {
                Some(&value) => value,
                None => 0.0,
            };
            if !sample.is_finite() {
                return Err(AsioMonitorError::InvalidLinearGain(sample));
            }
            let gains = self.evaluate_route(id)?;
            left_acc += sample * gains.left_linear;
            right_acc += sample * gains.right_linear;
        }
        Ok((left_acc, right_acc))
    }

    pub fn capture_snapshot(&self) -> MatrixSnapshot {
        MatrixSnapshot {
            schema_version: MATRIX_SCHEMA_VERSION,
            sample_rate: self.active_sample_rate,
            buffer_frames: self.active_buffer_frames,
            inputs: self.inputs.clone(),
            outputs: self.outputs.clone(),
            crosspoints: self.crosspoints.clone(),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &MatrixSnapshot) -> Result<(), AsioMonitorError> {
        if snapshot.schema_version != MATRIX_SCHEMA_VERSION {
            return Err(AsioMonitorError::SnapshotVersionMismatch {
                expected: MATRIX_SCHEMA_VERSION,
                actual: snapshot.schema_version,
            });
        }
        if !self
            .capabilities
            .supported_sample_rates
            .contains(&snapshot.sample_rate)
        {
            return Err(AsioMonitorError::UnsupportedSampleRate(
                snapshot.sample_rate,
            ));
        }
        if snapshot.buffer_frames < self.capabilities.min_buffer_frames
            || snapshot.buffer_frames > self.capabilities.max_buffer_frames
        {
            return Err(AsioMonitorError::HardwareBufferNotSupported {
                requested: snapshot.buffer_frames,
                min: self.capabilities.min_buffer_frames,
                max: self.capabilities.max_buffer_frames,
            });
        }
        let mut staged = Self::new(
            self.capabilities.clone(),
            snapshot.sample_rate,
            snapshot.buffer_frames,
        )?;
        for spec in snapshot.inputs.values() {
            staged.register_input(spec.clone())?;
        }
        for spec in snapshot.outputs.values() {
            staged.register_output(spec.clone())?;
        }
        for (&id, &state) in &snapshot.crosspoints {
            staged.set_crosspoint(id, state)?;
        }
        *self = staged;
        Ok(())
    }

    pub fn summary(&self) -> MatrixSummary {
        let solo_set = self.active_solo_inputs();
        let mut active_crosspoint_count = 0_usize;
        let mut muted_crosspoint_count = 0_usize;
        for (id, state) in &self.crosspoints {
            if state.muted {
                muted_crosspoint_count += 1;
            }
            if let Ok(gains) = self.evaluate_route(*id)
                && !gains.is_silent()
            {
                active_crosspoint_count += 1;
            }
        }
        MatrixSummary {
            input_count: self.inputs.len(),
            output_count: self.outputs.len(),
            crosspoint_count: self.crosspoints.len(),
            active_crosspoint_count,
            solo_input_count: solo_set.len(),
            muted_crosspoint_count,
        }
    }
}

#[cfg(test)]
mod tests;
