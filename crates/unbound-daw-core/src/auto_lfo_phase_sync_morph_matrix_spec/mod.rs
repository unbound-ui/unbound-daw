use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::TAU;
use std::fmt;

const MIN_FREQUENCY_HZ: f64 = 0.001;
const MAX_FREQUENCY_HZ: f64 = 2_000.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PULSE_WIDTH: f64 = 0.05;
const MAX_PULSE_WIDTH: f64 = 0.95;
const MAX_MORPH_POSITION: f64 = 4.0;
const ONE_SHOT_TERMINAL_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum LfoSpecError {
    InvalidFrequency(f64),
    InvalidBpm(f64),
    InvalidSampleRate(f64),
    InvalidSongPosition(f64),
    InvalidPhaseOffset(f64),
    InvalidMorphPosition(f64),
    InvalidPulseWidth(f64),
    InvalidTargetRange { min: f64, max: f64 },
    InvalidTargetBaseValue { base: f64, min: f64, max: f64 },
    EmptyTargetName,
    InvalidRouteDepth(f64),
    DuplicateLfoSource(u32),
    DuplicateTarget(u32),
    UnknownLfoSource(u32),
    UnknownTarget(u32),
    ZeroBlockFrames,
}

impl fmt::Display for LfoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrequency(val) => {
                write!(f, "自由频率无效：{val}，必须为允许范围内的有限正数")
            }
            Self::InvalidBpm(val) => {
                write!(f, "宿主速度无效：{val}，必须为允许范围内的有限正数")
            }
            Self::InvalidSampleRate(val) => {
                write!(f, "采样率无效：{val}，必须为允许范围内的有限正数")
            }
            Self::InvalidSongPosition(val) => {
                write!(f, "宿主节拍位置无效：{val}，必须为非负有限数值")
            }
            Self::InvalidPhaseOffset(val) => {
                write!(f, "初始相位偏移无效：{val}，必须位于零到一闭区间内")
            }
            Self::InvalidMorphPosition(val) => {
                write!(f, "波形变形位置无效：{val}，必须位于零到四闭区间内")
            }
            Self::InvalidPulseWidth(val) => {
                write!(f, "方波脉宽无效：{val}，必须位于允许范围内")
            }
            Self::InvalidTargetRange { min, max } => {
                write!(f, "调制目标区间无效：下限 {min} 必须严格小于上限 {max}")
            }
            Self::InvalidTargetBaseValue { base, min, max } => {
                write!(
                    f,
                    "调制目标基准值无效：{base}，必须位于区间 [{min}, {max}] 内"
                )
            }
            Self::EmptyTargetName => write!(f, "调制目标名称不能为空"),
            Self::InvalidRouteDepth(val) => {
                write!(f, "调制路由深度无效：{val}，必须位于负一到正一闭区间内")
            }
            Self::DuplicateLfoSource(id) => write!(f, "调制源编号 {id} 已存在，禁止重复注册"),
            Self::DuplicateTarget(id) => write!(f, "调制目标编号 {id} 已存在，禁止重复注册"),
            Self::UnknownLfoSource(id) => write!(f, "未找到编号为 {id} 的低频振荡器调制源"),
            Self::UnknownTarget(id) => write!(f, "未找到编号为 {id} 的调制目标"),
            Self::ZeroBlockFrames => write!(f, "批处理帧数必须大于零"),
        }
    }
}

impl Error for LfoSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LfoSourceId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModTargetId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteValue {
    FourBars,
    TwoBars,
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl NoteValue {
    pub fn straight_beats(self) -> f64 {
        match self {
            Self::FourBars => 16.0,
            Self::TwoBars => 8.0,
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubdivisionModifier {
    Straight,
    Dotted,
    Triplet,
}

impl SubdivisionModifier {
    pub fn duration_multiplier(self) -> f64 {
        match self {
            Self::Straight => 1.0,
            Self::Dotted => 1.5,
            Self::Triplet => 2.0 / 3.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatDivision {
    pub base: NoteValue,
    pub modifier: SubdivisionModifier,
}

impl BeatDivision {
    pub fn new(base: NoteValue, modifier: SubdivisionModifier) -> Self {
        Self { base, modifier }
    }

    pub fn beats_per_cycle(self) -> f64 {
        self.base.straight_beats() * self.modifier.duration_multiplier()
    }

    pub fn frequency_hz(self, bpm: f64) -> Result<f64, LfoSpecError> {
        validate_bpm(bpm)?;
        let beats_per_second = bpm / 60.0;
        Ok(beats_per_second / self.beats_per_cycle())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoRateMode {
    FreeHz(f64),
    TempoSync(BeatDivision),
}

impl LfoRateMode {
    pub fn validate(self) -> Result<(), LfoSpecError> {
        match self {
            Self::FreeHz(hz) => validate_frequency(hz),
            Self::TempoSync(_) => Ok(()),
        }
    }

    pub fn effective_frequency_hz(self, bpm: f64) -> Result<f64, LfoSpecError> {
        validate_bpm(bpm)?;
        match self {
            Self::FreeHz(hz) => {
                validate_frequency(hz)?;
                Ok(hz)
            }
            Self::TempoSync(div) => div.frequency_hz(bpm),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerMode {
    FreeRun,
    HostPhaseLock,
    Retrigger,
    OneShot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoPolarity {
    Bipolar,
    Unipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveformKind {
    Sine,
    Triangle,
    Sawtooth,
    Square,
    SampleAndHold,
}

impl WaveformKind {
    pub fn ordered_all() -> [WaveformKind; 5] {
        [
            Self::Sine,
            Self::Triangle,
            Self::Sawtooth,
            Self::Square,
            Self::SampleAndHold,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphCurve {
    Linear,
    SmoothStep,
}

impl MorphCurve {
    pub fn shape(self, t: f64) -> f64 {
        let clamped = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::SmoothStep => clamped * clamped * (3.0 - 2.0 * clamped),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformMorphSpec {
    pub morph_position: f64,
    pub pulse_width: f64,
    pub curve: MorphCurve,
}

impl WaveformMorphSpec {
    pub fn new(
        morph_position: f64,
        pulse_width: f64,
        curve: MorphCurve,
    ) -> Result<Self, LfoSpecError> {
        let spec = Self {
            morph_position,
            pulse_width,
            curve,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn from_normalized(
        normalized: f64,
        pulse_width: f64,
        curve: MorphCurve,
    ) -> Result<Self, LfoSpecError> {
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
            return Err(LfoSpecError::InvalidMorphPosition(
                normalized * MAX_MORPH_POSITION,
            ));
        }
        Self::new(normalized * MAX_MORPH_POSITION, pulse_width, curve)
    }

    pub fn from_waveform(kind: WaveformKind) -> Self {
        let pos = match kind {
            WaveformKind::Sine => 0.0,
            WaveformKind::Triangle => 1.0,
            WaveformKind::Sawtooth => 2.0,
            WaveformKind::Square => 3.0,
            WaveformKind::SampleAndHold => 4.0,
        };
        Self {
            morph_position: pos,
            pulse_width: 0.5,
            curve: MorphCurve::Linear,
        }
    }

    pub fn validate(&self) -> Result<(), LfoSpecError> {
        if !self.morph_position.is_finite()
            || !(0.0..=MAX_MORPH_POSITION).contains(&self.morph_position)
        {
            return Err(LfoSpecError::InvalidMorphPosition(self.morph_position));
        }
        if !self.pulse_width.is_finite()
            || !(MIN_PULSE_WIDTH..=MAX_PULSE_WIDTH).contains(&self.pulse_width)
        {
            return Err(LfoSpecError::InvalidPulseWidth(self.pulse_width));
        }
        Ok(())
    }

    pub fn evaluate_bipolar(&self, phase: f64, sh_value: f64) -> f64 {
        let p = wrap_unit_phase(phase);
        let clamped_pos = self.morph_position.clamp(0.0, MAX_MORPH_POSITION);
        let lower_idx = clamped_pos.floor() as usize;
        let all = WaveformKind::ordered_all();
        if lower_idx >= all.len() - 1 {
            return evaluate_single_waveform(all[all.len() - 1], p, self.pulse_width, sh_value);
        }
        let frac = clamped_pos - (lower_idx as f64);
        let a = evaluate_single_waveform(all[lower_idx], p, self.pulse_width, sh_value);
        if frac <= 0.0 {
            return a;
        }
        let b = evaluate_single_waveform(all[lower_idx + 1], p, self.pulse_width, sh_value);
        let weight = self.curve.shape(frac);
        a * (1.0 - weight) + b * weight
    }
}

pub fn evaluate_single_waveform(
    kind: WaveformKind,
    phase: f64,
    pulse_width: f64,
    sh_value: f64,
) -> f64 {
    let p = wrap_unit_phase(phase);
    match kind {
        WaveformKind::Sine => (TAU * p).sin(),
        WaveformKind::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        WaveformKind::Sawtooth => 2.0 * p - 1.0,
        WaveformKind::Square => {
            let pw = pulse_width.clamp(MIN_PULSE_WIDTH, MAX_PULSE_WIDTH);
            if p < pw { 1.0 } else { -1.0 }
        }
        WaveformKind::SampleAndHold => sh_value.clamp(-1.0, 1.0),
    }
}

pub fn deterministic_sh_value(seed: u64, step_index: u64) -> f64 {
    let mut z = seed
        .wrapping_add(step_index.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let unit = ((z >> 11) as f64) / ((1u64 << 53) as f64);
    (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostTransportSnapshot {
    pub bpm: f64,
    pub sample_rate_hz: f64,
    pub song_position_beats: f64,
    pub is_playing: bool,
}

impl HostTransportSnapshot {
    pub fn validate(&self) -> Result<(), LfoSpecError> {
        validate_bpm(self.bpm)?;
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.song_position_beats.is_finite() || self.song_position_beats < 0.0 {
            return Err(LfoSpecError::InvalidSongPosition(self.song_position_beats));
        }
        Ok(())
    }

    pub fn advance_by_frames(&self, frames: usize) -> Self {
        if !self.is_playing || frames == 0 {
            return *self;
        }
        let elapsed_seconds = (frames as f64) / self.sample_rate_hz;
        let elapsed_beats = elapsed_seconds * (self.bpm / 60.0);
        Self {
            bpm: self.bpm,
            sample_rate_hz: self.sample_rate_hz,
            song_position_beats: self.song_position_beats + elapsed_beats,
            is_playing: self.is_playing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoConfig {
    pub rate_mode: LfoRateMode,
    pub phase_offset: f64,
    pub trigger_mode: TriggerMode,
    pub polarity: LfoPolarity,
    pub morph: WaveformMorphSpec,
    pub sh_seed: u64,
}

impl LfoConfig {
    pub fn validate(&self) -> Result<(), LfoSpecError> {
        self.rate_mode.validate()?;
        if !self.phase_offset.is_finite() || !(0.0..=1.0).contains(&self.phase_offset) {
            return Err(LfoSpecError::InvalidPhaseOffset(self.phase_offset));
        }
        self.morph.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoRuntimeState {
    pub phase: f64,
    pub one_shot_progress: f64,
    pub one_shot_completed: bool,
    pub sh_step_index: u64,
    pub latched_sh_value: f64,
    pub trigger_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoSampleOutput {
    pub phase: f64,
    pub raw_bipolar: f64,
    pub output_value: f64,
    pub one_shot_completed: bool,
    pub sh_step_index: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoInstance {
    config: LfoConfig,
    state: LfoRuntimeState,
}

impl LfoInstance {
    pub fn new(config: LfoConfig) -> Result<Self, LfoSpecError> {
        config.validate()?;
        let initial_phase = wrap_unit_phase(config.phase_offset);
        let initial_sh = deterministic_sh_value(config.sh_seed, 0);
        Ok(Self {
            config,
            state: LfoRuntimeState {
                phase: initial_phase,
                one_shot_progress: 0.0,
                one_shot_completed: false,
                sh_step_index: 0,
                latched_sh_value: initial_sh,
                trigger_count: 0,
            },
        })
    }

    pub fn config(&self) -> &LfoConfig {
        &self.config
    }

    pub fn state(&self) -> &LfoRuntimeState {
        &self.state
    }

    pub fn update_config(&mut self, config: LfoConfig) -> Result<(), LfoSpecError> {
        config.validate()?;
        let seed_changed = self.config.sh_seed != config.sh_seed;
        self.config = config;
        if seed_changed {
            self.state.latched_sh_value =
                deterministic_sh_value(self.config.sh_seed, self.state.sh_step_index);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state.phase = wrap_unit_phase(self.config.phase_offset);
        self.state.one_shot_progress = 0.0;
        self.state.one_shot_completed = false;
        self.state.sh_step_index = 0;
        self.state.latched_sh_value = deterministic_sh_value(self.config.sh_seed, 0);
        self.state.trigger_count = 0;
    }

    pub fn trigger(&mut self) {
        self.state.trigger_count = self.state.trigger_count.saturating_add(1);
        match self.config.trigger_mode {
            TriggerMode::Retrigger | TriggerMode::OneShot => {
                self.state.phase = wrap_unit_phase(self.config.phase_offset);
                self.state.one_shot_progress = 0.0;
                self.state.one_shot_completed = false;
                self.state.sh_step_index = self.state.sh_step_index.saturating_add(1);
                self.state.latched_sh_value =
                    deterministic_sh_value(self.config.sh_seed, self.state.sh_step_index);
            }
            TriggerMode::FreeRun | TriggerMode::HostPhaseLock => {}
        }
    }

    pub fn tick(
        &mut self,
        transport: &HostTransportSnapshot,
    ) -> Result<LfoSampleOutput, LfoSpecError> {
        transport.validate()?;
        let hz = self
            .config
            .rate_mode
            .effective_frequency_hz(transport.bpm)?;
        let phase_inc = hz / transport.sample_rate_hz;

        let eval_phase = match self.config.trigger_mode {
            TriggerMode::HostPhaseLock => {
                let total_cycles = match self.config.rate_mode {
                    LfoRateMode::TempoSync(div) => {
                        transport.song_position_beats / div.beats_per_cycle()
                            + self.config.phase_offset
                    }
                    LfoRateMode::FreeHz(free_hz) => {
                        let song_seconds = transport.song_position_beats * (60.0 / transport.bpm);
                        song_seconds * free_hz + self.config.phase_offset
                    }
                };
                let step = if total_cycles >= 0.0 {
                    total_cycles.floor() as u64
                } else {
                    0
                };
                self.state.sh_step_index = step;
                self.state.latched_sh_value = deterministic_sh_value(self.config.sh_seed, step);
                let locked = wrap_unit_phase(total_cycles);
                self.state.phase = locked;
                locked
            }
            TriggerMode::OneShot => {
                let current_phase = if self.state.one_shot_completed {
                    wrap_unit_phase(self.config.phase_offset + 1.0 - ONE_SHOT_TERMINAL_EPSILON)
                } else {
                    wrap_unit_phase(self.config.phase_offset + self.state.one_shot_progress)
                };
                self.state.phase = current_phase;
                if !self.state.one_shot_completed {
                    let next_progress = self.state.one_shot_progress + phase_inc;
                    if next_progress >= 1.0 - ONE_SHOT_TERMINAL_EPSILON {
                        self.state.one_shot_progress = 1.0;
                        self.state.one_shot_completed = true;
                    } else {
                        self.state.one_shot_progress = next_progress;
                    }
                }
                current_phase
            }
            TriggerMode::FreeRun | TriggerMode::Retrigger => {
                let current_phase = self.state.phase;
                let next_raw = current_phase + phase_inc;
                let wraps = next_raw.floor() as u64;
                if wraps > 0 {
                    self.state.sh_step_index = self.state.sh_step_index.saturating_add(wraps);
                    self.state.latched_sh_value =
                        deterministic_sh_value(self.config.sh_seed, self.state.sh_step_index);
                }
                self.state.phase = wrap_unit_phase(next_raw);
                current_phase
            }
        };

        let raw_bipolar = self
            .config
            .morph
            .evaluate_bipolar(eval_phase, self.state.latched_sh_value);
        let output_value = match self.config.polarity {
            LfoPolarity::Bipolar => raw_bipolar,
            LfoPolarity::Unipolar => (raw_bipolar + 1.0) * 0.5,
        };

        Ok(LfoSampleOutput {
            phase: eval_phase,
            raw_bipolar,
            output_value,
            one_shot_completed: self.state.one_shot_completed,
            sh_step_index: self.state.sh_step_index,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModScaleMode {
    NormalizedSpan,
    DirectUnits,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModTargetSpec {
    pub id: ModTargetId,
    pub name: String,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
}

impl ModTargetSpec {
    pub fn new(
        id: ModTargetId,
        name: impl Into<String>,
        base_value: f64,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, LfoSpecError> {
        let spec = Self {
            id,
            name: name.into(),
            base_value,
            min_value,
            max_value,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), LfoSpecError> {
        if self.name.trim().is_empty() {
            return Err(LfoSpecError::EmptyTargetName);
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(LfoSpecError::InvalidTargetRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if !self.base_value.is_finite()
            || self.base_value < self.min_value
            || self.base_value > self.max_value
        {
            return Err(LfoSpecError::InvalidTargetBaseValue {
                base: self.base_value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModRouteSpec {
    pub source_id: LfoSourceId,
    pub target_id: ModTargetId,
    pub depth: f64,
    pub scale_mode: ModScaleMode,
    pub enabled: bool,
}

impl ModRouteSpec {
    pub fn new(
        source_id: LfoSourceId,
        target_id: ModTargetId,
        depth: f64,
        scale_mode: ModScaleMode,
        enabled: bool,
    ) -> Result<Self, LfoSpecError> {
        let spec = Self {
            source_id,
            target_id,
            depth,
            scale_mode,
            enabled,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), LfoSpecError> {
        if !self.depth.is_finite() || !(-1.0..=1.0).contains(&self.depth) {
            return Err(LfoSpecError::InvalidRouteDepth(self.depth));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModTargetEvaluation {
    pub target_id: ModTargetId,
    pub base_value: f64,
    pub raw_mod_sum: f64,
    pub unclamped_value: f64,
    pub clamped_value: f64,
    pub was_clamped_low: bool,
    pub was_clamped_high: bool,
    pub active_route_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixTickSnapshot {
    pub sample_index: u64,
    pub lfo_outputs: BTreeMap<LfoSourceId, LfoSampleOutput>,
    pub target_values: BTreeMap<ModTargetId, ModTargetEvaluation>,
}

#[derive(Debug, Clone, Default)]
pub struct ModulationMatrixEngine {
    lfos: BTreeMap<LfoSourceId, LfoInstance>,
    targets: BTreeMap<ModTargetId, ModTargetSpec>,
    routes: BTreeMap<(LfoSourceId, ModTargetId), ModRouteSpec>,
    sample_index: u64,
}

impl ModulationMatrixEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_lfo(&mut self, id: LfoSourceId, config: LfoConfig) -> Result<(), LfoSpecError> {
        if self.lfos.contains_key(&id) {
            return Err(LfoSpecError::DuplicateLfoSource(id.0));
        }
        let instance = LfoInstance::new(config)?;
        self.lfos.insert(id, instance);
        Ok(())
    }

    pub fn update_lfo_config(
        &mut self,
        id: LfoSourceId,
        config: LfoConfig,
    ) -> Result<(), LfoSpecError> {
        let Some(instance) = self.lfos.get_mut(&id) else {
            return Err(LfoSpecError::UnknownLfoSource(id.0));
        };
        instance.update_config(config)
    }

    pub fn register_target(&mut self, spec: ModTargetSpec) -> Result<(), LfoSpecError> {
        spec.validate()?;
        if self.targets.contains_key(&spec.id) {
            return Err(LfoSpecError::DuplicateTarget(spec.id.0));
        }
        self.targets.insert(spec.id, spec);
        Ok(())
    }

    pub fn set_route(&mut self, route: ModRouteSpec) -> Result<(), LfoSpecError> {
        route.validate()?;
        if !self.lfos.contains_key(&route.source_id) {
            return Err(LfoSpecError::UnknownLfoSource(route.source_id.0));
        }
        if !self.targets.contains_key(&route.target_id) {
            return Err(LfoSpecError::UnknownTarget(route.target_id.0));
        }
        self.routes
            .insert((route.source_id, route.target_id), route);
        Ok(())
    }

    pub fn remove_route(&mut self, source_id: LfoSourceId, target_id: ModTargetId) -> bool {
        self.routes.remove(&(source_id, target_id)).is_some()
    }

    pub fn trigger_lfo(&mut self, id: LfoSourceId) -> Result<(), LfoSpecError> {
        let Some(instance) = self.lfos.get_mut(&id) else {
            return Err(LfoSpecError::UnknownLfoSource(id.0));
        };
        instance.trigger();
        Ok(())
    }

    pub fn trigger_all(&mut self) {
        for instance in self.lfos.values_mut() {
            instance.trigger();
        }
    }

    pub fn reset_all(&mut self) {
        for instance in self.lfos.values_mut() {
            instance.reset();
        }
        self.sample_index = 0;
    }

    pub fn lfo_state(&self, id: LfoSourceId) -> Option<&LfoRuntimeState> {
        self.lfos.get(&id).map(LfoInstance::state)
    }

    pub fn active_target_ids(&self) -> BTreeSet<ModTargetId> {
        let mut active = BTreeSet::new();
        for route in self.routes.values() {
            if route.enabled {
                active.insert(route.target_id);
            }
        }
        active
    }

    pub fn process_sample(
        &mut self,
        transport: &HostTransportSnapshot,
    ) -> Result<MatrixTickSnapshot, LfoSpecError> {
        transport.validate()?;
        let mut lfo_outputs = BTreeMap::new();
        for (&source_id, instance) in &mut self.lfos {
            let out = instance.tick(transport)?;
            lfo_outputs.insert(source_id, out);
        }

        let mut target_values = BTreeMap::new();
        for (&target_id, target) in &self.targets {
            let mut raw_mod_sum = 0.0;
            let mut active_route_count = 0usize;
            for route in self.routes.values() {
                if !route.enabled || route.target_id != target_id {
                    continue;
                }
                if let Some(lfo_out) = lfo_outputs.get(&route.source_id) {
                    let delta = match route.scale_mode {
                        ModScaleMode::NormalizedSpan => {
                            lfo_out.output_value * route.depth * target.span()
                        }
                        ModScaleMode::DirectUnits => lfo_out.output_value * route.depth,
                    };
                    raw_mod_sum += delta;
                    active_route_count += 1;
                }
            }
            let unclamped_value = target.base_value + raw_mod_sum;
            let was_clamped_low = unclamped_value < target.min_value;
            let was_clamped_high = unclamped_value > target.max_value;
            let clamped_value = unclamped_value.clamp(target.min_value, target.max_value);
            target_values.insert(
                target_id,
                ModTargetEvaluation {
                    target_id,
                    base_value: target.base_value,
                    raw_mod_sum,
                    unclamped_value,
                    clamped_value,
                    was_clamped_low,
                    was_clamped_high,
                    active_route_count,
                },
            );
        }

        let current_sample = self.sample_index;
        self.sample_index = self.sample_index.saturating_add(1);
        Ok(MatrixTickSnapshot {
            sample_index: current_sample,
            lfo_outputs,
            target_values,
        })
    }

    pub fn process_block(
        &mut self,
        transport: &HostTransportSnapshot,
        frames: usize,
    ) -> Result<Vec<MatrixTickSnapshot>, LfoSpecError> {
        transport.validate()?;
        if frames == 0 {
            return Err(LfoSpecError::ZeroBlockFrames);
        }
        let mut results = Vec::with_capacity(frames);
        for frame_idx in 0..frames {
            let frame_transport = transport.advance_by_frames(frame_idx);
            results.push(self.process_sample(&frame_transport)?);
        }
        Ok(results)
    }
}

fn validate_frequency(hz: f64) -> Result<(), LfoSpecError> {
    if !hz.is_finite() || !(MIN_FREQUENCY_HZ..=MAX_FREQUENCY_HZ).contains(&hz) {
        return Err(LfoSpecError::InvalidFrequency(hz));
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), LfoSpecError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(LfoSpecError::InvalidBpm(bpm));
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), LfoSpecError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(LfoSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn wrap_unit_phase(phase: f64) -> f64 {
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

#[cfg(test)]
mod tests;
