use core::f32::consts::FRAC_PI_2;
use core::f32::consts::PI;
use core::fmt;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;

const DEFAULT_MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const DEFAULT_MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const DEFAULT_MAX_BLOCK_SIZE: usize = 65_536;
const DEFAULT_MAX_CHANNELS: usize = 64;
const INFINITE_TAIL_SENTINEL: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BypassMode {
    Active,
    SoftBypass,
    HardBypass,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SwitchPhase {
    SteadyActive,
    CrossfadeToSoftBypass,
    CrossfadeToHardBypass,
    CrossfadeToActive,
    SteadySoftBypass,
    SteadyHardBypass,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TailPolicy {
    NoTail,
    Finite(u64),
    Infinite,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LatencyChangePolicy {
    HoldAllocatedSlot,
    RealignOnStop,
    ImmediateRebuild,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AntiClickCurve {
    Linear,
    EqualPower,
    RaisedCosine,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClickGuardStatus {
    Clean,
    ClampedStep,
    DeferredSwitch,
    FallbackBypass,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockSize {
        max_block_size: usize,
    },
    InvalidChannelCount {
        channel_count: usize,
    },
    InvalidCrossfadeSamples {
        crossfade_samples: usize,
    },
    InvalidLatencySamples {
        reported_samples: u64,
        limit_samples: u64,
    },
    InvalidTailSamples {
        reported_samples: u64,
        limit_samples: u64,
    },
    InvalidStepDelta,
    PluginNotFound {
        plugin_id: u64,
    },
    DuplicatePluginId {
        plugin_id: u64,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    TimestampRegression {
        previous: u64,
        incoming: u64,
    },
    InvalidCrossfadeTotal,
    EmptyFrameBuffer,
    NotStoppedForRealign {
        plugin_id: u64,
    },
    NonFiniteSampleDetected,
}

impl fmt::Display for SpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(formatter, "采样率非法：{} Hz，超出支持范围", sample_rate_hz)
            }
            Self::InvalidBlockSize { max_block_size } => {
                write!(formatter, "最大块大小非法：{}", max_block_size)
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(formatter, "声道数非法：{}", channel_count)
            }
            Self::InvalidCrossfadeSamples { crossfade_samples } => {
                write!(formatter, "交叉淡化采样数非法：{}", crossfade_samples)
            }
            Self::InvalidLatencySamples {
                reported_samples,
                limit_samples,
            } => {
                write!(
                    formatter,
                    "插件上报延迟采样数超出上限：{} > {}",
                    reported_samples, limit_samples
                )
            }
            Self::InvalidTailSamples {
                reported_samples,
                limit_samples,
            } => {
                write!(
                    formatter,
                    "插件上报尾音采样数超出上限：{} > {}",
                    reported_samples, limit_samples
                )
            }
            Self::InvalidStepDelta => {
                write!(formatter, "防爆音最大步进阈值必须为有限正数")
            }
            Self::PluginNotFound { plugin_id } => {
                write!(formatter, "未找到指定插件实例：{}", plugin_id)
            }
            Self::DuplicatePluginId { plugin_id } => {
                write!(formatter, "插件实例编号重复：{}", plugin_id)
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    formatter,
                    "音频缓冲区长度不匹配：期望 {}，实际 {}",
                    expected, actual
                )
            }
            Self::TimestampRegression { previous, incoming } => {
                write!(
                    formatter,
                    "上报时间戳发生回退：上次 {}，本次 {}",
                    previous, incoming
                )
            }
            Self::InvalidCrossfadeTotal => {
                write!(formatter, "交叉淡化总采样数必须大于零")
            }
            Self::EmptyFrameBuffer => {
                write!(formatter, "音频帧缓冲区不能为空")
            }
            Self::NotStoppedForRealign { plugin_id } => {
                write!(
                    formatter,
                    "插件 {} 仍处于播放状态，禁止在传输运行期间重排延迟槽位",
                    plugin_id
                )
            }
            Self::NonFiniteSampleDetected => {
                write!(formatter, "检测到非有限浮点采样值")
            }
        }
    }
}

impl Error for SpecError {}

#[derive(Clone, Debug, PartialEq)]
pub struct Vst3BypassSpecConfig {
    pub sample_rate_hz: u32,
    pub max_block_size: usize,
    pub channel_count: usize,
    pub crossfade_samples: usize,
    pub max_supported_latency_samples: u64,
    pub max_finite_tail_samples: u64,
    pub max_sample_step_delta: f32,
    pub default_curve: AntiClickCurve,
    pub latency_policy: LatencyChangePolicy,
}

impl Vst3BypassSpecConfig {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.sample_rate_hz < DEFAULT_MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > DEFAULT_MAX_SAMPLE_RATE_HZ
        {
            return Err(SpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_block_size == 0 || self.max_block_size > DEFAULT_MAX_BLOCK_SIZE {
            return Err(SpecError::InvalidBlockSize {
                max_block_size: self.max_block_size,
            });
        }
        if self.channel_count == 0 || self.channel_count > DEFAULT_MAX_CHANNELS {
            return Err(SpecError::InvalidChannelCount {
                channel_count: self.channel_count,
            });
        }
        if self.crossfade_samples == 0 || self.crossfade_samples > self.max_block_size {
            return Err(SpecError::InvalidCrossfadeSamples {
                crossfade_samples: self.crossfade_samples,
            });
        }
        if !self.max_sample_step_delta.is_finite() || self.max_sample_step_delta <= 0.0 {
            return Err(SpecError::InvalidStepDelta);
        }
        Ok(())
    }

    pub fn recommended_default(
        sample_rate_hz: u32,
        channel_count: usize,
    ) -> Result<Self, SpecError> {
        let crossfade_samples = ((sample_rate_hz / 1_000) as usize).max(16).min(512);
        let config = Self {
            sample_rate_hz,
            max_block_size: 2_048,
            channel_count,
            crossfade_samples,
            max_supported_latency_samples: u64::from(sample_rate_hz) * 4,
            max_finite_tail_samples: u64::from(sample_rate_hz) * 60,
            max_sample_step_delta: 0.25,
            default_curve: AntiClickCurve::EqualPower,
            latency_policy: LatencyChangePolicy::HoldAllocatedSlot,
        };
        config.validate()?;
        Ok(config)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PluginLatencyTailReport {
    pub plugin_id: u64,
    pub reported_latency_samples: u64,
    pub tail_policy: TailPolicy,
    pub supports_vst3_bypass_param: bool,
    pub is_transport_playing: bool,
    pub report_timestamp_samples: u64,
}

impl PluginLatencyTailReport {
    pub fn validate(&self, config: &Vst3BypassSpecConfig) -> Result<(), SpecError> {
        if self.reported_latency_samples > config.max_supported_latency_samples {
            return Err(SpecError::InvalidLatencySamples {
                reported_samples: self.reported_latency_samples,
                limit_samples: config.max_supported_latency_samples,
            });
        }
        if let TailPolicy::Finite(samples) = self.tail_policy {
            if samples > config.max_finite_tail_samples {
                return Err(SpecError::InvalidTailSamples {
                    reported_samples: samples,
                    limit_samples: config.max_finite_tail_samples,
                });
            }
        }
        Ok(())
    }

    pub fn effective_tail_samples(&self, max_finite_tail: u64) -> Result<u64, SpecError> {
        match self.tail_policy {
            TailPolicy::NoTail => Ok(0),
            TailPolicy::Finite(samples) => {
                if samples > max_finite_tail {
                    Err(SpecError::InvalidTailSamples {
                        reported_samples: samples,
                        limit_samples: max_finite_tail,
                    })
                } else {
                    Ok(samples)
                }
            }
            TailPolicy::Infinite => Ok(INFINITE_TAIL_SENTINEL),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotCompensationState {
    pub plugin_id: u64,
    pub allocated_pdc_samples: u64,
    pub active_plugin_latency_samples: u64,
    pub bypass_delay_line_samples: u64,
    pub pending_latency_samples: Option<u64>,
    pub tail_remaining_samples: u64,
    pub tail_policy: TailPolicy,
    pub supports_vst3_bypass_param: bool,
    pub is_transport_playing: bool,
    pub current_mode: BypassMode,
    pub target_mode: BypassMode,
    pub switch_phase: SwitchPhase,
    pub crossfade_progress_samples: usize,
    pub last_sample_per_channel: Vec<f32>,
    pub last_report_timestamp_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZeroSampleSwitchReport {
    pub plugin_id: u64,
    pub previous_mode: BypassMode,
    pub next_mode: BypassMode,
    pub pdc_held_samples: u64,
    pub latency_drift_samples: i64,
    pub tail_samples_scheduled: u64,
    pub click_guard_status: ClickGuardStatus,
    pub zero_sample_offset: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusAlignmentSummary {
    pub bus_total_pdc_samples: u64,
    pub per_slot_added_delay: BTreeMap<u64, u64>,
    pub max_tail_samples: u64,
    pub has_infinite_tail: bool,
    pub active_slot_count: usize,
    pub soft_bypass_slot_count: usize,
    pub hard_bypass_slot_count: usize,
    pub pending_realign_slots: BTreeSet<u64>,
}

#[derive(Clone, Debug)]
pub struct Vst3BypassLatencyTailEngine {
    config: Vst3BypassSpecConfig,
    slots: BTreeMap<u64, SlotCompensationState>,
}

fn saturating_u64_to_i64(value: u64) -> i64 {
    match i64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => i64::MAX,
    }
}

impl Vst3BypassLatencyTailEngine {
    pub fn new(config: Vst3BypassSpecConfig) -> Result<Self, SpecError> {
        config.validate()?;
        Ok(Self {
            config,
            slots: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &Vst3BypassSpecConfig {
        &self.config
    }

    pub fn slot(&self, plugin_id: u64) -> Result<&SlotCompensationState, SpecError> {
        self.slots
            .get(&plugin_id)
            .ok_or(SpecError::PluginNotFound { plugin_id })
    }

    pub fn register_plugin(
        &mut self,
        report: PluginLatencyTailReport,
    ) -> Result<SlotCompensationState, SpecError> {
        report.validate(&self.config)?;
        if self.slots.contains_key(&report.plugin_id) {
            return Err(SpecError::DuplicatePluginId {
                plugin_id: report.plugin_id,
            });
        }
        let tail_samples = report.effective_tail_samples(self.config.max_finite_tail_samples)?;
        let state = SlotCompensationState {
            plugin_id: report.plugin_id,
            allocated_pdc_samples: report.reported_latency_samples,
            active_plugin_latency_samples: report.reported_latency_samples,
            bypass_delay_line_samples: report.reported_latency_samples,
            pending_latency_samples: None,
            tail_remaining_samples: tail_samples,
            tail_policy: report.tail_policy,
            supports_vst3_bypass_param: report.supports_vst3_bypass_param,
            is_transport_playing: report.is_transport_playing,
            current_mode: BypassMode::Active,
            target_mode: BypassMode::Active,
            switch_phase: SwitchPhase::SteadyActive,
            crossfade_progress_samples: 0,
            last_sample_per_channel: vec![0.0; self.config.channel_count],
            last_report_timestamp_samples: report.report_timestamp_samples,
        };
        self.slots.insert(report.plugin_id, state.clone());
        Ok(state)
    }

    pub fn unregister_plugin(&mut self, plugin_id: u64) -> Result<(), SpecError> {
        if self.slots.remove(&plugin_id).is_none() {
            return Err(SpecError::PluginNotFound { plugin_id });
        }
        Ok(())
    }

    pub fn update_report(
        &mut self,
        report: PluginLatencyTailReport,
    ) -> Result<SlotCompensationState, SpecError> {
        report.validate(&self.config)?;
        let policy = self.config.latency_policy;
        let max_tail = self.config.max_finite_tail_samples;
        let state = self
            .slots
            .get_mut(&report.plugin_id)
            .ok_or(SpecError::PluginNotFound {
                plugin_id: report.plugin_id,
            })?;

        if report.report_timestamp_samples < state.last_report_timestamp_samples {
            return Err(SpecError::TimestampRegression {
                previous: state.last_report_timestamp_samples,
                incoming: report.report_timestamp_samples,
            });
        }

        let tail_samples = report.effective_tail_samples(max_tail)?;
        state.last_report_timestamp_samples = report.report_timestamp_samples;
        state.supports_vst3_bypass_param = report.supports_vst3_bypass_param;
        state.is_transport_playing = report.is_transport_playing;
        state.tail_policy = report.tail_policy;
        state.tail_remaining_samples = tail_samples;

        if report.reported_latency_samples != state.active_plugin_latency_samples {
            match policy {
                LatencyChangePolicy::HoldAllocatedSlot => {
                    if report.is_transport_playing {
                        state.pending_latency_samples = Some(report.reported_latency_samples);
                    } else {
                        state.active_plugin_latency_samples = report.reported_latency_samples;
                        state.allocated_pdc_samples = state
                            .allocated_pdc_samples
                            .max(report.reported_latency_samples);
                        state.bypass_delay_line_samples = state.allocated_pdc_samples;
                        state.pending_latency_samples = None;
                    }
                }
                LatencyChangePolicy::RealignOnStop => {
                    if report.is_transport_playing {
                        state.pending_latency_samples = Some(report.reported_latency_samples);
                    } else {
                        state.active_plugin_latency_samples = report.reported_latency_samples;
                        state.allocated_pdc_samples = report.reported_latency_samples;
                        state.bypass_delay_line_samples = report.reported_latency_samples;
                        state.pending_latency_samples = None;
                    }
                }
                LatencyChangePolicy::ImmediateRebuild => {
                    state.active_plugin_latency_samples = report.reported_latency_samples;
                    state.allocated_pdc_samples = report.reported_latency_samples;
                    state.bypass_delay_line_samples = report.reported_latency_samples;
                    state.pending_latency_samples = None;
                }
            }
        }

        Ok(state.clone())
    }

    pub fn request_bypass_mode(
        &mut self,
        plugin_id: u64,
        requested_mode: BypassMode,
        immediate_zero_sample: bool,
    ) -> Result<ZeroSampleSwitchReport, SpecError> {
        let max_tail = self.config.max_finite_tail_samples;
        let state = self
            .slots
            .get_mut(&plugin_id)
            .ok_or(SpecError::PluginNotFound { plugin_id })?;

        let previous_mode = state.current_mode;
        let mut effective_next = requested_mode;
        let mut click_guard_status = ClickGuardStatus::Clean;

        if requested_mode == BypassMode::HardBypass
            && !state.supports_vst3_bypass_param
            && state.tail_policy != TailPolicy::NoTail
        {
            effective_next = BypassMode::SoftBypass;
            click_guard_status = ClickGuardStatus::FallbackBypass;
        }

        if previous_mode == effective_next && state.target_mode == effective_next {
            return Ok(ZeroSampleSwitchReport {
                plugin_id,
                previous_mode,
                next_mode: effective_next,
                pdc_held_samples: state.allocated_pdc_samples,
                latency_drift_samples: 0,
                tail_samples_scheduled: state.tail_remaining_samples,
                click_guard_status,
                zero_sample_offset: true,
            });
        }

        let scheduled_tail = match effective_next {
            BypassMode::Active | BypassMode::SoftBypass => match state.tail_policy {
                TailPolicy::NoTail => 0,
                TailPolicy::Finite(samples) => samples.min(max_tail),
                TailPolicy::Infinite => INFINITE_TAIL_SENTINEL,
            },
            BypassMode::HardBypass => 0,
        };

        state.target_mode = effective_next;
        state.tail_remaining_samples = scheduled_tail;

        if immediate_zero_sample {
            state.crossfade_progress_samples = 0;
            state.switch_phase = match effective_next {
                BypassMode::Active => SwitchPhase::CrossfadeToActive,
                BypassMode::SoftBypass => SwitchPhase::CrossfadeToSoftBypass,
                BypassMode::HardBypass => SwitchPhase::CrossfadeToHardBypass,
            };
        } else {
            click_guard_status = ClickGuardStatus::DeferredSwitch;
        }

        state.bypass_delay_line_samples = state.allocated_pdc_samples;
        let latency_drift_samples = saturating_u64_to_i64(state.allocated_pdc_samples)
            .saturating_sub(saturating_u64_to_i64(state.active_plugin_latency_samples));

        Ok(ZeroSampleSwitchReport {
            plugin_id,
            previous_mode,
            next_mode: effective_next,
            pdc_held_samples: state.allocated_pdc_samples,
            latency_drift_samples,
            tail_samples_scheduled: scheduled_tail,
            click_guard_status,
            zero_sample_offset: immediate_zero_sample,
        })
    }

    pub fn compute_crossfade_gains(
        curve: AntiClickCurve,
        progress: usize,
        total: usize,
    ) -> Result<(f32, f32), SpecError> {
        if total == 0 {
            return Err(SpecError::InvalidCrossfadeTotal);
        }
        let ratio = (progress.min(total) as f32) / (total as f32);
        let (dry, wet) = match curve {
            AntiClickCurve::Linear => (1.0 - ratio, ratio),
            AntiClickCurve::EqualPower => {
                let angle = ratio * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            AntiClickCurve::RaisedCosine => {
                let wet_gain = 0.5 * (1.0 - (PI * ratio).cos());
                (1.0 - wet_gain, wet_gain)
            }
        };
        Ok((dry, wet))
    }

    pub fn process_block(
        &mut self,
        plugin_id: u64,
        dry_aligned: &[f32],
        wet_processed: &[f32],
        output: &mut [f32],
    ) -> Result<(ClickGuardStatus, f32), SpecError> {
        if dry_aligned.is_empty() {
            return Err(SpecError::EmptyFrameBuffer);
        }
        if dry_aligned.len() != wet_processed.len() || dry_aligned.len() != output.len() {
            return Err(SpecError::BufferLengthMismatch {
                expected: dry_aligned.len(),
                actual: wet_processed.len().min(output.len()),
            });
        }
        let channels = self.config.channel_count;
        if !dry_aligned.len().is_multiple_of(channels) {
            return Err(SpecError::BufferLengthMismatch {
                expected: (dry_aligned.len() / channels + 1) * channels,
                actual: dry_aligned.len(),
            });
        }

        let total_fade = self.config.crossfade_samples;
        let curve = self.config.default_curve;
        let max_delta = self.config.max_sample_step_delta;
        let state = self
            .slots
            .get_mut(&plugin_id)
            .ok_or(SpecError::PluginNotFound { plugin_id })?;

        let frame_count = dry_aligned.len() / channels;
        let mut status = ClickGuardStatus::Clean;
        let mut peak_delta = 0.0_f32;

        for frame_idx in 0..frame_count {
            let (dry_gain, wet_gain) = match state.switch_phase {
                SwitchPhase::SteadyActive => (0.0, 1.0),
                SwitchPhase::SteadySoftBypass | SwitchPhase::SteadyHardBypass => (1.0, 0.0),
                SwitchPhase::CrossfadeToActive => {
                    let gains = Self::compute_crossfade_gains(
                        curve,
                        state.crossfade_progress_samples,
                        total_fade,
                    )?;
                    state.crossfade_progress_samples =
                        state.crossfade_progress_samples.saturating_add(1);
                    if state.crossfade_progress_samples >= total_fade {
                        state.switch_phase = SwitchPhase::SteadyActive;
                        state.current_mode = BypassMode::Active;
                        state.crossfade_progress_samples = 0;
                    }
                    gains
                }
                SwitchPhase::CrossfadeToSoftBypass => {
                    let (d, w) = Self::compute_crossfade_gains(
                        curve,
                        state.crossfade_progress_samples,
                        total_fade,
                    )?;
                    state.crossfade_progress_samples =
                        state.crossfade_progress_samples.saturating_add(1);
                    if state.crossfade_progress_samples >= total_fade {
                        state.switch_phase = SwitchPhase::SteadySoftBypass;
                        state.current_mode = BypassMode::SoftBypass;
                        state.crossfade_progress_samples = 0;
                    }
                    (w, d)
                }
                SwitchPhase::CrossfadeToHardBypass => {
                    let (d, w) = Self::compute_crossfade_gains(
                        curve,
                        state.crossfade_progress_samples,
                        total_fade,
                    )?;
                    state.crossfade_progress_samples =
                        state.crossfade_progress_samples.saturating_add(1);
                    if state.crossfade_progress_samples >= total_fade {
                        state.switch_phase = SwitchPhase::SteadyHardBypass;
                        state.current_mode = BypassMode::HardBypass;
                        state.crossfade_progress_samples = 0;
                    }
                    (w, d)
                }
            };

            for ch in 0..channels {
                let idx = frame_idx * channels + ch;
                let dry_sample = dry_aligned[idx];
                let wet_sample = wet_processed[idx];
                if !dry_sample.is_finite() || !wet_sample.is_finite() {
                    return Err(SpecError::NonFiniteSampleDetected);
                }
                let mixed = dry_sample * dry_gain + wet_sample * wet_gain;
                let prev = state.last_sample_per_channel[ch];
                let delta = mixed - prev;
                let abs_delta = delta.abs();
                let clamped = if abs_delta > max_delta {
                    status = ClickGuardStatus::ClampedStep;
                    prev + delta.signum() * max_delta
                } else {
                    mixed
                };
                let applied_delta = (clamped - prev).abs();
                if applied_delta > peak_delta {
                    peak_delta = applied_delta;
                }
                output[idx] = clamped;
                state.last_sample_per_channel[ch] = clamped;
            }
        }

        Ok((status, peak_delta))
    }

    pub fn advance_tail_countdown(
        &mut self,
        plugin_id: u64,
        processed_frames: u64,
    ) -> Result<u64, SpecError> {
        let state = self
            .slots
            .get_mut(&plugin_id)
            .ok_or(SpecError::PluginNotFound { plugin_id })?;

        if state.tail_policy == TailPolicy::Infinite {
            return Ok(INFINITE_TAIL_SENTINEL);
        }
        if state.current_mode == BypassMode::SoftBypass
            || state.switch_phase == SwitchPhase::CrossfadeToSoftBypass
        {
            state.tail_remaining_samples = state
                .tail_remaining_samples
                .saturating_sub(processed_frames);
        }
        Ok(state.tail_remaining_samples)
    }

    pub fn should_keep_plugin_awake(&self, plugin_id: u64) -> Result<bool, SpecError> {
        let state = self.slot(plugin_id)?;
        let keep_awake = match state.current_mode {
            BypassMode::Active => true,
            BypassMode::SoftBypass => {
                state.tail_policy == TailPolicy::Infinite || state.tail_remaining_samples > 0
            }
            BypassMode::HardBypass => state.switch_phase == SwitchPhase::CrossfadeToHardBypass,
        };
        Ok(keep_awake)
    }

    pub fn verify_pdc_invariance(&self, plugin_id: u64) -> Result<bool, SpecError> {
        let state = self.slot(plugin_id)?;
        Ok(state.bypass_delay_line_samples == state.allocated_pdc_samples)
    }

    pub fn apply_pending_realign_on_stop(&mut self, plugin_id: u64) -> Result<u64, SpecError> {
        let state = self
            .slots
            .get_mut(&plugin_id)
            .ok_or(SpecError::PluginNotFound { plugin_id })?;
        if state.is_transport_playing {
            return Err(SpecError::NotStoppedForRealign { plugin_id });
        }
        if let Some(pending) = state.pending_latency_samples.take() {
            state.active_plugin_latency_samples = pending;
            state.allocated_pdc_samples = pending;
            state.bypass_delay_line_samples = pending;
        }
        Ok(state.allocated_pdc_samples)
    }

    pub fn bus_alignment_summary(&self) -> BusAlignmentSummary {
        let mut bus_total_pdc_samples = 0_u64;
        let mut max_tail_samples = 0_u64;
        let mut has_infinite_tail = false;
        let mut active_slot_count = 0_usize;
        let mut soft_bypass_slot_count = 0_usize;
        let mut hard_bypass_slot_count = 0_usize;
        let mut pending_realign_slots = BTreeSet::new();

        for (plugin_id, state) in &self.slots {
            if state.allocated_pdc_samples > bus_total_pdc_samples {
                bus_total_pdc_samples = state.allocated_pdc_samples;
            }
            match state.tail_policy {
                TailPolicy::NoTail => {}
                TailPolicy::Finite(samples) => {
                    if samples > max_tail_samples {
                        max_tail_samples = samples;
                    }
                }
                TailPolicy::Infinite => {
                    has_infinite_tail = true;
                    max_tail_samples = INFINITE_TAIL_SENTINEL;
                }
            }
            match state.current_mode {
                BypassMode::Active => active_slot_count += 1,
                BypassMode::SoftBypass => soft_bypass_slot_count += 1,
                BypassMode::HardBypass => hard_bypass_slot_count += 1,
            }
            if state.pending_latency_samples.is_some() {
                pending_realign_slots.insert(*plugin_id);
            }
        }

        let mut per_slot_added_delay = BTreeMap::new();
        for (plugin_id, state) in &self.slots {
            let added = bus_total_pdc_samples.saturating_sub(state.allocated_pdc_samples);
            per_slot_added_delay.insert(*plugin_id, added);
        }

        BusAlignmentSummary {
            bus_total_pdc_samples,
            per_slot_added_delay,
            max_tail_samples,
            has_infinite_tail,
            active_slot_count,
            soft_bypass_slot_count,
            hard_bypass_slot_count,
            pending_realign_slots,
        }
    }
}

#[cfg(test)]
mod tests;
