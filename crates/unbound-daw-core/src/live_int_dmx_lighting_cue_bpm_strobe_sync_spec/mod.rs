use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DMX_CHANNEL_COUNT: usize = 512;
const DMX_MIN_CHANNEL: u16 = 1;
const DMX_MAX_CHANNEL: u16 = 512;
const DMX_FRAME_WIRE_LEN: usize = 513;
const DMX_START_CODE: u8 = 0x00;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 300.0;
const MS_PER_MINUTE: f64 = 60_000.0;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxError {
    InvalidChannel(u16),
    InvalidFrameLength(usize),
    InvalidStartCode(u8),
    CueNotFound(u32),
    DuplicateCueId(u32),
    EmptyCueStack,
    InvalidBpm(String),
    InvalidDutyCycle(String),
    InvalidPhaseOffset(String),
    InvalidFadeCurveValue,
    BlackoutLocked,
    BlackoutConfirmRequired,
    StrobeRangeInverted { min_value: u8, max_value: u8 },
    LayerNotFound(u32),
    LayerChannelInvalid(u16),
}

impl fmt::Display for DmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "DMX 通道号无效：{ch}，合法范围为 1..=512")
            }
            Self::InvalidFrameLength(len) => {
                write!(
                    f,
                    "DMX 线帧长度无效：{len}，标准 512 通道含起始码应为 513 字节"
                )
            }
            Self::InvalidStartCode(code) => {
                write!(f, "DMX 起始码无效：0x{code:02X}，标准灯光帧应为 0x00")
            }
            Self::CueNotFound(id) => write!(f, "未找到指定的灯具提示：{id}"),
            Self::DuplicateCueId(id) => write!(f, "灯具提示编号重复：{id}"),
            Self::EmptyCueStack => write!(f, "灯具提示队列为空，无法执行切换"),
            Self::InvalidBpm(detail) => {
                write!(f, "主速度 BPM 无效：{detail}，合法范围为 20.0..=300.0")
            }
            Self::InvalidDutyCycle(detail) => {
                write!(f, "频闪占空比无效：{detail}，合法范围为 0.0..=1.0")
            }
            Self::InvalidPhaseOffset(detail) => {
                write!(f, "频闪相位偏移无效：{detail}，合法范围为 0.0..=1.0")
            }
            Self::InvalidFadeCurveValue => write!(f, "淡入淡出曲线参数无效"),
            Self::BlackoutLocked => write!(f, "安全黑场处于锁定状态，请先解除黑场"),
            Self::BlackoutConfirmRequired => {
                write!(f, "解除安全黑场需要显式安全确认")
            }
            Self::StrobeRangeInverted {
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "频闪亮度范围无效：最小值 {min_value} 大于最大值 {max_value}"
                )
            }
            Self::LayerNotFound(id) => write!(f, "未找到指定的合并图层：{id}"),
            Self::LayerChannelInvalid(ch) => {
                write!(f, "图层通道号无效：{ch}，合法范围为 1..=512")
            }
        }
    }
}

impl std::error::Error for DmxError {}

pub fn validate_channel(channel: u16) -> Result<usize, DmxError> {
    if !(DMX_MIN_CHANNEL..=DMX_MAX_CHANNEL).contains(&channel) {
        return Err(DmxError::InvalidChannel(channel));
    }
    Ok((channel - 1) as usize)
}

pub fn dmx_channel_count() -> usize {
    DMX_CHANNEL_COUNT
}

pub fn dmx_wire_frame_len() -> usize {
    DMX_FRAME_WIRE_LEN
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxFrame {
    universe: u16,
    start_code: u8,
    slots: [u8; DMX_CHANNEL_COUNT],
}

impl DmxFrame {
    pub fn new(universe: u16) -> Self {
        Self {
            universe,
            start_code: DMX_START_CODE,
            slots: [0u8; DMX_CHANNEL_COUNT],
        }
    }

    pub fn universe(&self) -> u16 {
        self.universe
    }

    pub fn start_code(&self) -> u8 {
        self.start_code
    }

    pub fn get(&self, channel: u16) -> Result<u8, DmxError> {
        let idx = validate_channel(channel)?;
        Ok(self.slots[idx])
    }

    pub fn set(&mut self, channel: u16, value: u8) -> Result<(), DmxError> {
        let idx = validate_channel(channel)?;
        self.slots[idx] = value;
        Ok(())
    }

    pub fn clear(&mut self) {
        self.slots = [0u8; DMX_CHANNEL_COUNT];
    }

    pub fn fill(&mut self, value: u8) {
        self.slots.fill(value);
    }

    pub fn as_slots(&self) -> &[u8; DMX_CHANNEL_COUNT] {
        &self.slots
    }

    pub fn active_channel_count(&self) -> usize {
        self.slots.iter().filter(|&&v| v > 0).count()
    }

    pub fn load_sparse(&mut self, values: &BTreeMap<u16, u8>) -> Result<(), DmxError> {
        for &channel in values.keys() {
            validate_channel(channel)?;
        }
        for (&channel, &value) in values {
            let idx = (channel - 1) as usize;
            self.slots[idx] = value;
        }
        Ok(())
    }

    pub fn to_wire_frame(&self) -> [u8; DMX_FRAME_WIRE_LEN] {
        let mut out = [0u8; DMX_FRAME_WIRE_LEN];
        out[0] = self.start_code;
        out[1..DMX_FRAME_WIRE_LEN].copy_from_slice(&self.slots);
        out
    }

    pub fn from_wire_frame(universe: u16, bytes: &[u8]) -> Result<Self, DmxError> {
        if bytes.len() != DMX_FRAME_WIRE_LEN {
            return Err(DmxError::InvalidFrameLength(bytes.len()));
        }
        if bytes[0] != DMX_START_CODE {
            return Err(DmxError::InvalidStartCode(bytes[0]));
        }
        let mut slots = [0u8; DMX_CHANNEL_COUNT];
        slots.copy_from_slice(&bytes[1..DMX_FRAME_WIRE_LEN]);
        Ok(Self {
            universe,
            start_code: bytes[0],
            slots,
        })
    }

    pub fn diff_channels(&self, other: &Self) -> Vec<(u16, u8, u8)> {
        let mut diffs = Vec::new();
        for idx in 0..DMX_CHANNEL_COUNT {
            let left = self.slots[idx];
            let right = other.slots[idx];
            if left != right {
                diffs.push(((idx + 1) as u16, left, right));
            }
        }
        diffs
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MergeMode {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMergeConfig {
    default_mode: MergeMode,
    overrides: BTreeMap<u16, MergeMode>,
}

impl Default for ChannelMergeConfig {
    fn default() -> Self {
        Self {
            default_mode: MergeMode::Htp,
            overrides: BTreeMap::new(),
        }
    }
}

impl ChannelMergeConfig {
    pub fn new(default_mode: MergeMode) -> Self {
        Self {
            default_mode,
            overrides: BTreeMap::new(),
        }
    }

    pub fn default_mode(&self) -> MergeMode {
        self.default_mode
    }

    pub fn set_channel_mode(&mut self, channel: u16, mode: MergeMode) -> Result<(), DmxError> {
        validate_channel(channel)?;
        self.overrides.insert(channel, mode);
        Ok(())
    }

    pub fn clear_channel_mode(&mut self, channel: u16) -> Result<(), DmxError> {
        validate_channel(channel)?;
        self.overrides.remove(&channel);
        Ok(())
    }

    pub fn mode_for(&self, channel: u16) -> Result<MergeMode, DmxError> {
        validate_channel(channel)?;
        Ok(self
            .overrides
            .get(&channel)
            .copied()
            .unwrap_or(self.default_mode))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxLayer {
    pub id: u32,
    pub label: String,
    pub priority: i32,
    pub seq: u64,
    pub enabled: bool,
    pub values: BTreeMap<u16, u8>,
}

impl DmxLayer {
    pub fn new(id: u32, label: String, priority: i32, seq: u64) -> Self {
        Self {
            id,
            label,
            priority,
            seq,
            enabled: true,
            values: BTreeMap::new(),
        }
    }

    pub fn set_channel(&mut self, channel: u16, value: u8) -> Result<(), DmxError> {
        if !(DMX_MIN_CHANNEL..=DMX_MAX_CHANNEL).contains(&channel) {
            return Err(DmxError::LayerChannelInvalid(channel));
        }
        self.values.insert(channel, value);
        Ok(())
    }
}

pub fn merge_layers(
    universe: u16,
    layers: &[&DmxLayer],
    config: &ChannelMergeConfig,
) -> Result<DmxFrame, DmxError> {
    let mut frame = DmxFrame::new(universe);
    let mut ltp_winners: BTreeMap<u16, (i32, u64, u8)> = BTreeMap::new();

    for layer in layers {
        if !layer.enabled {
            continue;
        }
        for (&channel, &value) in &layer.values {
            let idx = validate_channel(channel)?;
            let mode = config.mode_for(channel)?;
            match mode {
                MergeMode::Htp => {
                    if value > frame.slots[idx] {
                        frame.slots[idx] = value;
                    }
                }
                MergeMode::Ltp => {
                    let rank = (layer.priority, layer.seq);
                    let replace = match ltp_winners.get(&channel) {
                        None => true,
                        Some(&(best_prio, best_seq, _)) => rank >= (best_prio, best_seq),
                    };
                    if replace {
                        ltp_winners.insert(channel, (layer.priority, layer.seq, value));
                        frame.slots[idx] = value;
                    }
                }
            }
        }
    }

    Ok(frame)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    SmoothStep,
    EqualPower,
    Snap,
}

impl FadeCurve {
    pub fn evaluate(self, raw_t: f64) -> f64 {
        let t = raw_t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
            Self::Snap => {
                if t >= 1.0 - EPSILON {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub id: u32,
    pub name: String,
    pub fade_in_ms: u64,
    pub fade_out_ms: u64,
    pub curve: FadeCurve,
    pub values: BTreeMap<u16, u8>,
}

impl Cue {
    pub fn new(
        id: u32,
        name: String,
        fade_in_ms: u64,
        fade_out_ms: u64,
        curve: FadeCurve,
        values: BTreeMap<u16, u8>,
    ) -> Result<Self, DmxError> {
        for &ch in values.keys() {
            validate_channel(ch)?;
        }
        Ok(Self {
            id,
            name,
            fade_in_ms,
            fade_out_ms,
            curve,
            values,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionState {
    pub from_cue_id: Option<u32>,
    pub to_cue_id: u32,
    pub from_values: BTreeMap<u16, u8>,
    pub to_values: BTreeMap<u16, u8>,
    pub fade_in_ms: u64,
    pub fade_out_ms: u64,
    pub elapsed_ms: u64,
    pub curve: FadeCurve,
    pub paused: bool,
}

impl TransitionState {
    pub fn is_complete(&self) -> bool {
        let max_dur = self.fade_in_ms.max(self.fade_out_ms);
        max_dur == 0 || self.elapsed_ms >= max_dur
    }

    pub fn sample_values(&self) -> BTreeMap<u16, u8> {
        let mut keys = BTreeSet::new();
        for &ch in self.from_values.keys() {
            keys.insert(ch);
        }
        for &ch in self.to_values.keys() {
            keys.insert(ch);
        }

        let in_t = if self.fade_in_ms == 0 {
            1.0
        } else {
            self.curve
                .evaluate((self.elapsed_ms as f64) / (self.fade_in_ms as f64))
        };
        let out_t = if self.fade_out_ms == 0 {
            1.0
        } else {
            self.curve
                .evaluate((self.elapsed_ms as f64) / (self.fade_out_ms as f64))
        };

        let mut out = BTreeMap::new();
        for ch in keys {
            let from_v = self.from_values.get(&ch).copied().unwrap_or(0) as f64;
            let to_v = self.to_values.get(&ch).copied().unwrap_or(0) as f64;
            let blended = if to_v >= from_v {
                from_v + (to_v - from_v) * in_t
            } else {
                from_v + (to_v - from_v) * out_t
            };
            let rounded = blended.round().clamp(0.0, 255.0) as u8;
            if rounded > 0 {
                out.insert(ch, rounded);
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueStack {
    cues: Vec<Cue>,
    active_index: Option<usize>,
    transition: Option<TransitionState>,
    hold_values: BTreeMap<u16, u8>,
}

impl Default for CueStack {
    fn default() -> Self {
        Self::new()
    }
}

impl CueStack {
    pub fn new() -> Self {
        Self {
            cues: Vec::new(),
            active_index: None,
            transition: None,
            hold_values: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    pub fn active_cue_id(&self) -> Option<u32> {
        self.active_index
            .and_then(|idx| self.cues.get(idx))
            .map(|c| c.id)
    }

    pub fn is_transitioning(&self) -> bool {
        self.transition.is_some()
    }

    pub fn transition_state(&self) -> Option<&TransitionState> {
        self.transition.as_ref()
    }

    pub fn push_cue(&mut self, cue: Cue) -> Result<(), DmxError> {
        if self.cues.iter().any(|c| c.id == cue.id) {
            return Err(DmxError::DuplicateCueId(cue.id));
        }
        self.cues.push(cue);
        Ok(())
    }

    pub fn remove_cue(&mut self, cue_id: u32) -> Result<Cue, DmxError> {
        let pos = self
            .cues
            .iter()
            .position(|c| c.id == cue_id)
            .ok_or(DmxError::CueNotFound(cue_id))?;
        let removed = self.cues.remove(pos);
        if let Some(active) = self.active_index {
            if pos == active {
                self.active_index = None;
                self.transition = None;
            } else if pos < active {
                self.active_index = Some(active - 1);
            }
        }
        if self
            .transition
            .as_ref()
            .is_some_and(|t| t.to_cue_id == cue_id)
        {
            self.transition = None;
        }
        Ok(removed)
    }

    pub fn current_values(&self) -> BTreeMap<u16, u8> {
        if let Some(tr) = &self.transition {
            tr.sample_values()
        } else {
            self.hold_values.clone()
        }
    }

    pub fn jump_to(&mut self, cue_id: u32) -> Result<(), DmxError> {
        let target_idx = self
            .cues
            .iter()
            .position(|c| c.id == cue_id)
            .ok_or(DmxError::CueNotFound(cue_id))?;
        let from_values = self.current_values();
        let from_cue_id = self.active_cue_id();
        let target = &self.cues[target_idx];

        let max_dur = target.fade_in_ms.max(target.fade_out_ms);
        self.active_index = Some(target_idx);
        if max_dur == 0 {
            self.hold_values = target.values.clone();
            self.transition = None;
        } else {
            self.transition = Some(TransitionState {
                from_cue_id,
                to_cue_id: target.id,
                from_values,
                to_values: target.values.clone(),
                fade_in_ms: target.fade_in_ms,
                fade_out_ms: target.fade_out_ms,
                elapsed_ms: 0,
                curve: target.curve,
                paused: false,
            });
        }
        Ok(())
    }

    pub fn go_next(&mut self) -> Result<u32, DmxError> {
        if self.cues.is_empty() {
            return Err(DmxError::EmptyCueStack);
        }
        let next_idx = match self.active_index {
            None => 0,
            Some(idx) => (idx + 1) % self.cues.len(),
        };
        let next_id = self.cues[next_idx].id;
        self.jump_to(next_id)?;
        Ok(next_id)
    }

    pub fn go_prev(&mut self) -> Result<u32, DmxError> {
        if self.cues.is_empty() {
            return Err(DmxError::EmptyCueStack);
        }
        let prev_idx = match self.active_index {
            None => self.cues.len() - 1,
            Some(idx) => {
                if idx == 0 {
                    self.cues.len() - 1
                } else {
                    idx - 1
                }
            }
        };
        let prev_id = self.cues[prev_idx].id;
        self.jump_to(prev_id)?;
        Ok(prev_id)
    }

    pub fn pause_transition(&mut self) {
        if let Some(tr) = &mut self.transition {
            tr.paused = true;
        }
    }

    pub fn resume_transition(&mut self) {
        if let Some(tr) = &mut self.transition {
            tr.paused = false;
        }
    }

    pub fn advance(&mut self, delta_ms: u64) {
        let completed = if let Some(tr) = &mut self.transition {
            if !tr.paused {
                tr.elapsed_ms = tr.elapsed_ms.saturating_add(delta_ms);
            }
            if tr.is_complete() {
                Some(tr.to_values.clone())
            } else {
                None
            }
        } else {
            None
        };

        if let Some(final_values) = completed {
            self.hold_values = final_values;
            self.transition = None;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlackoutState {
    active: bool,
    reason: Option<String>,
    exempt_channels: BTreeSet<u16>,
    activation_count: u64,
}

impl Default for BlackoutState {
    fn default() -> Self {
        Self::new()
    }
}

impl BlackoutState {
    pub fn new() -> Self {
        Self {
            active: false,
            reason: None,
            exempt_channels: BTreeSet::new(),
            activation_count: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    pub fn activation_count(&self) -> u64 {
        self.activation_count
    }

    pub fn exempt_channels(&self) -> &BTreeSet<u16> {
        &self.exempt_channels
    }

    pub fn add_exempt_channel(&mut self, channel: u16) -> Result<(), DmxError> {
        validate_channel(channel)?;
        self.exempt_channels.insert(channel);
        Ok(())
    }

    pub fn remove_exempt_channel(&mut self, channel: u16) -> Result<(), DmxError> {
        validate_channel(channel)?;
        self.exempt_channels.remove(&channel);
        Ok(())
    }

    pub fn engage(&mut self, reason: String) {
        self.active = true;
        self.reason = Some(reason);
        self.activation_count = self.activation_count.saturating_add(1);
    }

    pub fn release(&mut self, confirmed: bool) -> Result<(), DmxError> {
        if !confirmed {
            return Err(DmxError::BlackoutConfirmRequired);
        }
        self.active = false;
        self.reason = None;
        Ok(())
    }

    pub fn apply_to_frame(&self, frame: &mut DmxFrame) {
        if !self.active {
            return;
        }
        for ch in DMX_MIN_CHANNEL..=DMX_MAX_CHANNEL {
            if !self.exempt_channels.contains(&ch) {
                let idx = (ch - 1) as usize;
                frame.slots[idx] = 0;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrobeDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    TripletQuarter,
    TripletEighth,
    DottedEighth,
}

impl StrobeDivision {
    pub fn cycles_per_beat(self) -> f64 {
        match self {
            Self::Whole => 0.25,
            Self::Half => 0.5,
            Self::Quarter => 1.0,
            Self::Eighth => 2.0,
            Self::Sixteenth => 4.0,
            Self::TripletQuarter => 1.5,
            Self::TripletEighth => 3.0,
            Self::DottedEighth => 4.0 / 3.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrobeWaveform {
    Square,
    Pulse,
    SawDown,
    Triangle,
}

impl StrobeWaveform {
    pub fn sample(self, phase: f64, duty_cycle: f64) -> f64 {
        let p = phase.rem_euclid(1.0);
        let d = duty_cycle.clamp(0.0, 1.0);
        match self {
            Self::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Pulse => {
                if p < d {
                    1.0
                } else {
                    0.0
                }
            }
            Self::SawDown => (1.0 - p).clamp(0.0, 1.0),
            Self::Triangle => {
                if p < 0.5 {
                    p * 2.0
                } else {
                    (1.0 - p) * 2.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrobeBlendMode {
    Override,
    Htp,
    Multiply,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrobeConfig {
    pub enabled: bool,
    pub division: StrobeDivision,
    pub waveform: StrobeWaveform,
    pub blend_mode: StrobeBlendMode,
    pub duty_cycle: f64,
    pub phase_offset: f64,
    pub min_value: u8,
    pub max_value: u8,
    pub target_channels: BTreeSet<u16>,
}

impl Default for StrobeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            division: StrobeDivision::Eighth,
            waveform: StrobeWaveform::Pulse,
            blend_mode: StrobeBlendMode::Htp,
            duty_cycle: 0.25,
            phase_offset: 0.0,
            min_value: 0,
            max_value: 255,
            target_channels: BTreeSet::new(),
        }
    }
}

impl StrobeConfig {
    pub fn validate(&self) -> Result<(), DmxError> {
        if !self.duty_cycle.is_finite() || !(0.0..=1.0).contains(&self.duty_cycle) {
            return Err(DmxError::InvalidDutyCycle(format!("{}", self.duty_cycle)));
        }
        if !self.phase_offset.is_finite() || !(0.0..=1.0).contains(&self.phase_offset) {
            return Err(DmxError::InvalidPhaseOffset(format!(
                "{}",
                self.phase_offset
            )));
        }
        if self.min_value > self.max_value {
            return Err(DmxError::StrobeRangeInverted {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        for &ch in &self.target_channels {
            validate_channel(ch)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrobeSync {
    bpm: f64,
    beat_position: f64,
    config: StrobeConfig,
    last_level: u8,
}

impl StrobeSync {
    pub fn new(bpm: f64, config: StrobeConfig) -> Result<Self, DmxError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(DmxError::InvalidBpm(format!("{bpm}")));
        }
        config.validate()?;
        Ok(Self {
            bpm,
            beat_position: 0.0,
            config,
            last_level: 0,
        })
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn set_bpm(&mut self, bpm: f64) -> Result<(), DmxError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(DmxError::InvalidBpm(format!("{bpm}")));
        }
        self.bpm = bpm;
        Ok(())
    }

    pub fn beat_position(&self) -> f64 {
        self.beat_position
    }

    pub fn beat_phase(&self) -> f64 {
        self.beat_position.rem_euclid(1.0)
    }

    pub fn last_level(&self) -> u8 {
        self.last_level
    }

    pub fn config(&self) -> &StrobeConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: StrobeConfig) -> Result<(), DmxError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn realign_beat(&mut self, beat_position: f64) {
        if beat_position.is_finite() && beat_position >= 0.0 {
            self.beat_position = beat_position;
            self.last_level = self.compute_level();
        }
    }

    pub fn advance_ms(&mut self, delta_ms: u64) -> u8 {
        let delta_beats = (delta_ms as f64) * self.bpm / MS_PER_MINUTE;
        self.beat_position += delta_beats;
        self.last_level = self.compute_level();
        self.last_level
    }

    pub fn compute_level(&self) -> u8 {
        if !self.config.enabled {
            return 0;
        }
        let raw_phase =
            self.beat_position * self.config.division.cycles_per_beat() + self.config.phase_offset;
        let normalized = self
            .config
            .waveform
            .sample(raw_phase, self.config.duty_cycle);
        let span = (self.config.max_value - self.config.min_value) as f64;
        let level = (self.config.min_value as f64) + span * normalized;
        level.round().clamp(0.0, 255.0) as u8
    }

    pub fn apply_to_frame(&self, frame: &mut DmxFrame) {
        if !self.config.enabled {
            return;
        }
        let strobe_val = self.compute_level();
        for &ch in &self.config.target_channels {
            let idx = (ch - 1) as usize;
            let current = frame.slots[idx];
            frame.slots[idx] = match self.config.blend_mode {
                StrobeBlendMode::Override => strobe_val,
                StrobeBlendMode::Htp => current.max(strobe_val),
                StrobeBlendMode::Multiply => (((current as u16) * (strobe_val as u16)) / 255) as u8,
            };
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameSnapshot {
    pub universe: u16,
    pub frame_seq: u64,
    pub active_cue_id: Option<u32>,
    pub transitioning: bool,
    pub blackout_active: bool,
    pub bpm: f64,
    pub beat_phase: f64,
    pub strobe_level: u8,
    pub active_channel_count: usize,
}

#[derive(Debug, Clone)]
pub struct StageDmxController {
    universe: u16,
    merge_config: ChannelMergeConfig,
    cue_stack: CueStack,
    layers: BTreeMap<u32, DmxLayer>,
    next_seq: u64,
    blackout: BlackoutState,
    strobe: StrobeSync,
    frame: DmxFrame,
    frame_seq: u64,
}

impl StageDmxController {
    pub fn new(
        universe: u16,
        merge_config: ChannelMergeConfig,
        bpm: f64,
        strobe_config: StrobeConfig,
    ) -> Result<Self, DmxError> {
        let strobe = StrobeSync::new(bpm, strobe_config)?;
        Ok(Self {
            universe,
            merge_config,
            cue_stack: CueStack::new(),
            layers: BTreeMap::new(),
            next_seq: 1,
            blackout: BlackoutState::new(),
            strobe,
            frame: DmxFrame::new(universe),
            frame_seq: 0,
        })
    }

    pub fn cue_stack(&self) -> &CueStack {
        &self.cue_stack
    }

    pub fn cue_stack_mut(&mut self) -> &mut CueStack {
        &mut self.cue_stack
    }

    pub fn blackout(&self) -> &BlackoutState {
        &self.blackout
    }

    pub fn blackout_mut(&mut self) -> &mut BlackoutState {
        &mut self.blackout
    }

    pub fn strobe(&self) -> &StrobeSync {
        &self.strobe
    }

    pub fn strobe_mut(&mut self) -> &mut StrobeSync {
        &mut self.strobe
    }

    pub fn merge_config(&self) -> &ChannelMergeConfig {
        &self.merge_config
    }

    pub fn merge_config_mut(&mut self) -> &mut ChannelMergeConfig {
        &mut self.merge_config
    }

    pub fn frame(&self) -> &DmxFrame {
        &self.frame
    }

    pub fn upsert_layer(
        &mut self,
        id: u32,
        label: String,
        priority: i32,
        enabled: bool,
        values: BTreeMap<u16, u8>,
    ) -> Result<u64, DmxError> {
        for &ch in values.keys() {
            if !(DMX_MIN_CHANNEL..=DMX_MAX_CHANNEL).contains(&ch) {
                return Err(DmxError::LayerChannelInvalid(ch));
            }
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.layers.insert(
            id,
            DmxLayer {
                id,
                label,
                priority,
                seq,
                enabled,
                values,
            },
        );
        Ok(seq)
    }

    pub fn remove_layer(&mut self, id: u32) -> Result<DmxLayer, DmxError> {
        self.layers.remove(&id).ok_or(DmxError::LayerNotFound(id))
    }

    pub fn engage_blackout(&mut self, reason: String) {
        self.blackout.engage(reason);
        self.blackout.apply_to_frame(&mut self.frame);
        self.frame_seq = self.frame_seq.saturating_add(1);
    }

    pub fn release_blackout(&mut self, confirmed: bool) -> Result<(), DmxError> {
        self.blackout.release(confirmed)
    }

    pub fn go_next_cue(&mut self) -> Result<u32, DmxError> {
        if self.blackout.is_active() {
            return Err(DmxError::BlackoutLocked);
        }
        self.cue_stack.go_next()
    }

    pub fn go_prev_cue(&mut self) -> Result<u32, DmxError> {
        if self.blackout.is_active() {
            return Err(DmxError::BlackoutLocked);
        }
        self.cue_stack.go_prev()
    }

    pub fn jump_to_cue(&mut self, cue_id: u32) -> Result<(), DmxError> {
        if self.blackout.is_active() {
            return Err(DmxError::BlackoutLocked);
        }
        self.cue_stack.jump_to(cue_id)
    }

    pub fn tick(&mut self, delta_ms: u64) -> Result<FrameSnapshot, DmxError> {
        self.cue_stack.advance(delta_ms);
        let strobe_level = self.strobe.advance_ms(delta_ms);

        let cue_layer = DmxLayer {
            id: 0,
            label: "cue_stack".to_string(),
            priority: 0,
            seq: 0,
            enabled: true,
            values: self.cue_stack.current_values(),
        };

        let mut layer_refs: Vec<&DmxLayer> = Vec::with_capacity(self.layers.len() + 1);
        layer_refs.push(&cue_layer);
        for layer in self.layers.values() {
            layer_refs.push(layer);
        }

        let mut merged = merge_layers(self.universe, &layer_refs, &self.merge_config)?;
        self.strobe.apply_to_frame(&mut merged);
        self.blackout.apply_to_frame(&mut merged);

        self.frame = merged;
        self.frame_seq = self.frame_seq.saturating_add(1);

        Ok(FrameSnapshot {
            universe: self.universe,
            frame_seq: self.frame_seq,
            active_cue_id: self.cue_stack.active_cue_id(),
            transitioning: self.cue_stack.is_transitioning(),
            blackout_active: self.blackout.is_active(),
            bpm: self.strobe.bpm(),
            beat_phase: self.strobe.beat_phase(),
            strobe_level,
            active_channel_count: self.frame.active_channel_count(),
        })
    }
}

#[cfg(test)]
mod tests;
