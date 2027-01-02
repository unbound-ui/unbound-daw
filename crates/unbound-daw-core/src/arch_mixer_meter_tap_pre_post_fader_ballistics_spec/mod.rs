use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterTapPoint {
    PreFx,
    PreFader,
    PostFader,
}

impl MeterTapPoint {
    pub fn code(&self) -> &'static str {
        match self {
            Self::PreFx => "pre_fx",
            Self::PreFader => "pre_fader",
            Self::PostFader => "post_fader",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::PreFx => "效果前",
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
        }
    }

    pub fn includes_fx(&self) -> bool {
        matches!(self, Self::PreFader | Self::PostFader)
    }

    pub fn includes_fader(&self) -> bool {
        matches!(self, Self::PostFader)
    }

    pub fn includes_mute(&self) -> bool {
        matches!(self, Self::PostFader)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipResetMode {
    ManualOnly,
    ManualAndTransportStart,
    AutoAfterHoldMs(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBallisticsConfig {
    pub sample_rate_hz: u32,
    pub peak_hold_ms: u32,
    pub peak_decay_db_per_sec: f64,
    pub rms_window_ms: u32,
    pub clip_threshold_db: f64,
    pub clip_latch_min_samples: u32,
    pub min_display_db: f64,
    pub max_display_db: f64,
    pub clip_reset_mode: ClipResetMode,
    pub default_tap: MeterTapPoint,
}

pub fn default_ballistics_config() -> MeterBallisticsConfig {
    MeterBallisticsConfig {
        sample_rate_hz: 48_000,
        peak_hold_ms: 1_500,
        peak_decay_db_per_sec: 20.0,
        rms_window_ms: 300,
        clip_threshold_db: 0.0,
        clip_latch_min_samples: 1,
        min_display_db: -96.0,
        max_display_db: 12.0,
        clip_reset_mode: ClipResetMode::ManualOnly,
        default_tap: MeterTapPoint::PostFader,
    }
}

impl MeterBallisticsConfig {
    pub fn validate(&self) -> Result<(), MeterTapError> {
        if !(22_050..=384_000).contains(&self.sample_rate_hz) {
            return Err(MeterTapError::InvalidConfig(
                "采样率必须位于 22050 至 384000 Hz 之间".to_string(),
            ));
        }
        if self.peak_hold_ms > 10_000 {
            return Err(MeterTapError::InvalidConfig(
                "峰值保持时长不能超过 10000 毫秒".to_string(),
            ));
        }
        if !self.peak_decay_db_per_sec.is_finite()
            || !(1.0..=120.0).contains(&self.peak_decay_db_per_sec)
        {
            return Err(MeterTapError::InvalidConfig(
                "峰值回落速率必须为 1.0 至 120.0 dB/s 之间的有限数值".to_string(),
            ));
        }
        if !(10..=2_000).contains(&self.rms_window_ms) {
            return Err(MeterTapError::InvalidConfig(
                "均方根窗口时长必须位于 10 至 2000 毫秒之间".to_string(),
            ));
        }
        if !self.clip_threshold_db.is_finite() || !(-6.0..=6.0).contains(&self.clip_threshold_db) {
            return Err(MeterTapError::InvalidConfig(
                "削波阈值必须为 -6.0 至 6.0 dB 之间的有限数值".to_string(),
            ));
        }
        if !(1..=64).contains(&self.clip_latch_min_samples) {
            return Err(MeterTapError::InvalidConfig(
                "削波锁存最小采样数必须位于 1 至 64 之间".to_string(),
            ));
        }
        if !self.min_display_db.is_finite() || !(-144.0..=-36.0).contains(&self.min_display_db) {
            return Err(MeterTapError::InvalidConfig(
                "最小显示电平必须为 -144.0 至 -36.0 dB 之间的有限数值".to_string(),
            ));
        }
        if !self.max_display_db.is_finite() || !(0.0..=24.0).contains(&self.max_display_db) {
            return Err(MeterTapError::InvalidConfig(
                "最大显示电平必须为 0.0 至 24.0 dB 之间的有限数值".to_string(),
            ));
        }
        if self.min_display_db >= self.max_display_db {
            return Err(MeterTapError::InvalidConfig(
                "最小显示电平必须严格小于最大显示电平".to_string(),
            ));
        }
        if let ClipResetMode::AutoAfterHoldMs(hold_ms) = self.clip_reset_mode
            && !(100..=30_000).contains(&hold_ms)
        {
            return Err(MeterTapError::InvalidConfig(
                "自动复位等待时长必须位于 100 至 30000 毫秒之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeterTapError {
    InvalidConfig(String),
    ChannelNotFound(u32),
    DuplicateChannel(u32),
    InvalidSampleBlock(String),
    TapTransitionBlocked { channel_id: u32, reason: String },
}

impl fmt::Display for MeterTapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "电平表配置无效：{msg}"),
            Self::ChannelNotFound(id) => write!(f, "未找到通道 {id}"),
            Self::DuplicateChannel(id) => write!(f, "通道 {id} 已存在"),
            Self::InvalidSampleBlock(msg) => write!(f, "采样块参数无效：{msg}"),
            Self::TapTransitionBlocked { channel_id, reason } => {
                write!(f, "通道 {channel_id} 切换采样点被阻止：{reason}")
            }
        }
    }
}

impl std::error::Error for MeterTapError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSignalStages {
    pub pre_fx_linear: f64,
    pub pre_fader_linear: f64,
    pub post_fader_linear: f64,
    pub post_fader_muted: bool,
    pub fx_bypassed: bool,
    pub duration_samples: u32,
}

impl ChannelSignalStages {
    pub fn validate(&self) -> Result<(), MeterTapError> {
        if self.duration_samples == 0 {
            return Err(MeterTapError::InvalidSampleBlock(
                "采样块长度必须大于 0".to_string(),
            ));
        }
        if !self.pre_fx_linear.is_finite() || self.pre_fx_linear < 0.0 {
            return Err(MeterTapError::InvalidSampleBlock(
                "效果前线性幅值必须为非负有限数值".to_string(),
            ));
        }
        if !self.pre_fader_linear.is_finite() || self.pre_fader_linear < 0.0 {
            return Err(MeterTapError::InvalidSampleBlock(
                "推子前线性幅值必须为非负有限数值".to_string(),
            ));
        }
        if !self.post_fader_linear.is_finite() || self.post_fader_linear < 0.0 {
            return Err(MeterTapError::InvalidSampleBlock(
                "推子后线性幅值必须为非负有限数值".to_string(),
            ));
        }
        Ok(())
    }

    pub fn select_linear(&self, tap: MeterTapPoint) -> f64 {
        match tap {
            MeterTapPoint::PreFx => self.pre_fx_linear,
            MeterTapPoint::PreFader => {
                if self.fx_bypassed {
                    self.pre_fx_linear
                } else {
                    self.pre_fader_linear
                }
            }
            MeterTapPoint::PostFader => {
                if self.post_fader_muted {
                    0.0
                } else {
                    self.post_fader_linear
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMeterState {
    pub channel_id: u32,
    pub channel_name: String,
    pub tap_point: MeterTapPoint,
    pub current_db: f64,
    pub rms_db: f64,
    pub peak_hold_db: f64,
    pub peak_hold_remaining_ms: f64,
    pub clip_latched: bool,
    pub clip_sample_count: u32,
    pub clip_elapsed_ms: f64,
    pub consecutive_over_samples: u32,
    pub last_tap_switch_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapSwitchEvent {
    pub channel_id: u32,
    pub from_tap: MeterTapPoint,
    pub to_tap: MeterTapPoint,
    pub seq: u64,
    pub cleared_peak_hold: bool,
    pub cleared_clip_latch: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipResetReport {
    pub reset_channel_ids: Vec<u32>,
    pub cleared_clip_count: usize,
    pub cleared_peak_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBankSnapshot {
    pub channels: BTreeMap<u32, ChannelMeterState>,
    pub latched_channel_ids: BTreeSet<u32>,
    pub highest_peak_hold_db: f64,
    pub active_clip_count: usize,
    pub tap_distribution: BTreeMap<String, usize>,
}

pub fn linear_to_db(linear: f64, floor_db: f64, ceiling_db: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return floor_db;
    }
    let db = 20.0 * linear.log10();
    db.clamp(floor_db, ceiling_db)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

#[derive(Debug, Clone)]
pub struct MixerMeterTapBank {
    config: MeterBallisticsConfig,
    channels: BTreeMap<u32, ChannelMeterState>,
    seq: u64,
    history: Vec<TapSwitchEvent>,
}

impl MixerMeterTapBank {
    pub fn new(config: MeterBallisticsConfig) -> Result<Self, MeterTapError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            seq: 0,
            history: Vec::new(),
        })
    }

    pub fn config(&self) -> &MeterBallisticsConfig {
        &self.config
    }

    pub fn register_channel(
        &mut self,
        channel_id: u32,
        channel_name: String,
        initial_tap: Option<MeterTapPoint>,
    ) -> Result<(), MeterTapError> {
        if self.channels.contains_key(&channel_id) {
            return Err(MeterTapError::DuplicateChannel(channel_id));
        }
        let name = channel_name.trim().to_string();
        if name.is_empty() {
            return Err(MeterTapError::InvalidConfig("通道名称不能为空".to_string()));
        }
        let tap_point = initial_tap.unwrap_or(self.config.default_tap);
        let floor = self.config.min_display_db;
        self.channels.insert(
            channel_id,
            ChannelMeterState {
                channel_id,
                channel_name: name,
                tap_point,
                current_db: floor,
                rms_db: floor,
                peak_hold_db: floor,
                peak_hold_remaining_ms: 0.0,
                clip_latched: false,
                clip_sample_count: 0,
                clip_elapsed_ms: 0.0,
                consecutive_over_samples: 0,
                last_tap_switch_seq: self.seq,
            },
        );
        Ok(())
    }

    pub fn remove_channel(&mut self, channel_id: u32) -> Result<ChannelMeterState, MeterTapError> {
        self.channels
            .remove(&channel_id)
            .ok_or(MeterTapError::ChannelNotFound(channel_id))
    }

    pub fn switch_tap(
        &mut self,
        channel_id: u32,
        target_tap: MeterTapPoint,
        clear_peak_hold: bool,
        clear_clip_latch: bool,
    ) -> Result<TapSwitchEvent, MeterTapError> {
        let floor = self.config.min_display_db;
        let state = self
            .channels
            .get_mut(&channel_id)
            .ok_or(MeterTapError::ChannelNotFound(channel_id))?;
        let from_tap = state.tap_point;
        if from_tap == target_tap {
            return Err(MeterTapError::TapTransitionBlocked {
                channel_id,
                reason: "目标采样点与当前采样点相同".to_string(),
            });
        }
        self.seq = self.seq.saturating_add(1);
        state.tap_point = target_tap;
        state.last_tap_switch_seq = self.seq;
        let mut cleared_peak_hold = false;
        let mut cleared_clip_latch = false;
        if clear_peak_hold {
            state.peak_hold_db = floor;
            state.peak_hold_remaining_ms = 0.0;
            cleared_peak_hold = true;
        }
        if clear_clip_latch && state.clip_latched {
            state.clip_latched = false;
            state.clip_sample_count = 0;
            state.clip_elapsed_ms = 0.0;
            state.consecutive_over_samples = 0;
            cleared_clip_latch = true;
        }
        let event = TapSwitchEvent {
            channel_id,
            from_tap,
            to_tap: target_tap,
            seq: self.seq,
            cleared_peak_hold,
            cleared_clip_latch,
        };
        self.history.push(event.clone());
        Ok(event)
    }

    pub fn switch_all_taps(
        &mut self,
        target_tap: MeterTapPoint,
        clear_peak_hold: bool,
        clear_clip_latch: bool,
    ) -> Vec<TapSwitchEvent> {
        let ids: Vec<u32> = self.channels.keys().copied().collect();
        let mut events = Vec::new();
        for id in ids {
            if let Ok(event) = self.switch_tap(id, target_tap, clear_peak_hold, clear_clip_latch) {
                events.push(event);
            }
        }
        events
    }

    pub fn ingest_block(
        &mut self,
        channel_id: u32,
        stages: &ChannelSignalStages,
    ) -> Result<&ChannelMeterState, MeterTapError> {
        stages.validate()?;
        let floor = self.config.min_display_db;
        let ceiling = self.config.max_display_db;
        let sample_rate = f64::from(self.config.sample_rate_hz);
        let block_ms = (f64::from(stages.duration_samples) / sample_rate) * 1_000.0;
        let peak_hold_ms = f64::from(self.config.peak_hold_ms);
        let decay_per_ms = self.config.peak_decay_db_per_sec / 1_000.0;
        let rms_window_ms = f64::from(self.config.rms_window_ms);
        let clip_threshold_db = self.config.clip_threshold_db;
        let clip_latch_min = self.config.clip_latch_min_samples;
        let reset_mode = self.config.clip_reset_mode;

        let state = self
            .channels
            .get_mut(&channel_id)
            .ok_or(MeterTapError::ChannelNotFound(channel_id))?;

        let selected_linear = stages.select_linear(state.tap_point);
        let block_db = linear_to_db(selected_linear, floor, ceiling);
        state.current_db = block_db;

        let alpha = (block_ms / rms_window_ms).clamp(0.0, 1.0);
        let prev_rms_lin = db_to_linear(state.rms_db);
        let blended_sq =
            (1.0 - alpha) * prev_rms_lin * prev_rms_lin + alpha * selected_linear * selected_linear;
        state.rms_db = linear_to_db(blended_sq.sqrt(), floor, ceiling);

        if block_db >= state.peak_hold_db {
            state.peak_hold_db = block_db;
            state.peak_hold_remaining_ms = peak_hold_ms;
        } else if state.peak_hold_remaining_ms > 0.0 {
            if block_ms < state.peak_hold_remaining_ms {
                state.peak_hold_remaining_ms -= block_ms;
            } else {
                let decay_ms = block_ms - state.peak_hold_remaining_ms;
                state.peak_hold_remaining_ms = 0.0;
                state.peak_hold_db = (state.peak_hold_db - decay_per_ms * decay_ms).max(block_db);
            }
        } else {
            state.peak_hold_db = (state.peak_hold_db - decay_per_ms * block_ms).max(block_db);
        }
        state.peak_hold_db = state.peak_hold_db.clamp(floor, ceiling);

        let is_over = block_db >= clip_threshold_db;
        if is_over {
            state.consecutive_over_samples = state
                .consecutive_over_samples
                .saturating_add(stages.duration_samples);
            state.clip_elapsed_ms = 0.0;
            if state.consecutive_over_samples >= clip_latch_min {
                state.clip_latched = true;
                state.clip_sample_count = state
                    .clip_sample_count
                    .saturating_add(stages.duration_samples);
            }
        } else {
            state.consecutive_over_samples = 0;
            if state.clip_latched {
                state.clip_elapsed_ms += block_ms;
                if let ClipResetMode::AutoAfterHoldMs(limit_ms) = reset_mode
                    && state.clip_elapsed_ms >= f64::from(limit_ms)
                {
                    state.clip_latched = false;
                    state.clip_sample_count = 0;
                    state.clip_elapsed_ms = 0.0;
                }
            }
        }

        Ok(state)
    }

    pub fn reset_channel_clip(
        &mut self,
        channel_id: u32,
        also_clear_peak_hold: bool,
    ) -> Result<bool, MeterTapError> {
        let floor = self.config.min_display_db;
        let state = self
            .channels
            .get_mut(&channel_id)
            .ok_or(MeterTapError::ChannelNotFound(channel_id))?;
        let was_latched = state.clip_latched;
        state.clip_latched = false;
        state.clip_sample_count = 0;
        state.clip_elapsed_ms = 0.0;
        state.consecutive_over_samples = 0;
        if also_clear_peak_hold {
            state.peak_hold_db = floor;
            state.peak_hold_remaining_ms = 0.0;
        }
        Ok(was_latched)
    }

    pub fn reset_all_clips(&mut self, also_clear_peak_hold: bool) -> ClipResetReport {
        let floor = self.config.min_display_db;
        let mut reset_channel_ids = Vec::new();
        let mut cleared_clip_count = 0usize;
        let mut cleared_peak_count = 0usize;
        for (id, state) in &mut self.channels {
            let mut touched = false;
            if state.clip_latched {
                state.clip_latched = false;
                state.clip_sample_count = 0;
                state.clip_elapsed_ms = 0.0;
                state.consecutive_over_samples = 0;
                cleared_clip_count += 1;
                touched = true;
            }
            if also_clear_peak_hold {
                state.peak_hold_db = floor;
                state.peak_hold_remaining_ms = 0.0;
                cleared_peak_count += 1;
                touched = true;
            }
            if touched {
                reset_channel_ids.push(*id);
            }
        }
        ClipResetReport {
            reset_channel_ids,
            cleared_clip_count,
            cleared_peak_count,
        }
    }

    pub fn notify_transport_start(&mut self) -> ClipResetReport {
        if self.config.clip_reset_mode == ClipResetMode::ManualAndTransportStart {
            self.reset_all_clips(false)
        } else {
            ClipResetReport {
                reset_channel_ids: Vec::new(),
                cleared_clip_count: 0,
                cleared_peak_count: 0,
            }
        }
    }

    pub fn channel_state(&self, channel_id: u32) -> Result<&ChannelMeterState, MeterTapError> {
        self.channels
            .get(&channel_id)
            .ok_or(MeterTapError::ChannelNotFound(channel_id))
    }

    pub fn latched_channels(&self) -> BTreeSet<u32> {
        self.channels
            .iter()
            .filter_map(
                |(id, state)| {
                    if state.clip_latched { Some(*id) } else { None }
                },
            )
            .collect()
    }

    pub fn snapshot(&self) -> MeterBankSnapshot {
        let mut latched_channel_ids = BTreeSet::new();
        let mut highest_peak_hold_db = self.config.min_display_db;
        let mut tap_distribution = BTreeMap::new();
        for (id, state) in &self.channels {
            if state.clip_latched {
                latched_channel_ids.insert(*id);
            }
            if state.peak_hold_db > highest_peak_hold_db {
                highest_peak_hold_db = state.peak_hold_db;
            }
            *tap_distribution
                .entry(state.tap_point.code().to_string())
                .or_insert(0) += 1;
        }
        let active_clip_count = latched_channel_ids.len();
        MeterBankSnapshot {
            channels: self.channels.clone(),
            latched_channel_ids,
            highest_peak_hold_db,
            active_clip_count,
            tap_distribution,
        }
    }

    pub fn switch_history(&self) -> &[TapSwitchEvent] {
        &self.history
    }
}

#[cfg(test)]
mod tests;
