use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 24.0;
const SILENCE_DB_FLOOR: f64 = -96.0;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum ClipSpliceError {
    InvalidClipLength {
        length_samples: u64,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    BreakpointOutOfRange {
        sample_offset: u64,
        length_samples: u64,
    },
    EmptyAudioChannels,
    ChannelLengthMismatch {
        channel_index: usize,
        actual: usize,
        baseline: usize,
    },
    TargetSampleOutOfBounds {
        target_sample: usize,
        channel_len: usize,
    },
    InvalidSearchConfig {
        reason: String,
    },
    InvalidCrossfadeDuration {
        duration_samples: u64,
    },
    CrossfadeOutOfBounds {
        splice_sample: u64,
        duration_samples: u64,
    },
    BufferLengthMismatch {
        actual: usize,
        required: usize,
    },
    InvalidDeClickConfig {
        reason: String,
    },
    ClipNotFound {
        clip_id: u64,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    InvalidSplitPoint {
        clip_id: u64,
        timeline_sample: u64,
    },
    InvalidTrimRange {
        clip_id: u64,
        detail: String,
    },
    NonContiguousHeal {
        left_clip_id: u64,
        right_clip_id: u64,
    },
}

impl fmt::Display for ClipSpliceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidClipLength { length_samples } => {
                write!(
                    f,
                    "片段长度非法：采样数必须大于零，当前值为 {length_samples}"
                )
            }
            Self::InvalidGainDb { gain_db } => {
                write!(
                    f,
                    "增益值非法：{gain_db} 分贝超出允许区间 [{MIN_GAIN_DB}, {MAX_GAIN_DB}] 或非有限数"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：采样率必须大于零，当前值为 {sample_rate_hz} 赫兹"
                )
            }
            Self::BreakpointOutOfRange {
                sample_offset,
                length_samples,
            } => {
                write!(
                    f,
                    "包络断点越界：采样偏移 {sample_offset} 超出片段长度 {length_samples}"
                )
            }
            Self::EmptyAudioChannels => write!(f, "多通道音频缓冲区为空，至少需要一个有效声道"),
            Self::ChannelLengthMismatch {
                channel_index,
                actual,
                baseline,
            } => {
                write!(
                    f,
                    "声道长度不一致：第 {channel_index} 声道长度为 {actual}，与基准长度 {baseline} 不符"
                )
            }
            Self::TargetSampleOutOfBounds {
                target_sample,
                channel_len,
            } => {
                write!(
                    f,
                    "目标采样点越界：索引 {target_sample} 超出声道采样总数 {channel_len}"
                )
            }
            Self::InvalidSearchConfig { reason } => {
                write!(f, "过零点搜索配置非法：{reason}")
            }
            Self::InvalidCrossfadeDuration { duration_samples } => {
                write!(
                    f,
                    "交叉淡变时长非法：采样数必须大于零，当前值为 {duration_samples}"
                )
            }
            Self::CrossfadeOutOfBounds {
                splice_sample,
                duration_samples,
            } => {
                write!(
                    f,
                    "交叉淡变区间下溢：拼接点 {splice_sample} 无法容纳时长 {duration_samples} 的淡变窗口"
                )
            }
            Self::BufferLengthMismatch { actual, required } => {
                write!(
                    f,
                    "混音缓冲区长度不匹配：实际长度 {actual}，需要长度 {required}"
                )
            }
            Self::InvalidDeClickConfig { reason } => {
                write!(f, "防爆音斜率限制配置非法：{reason}")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到指定音频片段：片段编号 {clip_id}")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "音频片段编号重复：片段编号 {clip_id} 已存在")
            }
            Self::InvalidSplitPoint {
                clip_id,
                timeline_sample,
            } => {
                write!(
                    f,
                    "切片分割点非法：时间线位置 {timeline_sample} 不在片段 {clip_id} 内部有效区间"
                )
            }
            Self::InvalidTrimRange { clip_id, detail } => {
                write!(f, "片段裁剪范围非法（片段 {clip_id}）：{detail}")
            }
            Self::NonContiguousHeal {
                left_clip_id,
                right_clip_id,
            } => {
                write!(
                    f,
                    "无法无缝愈合片段 {left_clip_id} 与 {right_clip_id}：时间线或源音频偏移不连续"
                )
            }
        }
    }
}

impl std::error::Error for ClipSpliceError {}

pub fn db_to_linear(db: f64) -> Result<f64, ClipSpliceError> {
    validate_gain_db(db)?;
    if db <= SILENCE_DB_FLOOR + EPSILON {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, ClipSpliceError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(ClipSpliceError::InvalidGainDb { gain_db: linear });
    }
    if linear <= 1e-5 {
        return Ok(SILENCE_DB_FLOOR);
    }
    let db = 20.0 * linear.log10();
    Ok(db.clamp(MIN_GAIN_DB, MAX_GAIN_DB))
}

fn validate_gain_db(gain_db: f64) -> Result<(), ClipSpliceError> {
    if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(ClipSpliceError::InvalidGainDb { gain_db });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GainCurveKind {
    Linear,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeBreakpoint {
    pub sample_offset: u64,
    pub gain_db: f64,
    pub curve: GainCurveKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainEnvelope {
    length_samples: u64,
    base_gain_db: f64,
    breakpoints: BTreeMap<u64, EnvelopeBreakpoint>,
}

impl ClipGainEnvelope {
    pub fn new(length_samples: u64, base_gain_db: f64) -> Result<Self, ClipSpliceError> {
        if length_samples == 0 {
            return Err(ClipSpliceError::InvalidClipLength { length_samples });
        }
        validate_gain_db(base_gain_db)?;
        Ok(Self {
            length_samples,
            base_gain_db,
            breakpoints: BTreeMap::new(),
        })
    }

    pub fn length_samples(&self) -> u64 {
        self.length_samples
    }

    pub fn base_gain_db(&self) -> f64 {
        self.base_gain_db
    }

    pub fn breakpoints(&self) -> &BTreeMap<u64, EnvelopeBreakpoint> {
        &self.breakpoints
    }

    pub fn upsert_breakpoint(
        &mut self,
        sample_offset: u64,
        gain_db: f64,
        curve: GainCurveKind,
    ) -> Result<(), ClipSpliceError> {
        if sample_offset > self.length_samples {
            return Err(ClipSpliceError::BreakpointOutOfRange {
                sample_offset,
                length_samples: self.length_samples,
            });
        }
        validate_gain_db(gain_db)?;
        self.breakpoints.insert(
            sample_offset,
            EnvelopeBreakpoint {
                sample_offset,
                gain_db,
                curve,
            },
        );
        Ok(())
    }

    pub fn remove_breakpoint(&mut self, sample_offset: u64) -> Option<EnvelopeBreakpoint> {
        self.breakpoints.remove(&sample_offset)
    }

    pub fn evaluate_envelope_db(&self, sample_offset: u64) -> Result<f64, ClipSpliceError> {
        if sample_offset > self.length_samples {
            return Err(ClipSpliceError::BreakpointOutOfRange {
                sample_offset,
                length_samples: self.length_samples,
            });
        }
        if self.breakpoints.is_empty() {
            return Ok(0.0);
        }
        if let Some(exact) = self.breakpoints.get(&sample_offset) {
            return Ok(exact.gain_db);
        }
        let prev = self
            .breakpoints
            .range(..sample_offset)
            .next_back()
            .map(|(_, bp)| *bp);
        let next = self
            .breakpoints
            .range((sample_offset + 1)..)
            .next()
            .map(|(_, bp)| *bp);
        match (prev, next) {
            (None, Some(right)) => Ok(right.gain_db),
            (Some(left), None) => Ok(left.gain_db),
            (Some(left), Some(right)) => {
                let span = (right.sample_offset - left.sample_offset) as f64;
                let t = ((sample_offset - left.sample_offset) as f64 / span).clamp(0.0, 1.0);
                Ok(interpolate_gain_db(
                    left.gain_db,
                    right.gain_db,
                    t,
                    left.curve,
                ))
            }
            (None, None) => Ok(0.0),
        }
    }

    pub fn evaluate_total_db(&self, sample_offset: u64) -> Result<f64, ClipSpliceError> {
        let env_db = self.evaluate_envelope_db(sample_offset)?;
        Ok((self.base_gain_db + env_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB))
    }

    pub fn evaluate_linear(&self, sample_offset: u64) -> Result<f64, ClipSpliceError> {
        let total_db = self.evaluate_total_db(sample_offset)?;
        db_to_linear(total_db)
    }

    pub fn render_linear_curve(
        &self,
        start_offset: u64,
        count: usize,
    ) -> Result<Vec<f64>, ClipSpliceError> {
        let end_offset = start_offset.checked_add(count as u64).ok_or(
            ClipSpliceError::BreakpointOutOfRange {
                sample_offset: u64::MAX,
                length_samples: self.length_samples,
            },
        )?;
        if end_offset > self.length_samples {
            return Err(ClipSpliceError::BreakpointOutOfRange {
                sample_offset: end_offset,
                length_samples: self.length_samples,
            });
        }
        let mut out = Vec::with_capacity(count);
        for idx in 0..count {
            out.push(self.evaluate_linear(start_offset + idx as u64)?);
        }
        Ok(out)
    }

    fn curve_at_or_before(&self, sample_offset: u64) -> GainCurveKind {
        self.breakpoints
            .range(..=sample_offset)
            .next_back()
            .map_or(GainCurveKind::Linear, |(_, bp)| bp.curve)
    }
}

fn interpolate_gain_db(start_db: f64, end_db: f64, t: f64, curve: GainCurveKind) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    match curve {
        GainCurveKind::Linear => start_db + (end_db - start_db) * clamped_t,
        GainCurveKind::Logarithmic => {
            let shaped = (1.0 + 9.0 * clamped_t).log10();
            start_db + (end_db - start_db) * shaped
        }
        GainCurveKind::SCurve => {
            let shaped = clamped_t * clamped_t * (3.0 - 2.0 * clamped_t);
            start_db + (end_db - start_db) * shaped
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroCrossingPolarity {
    Any,
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossingSearchConfig {
    pub window_radius_samples: usize,
    pub polarity: ZeroCrossingPolarity,
    pub silence_floor_amplitude: f64,
    pub require_all_channels: bool,
}

impl ZeroCrossingSearchConfig {
    pub fn validate(&self) -> Result<(), ClipSpliceError> {
        if !self.silence_floor_amplitude.is_finite() || self.silence_floor_amplitude < 0.0 {
            return Err(ClipSpliceError::InvalidSearchConfig {
                reason: String::from("静音门限振幅必须为非负有限数"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroCrossingMatchKind {
    JointZeroCrossing,
    QuietestFallback,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossingResult {
    pub selected_sample: usize,
    pub offset_from_target: isize,
    pub match_kind: ZeroCrossingMatchKind,
    pub joint_energy: f64,
    pub peak_amplitude: f64,
}

fn is_channel_zero_crossing(
    prev: f32,
    curr: f32,
    polarity: ZeroCrossingPolarity,
    silence_floor: f64,
) -> bool {
    let p = f64::from(prev);
    let c = f64::from(curr);
    if !p.is_finite() || !c.is_finite() {
        return false;
    }
    if c.abs() <= silence_floor {
        return match polarity {
            ZeroCrossingPolarity::Any => true,
            ZeroCrossingPolarity::Rising => p <= c,
            ZeroCrossingPolarity::Falling => p >= c,
        };
    }
    match polarity {
        ZeroCrossingPolarity::Any => (p <= 0.0 && c > 0.0) || (p >= 0.0 && c < 0.0),
        ZeroCrossingPolarity::Rising => p <= 0.0 && c > 0.0,
        ZeroCrossingPolarity::Falling => p >= 0.0 && c < 0.0,
    }
}

fn sample_joint_metrics(channels: &[&[f32]], index: usize) -> (f64, f64) {
    let mut energy = 0.0;
    let mut peak = 0.0_f64;
    for ch in channels {
        let v = f64::from(ch[index]);
        let abs_v = v.abs();
        energy += v * v;
        if abs_v > peak {
            peak = abs_v;
        }
    }
    (energy, peak)
}

pub fn find_joint_zero_crossing(
    channels: &[&[f32]],
    target_sample: usize,
    config: &ZeroCrossingSearchConfig,
) -> Result<ZeroCrossingResult, ClipSpliceError> {
    config.validate()?;
    if channels.is_empty() {
        return Err(ClipSpliceError::EmptyAudioChannels);
    }
    let baseline = channels[0].len();
    if baseline == 0 {
        return Err(ClipSpliceError::EmptyAudioChannels);
    }
    for (idx, ch) in channels.iter().enumerate() {
        if ch.len() != baseline {
            return Err(ClipSpliceError::ChannelLengthMismatch {
                channel_index: idx,
                actual: ch.len(),
                baseline,
            });
        }
    }
    if target_sample >= baseline {
        return Err(ClipSpliceError::TargetSampleOutOfBounds {
            target_sample,
            channel_len: baseline,
        });
    }

    let win_start = target_sample.saturating_sub(config.window_radius_samples);
    let win_end = (target_sample + config.window_radius_samples).min(baseline - 1);

    let mut best_zc: Option<(usize, usize, f64, f64)> = None;
    let mut best_quiet: Option<(usize, usize, f64, f64)> = None;

    for idx in win_start..=win_end {
        let dist = idx.abs_diff(target_sample);
        let (energy, peak) = sample_joint_metrics(channels, idx);

        let update_quiet = match best_quiet {
            None => true,
            Some((_, prev_dist, prev_energy, _)) => {
                energy + EPSILON < prev_energy
                    || ((energy - prev_energy).abs() <= EPSILON && dist < prev_dist)
            }
        };
        if update_quiet {
            best_quiet = Some((idx, dist, energy, peak));
        }

        if idx > 0 {
            let mut matched_count = 0usize;
            for ch in channels {
                if is_channel_zero_crossing(
                    ch[idx - 1],
                    ch[idx],
                    config.polarity,
                    config.silence_floor_amplitude,
                ) {
                    matched_count += 1;
                }
            }
            let is_match = if config.require_all_channels {
                matched_count == channels.len()
            } else {
                matched_count > 0
            };
            if is_match {
                let update_zc = match best_zc {
                    None => true,
                    Some((_, prev_dist, prev_energy, _)) => {
                        dist < prev_dist || (dist == prev_dist && energy < prev_energy)
                    }
                };
                if update_zc {
                    best_zc = Some((idx, dist, energy, peak));
                }
            }
        }
    }

    if let Some((selected, _, joint_energy, peak_amplitude)) = best_zc {
        return Ok(ZeroCrossingResult {
            selected_sample: selected,
            offset_from_target: selected as isize - target_sample as isize,
            match_kind: ZeroCrossingMatchKind::JointZeroCrossing,
            joint_energy,
            peak_amplitude,
        });
    }

    if let Some((selected, _, joint_energy, peak_amplitude)) = best_quiet {
        return Ok(ZeroCrossingResult {
            selected_sample: selected,
            offset_from_target: selected as isize - target_sample as isize,
            match_kind: ZeroCrossingMatchKind::QuietestFallback,
            joint_energy,
            peak_amplitude,
        });
    }

    Err(ClipSpliceError::TargetSampleOutOfBounds {
        target_sample,
        channel_len: baseline,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeLaw {
    EqualPower,
    EqualGain,
    SCurveEqualGain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeAlignment {
    Centered,
    PreSplice,
    PostSplice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeSpec {
    pub splice_sample: u64,
    pub duration_samples: u64,
    pub law: CrossfadeLaw,
    pub alignment: CrossfadeAlignment,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeWeights {
    pub fade_out: f64,
    pub fade_in: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeSchedule {
    start_sample: u64,
    end_sample: u64,
    spec: CrossfadeSpec,
}

impl CrossfadeSchedule {
    pub fn build(spec: CrossfadeSpec) -> Result<Self, ClipSpliceError> {
        if spec.duration_samples == 0 {
            return Err(ClipSpliceError::InvalidCrossfadeDuration {
                duration_samples: spec.duration_samples,
            });
        }
        let start_sample = match spec.alignment {
            CrossfadeAlignment::Centered => {
                let half = spec.duration_samples / 2;
                spec.splice_sample.checked_sub(half).ok_or(
                    ClipSpliceError::CrossfadeOutOfBounds {
                        splice_sample: spec.splice_sample,
                        duration_samples: spec.duration_samples,
                    },
                )?
            }
            CrossfadeAlignment::PreSplice => spec
                .splice_sample
                .checked_sub(spec.duration_samples)
                .ok_or(ClipSpliceError::CrossfadeOutOfBounds {
                    splice_sample: spec.splice_sample,
                    duration_samples: spec.duration_samples,
                })?,
            CrossfadeAlignment::PostSplice => spec.splice_sample,
        };
        let end_sample = start_sample.checked_add(spec.duration_samples).ok_or(
            ClipSpliceError::CrossfadeOutOfBounds {
                splice_sample: spec.splice_sample,
                duration_samples: spec.duration_samples,
            },
        )?;
        Ok(Self {
            start_sample,
            end_sample,
            spec,
        })
    }

    pub fn start_sample(&self) -> u64 {
        self.start_sample
    }

    pub fn end_sample(&self) -> u64 {
        self.end_sample
    }

    pub fn spec(&self) -> CrossfadeSpec {
        self.spec
    }

    pub fn evaluate_weights(&self, timeline_sample: u64) -> CrossfadeWeights {
        if timeline_sample <= self.start_sample {
            return CrossfadeWeights {
                fade_out: 1.0,
                fade_in: 0.0,
            };
        }
        if timeline_sample >= self.end_sample {
            return CrossfadeWeights {
                fade_out: 0.0,
                fade_in: 1.0,
            };
        }
        let span = self.spec.duration_samples as f64;
        let t = ((timeline_sample - self.start_sample) as f64 / span).clamp(0.0, 1.0);
        match self.spec.law {
            CrossfadeLaw::EqualPower => {
                let angle = t * FRAC_PI_2;
                CrossfadeWeights {
                    fade_out: angle.cos(),
                    fade_in: angle.sin(),
                }
            }
            CrossfadeLaw::EqualGain => CrossfadeWeights {
                fade_out: 1.0 - t,
                fade_in: t,
            },
            CrossfadeLaw::SCurveEqualGain => {
                let s = t * t * (3.0 - 2.0 * t);
                CrossfadeWeights {
                    fade_out: 1.0 - s,
                    fade_in: s,
                }
            }
        }
    }

    pub fn render_weights(&self) -> Vec<CrossfadeWeights> {
        let len = self.spec.duration_samples as usize;
        let mut weights = Vec::with_capacity(len);
        for offset in 0..self.spec.duration_samples {
            weights.push(self.evaluate_weights(self.start_sample + offset));
        }
        weights
    }

    pub fn mix_mono_buffers(
        &self,
        outgoing: &[f32],
        incoming: &[f32],
        output: &mut [f32],
    ) -> Result<(), ClipSpliceError> {
        let required = self.spec.duration_samples as usize;
        if outgoing.len() != required {
            return Err(ClipSpliceError::BufferLengthMismatch {
                actual: outgoing.len(),
                required,
            });
        }
        if incoming.len() != required {
            return Err(ClipSpliceError::BufferLengthMismatch {
                actual: incoming.len(),
                required,
            });
        }
        if output.len() != required {
            return Err(ClipSpliceError::BufferLengthMismatch {
                actual: output.len(),
                required,
            });
        }
        for idx in 0..required {
            let w = self.evaluate_weights(self.start_sample + idx as u64);
            let mixed =
                f64::from(outgoing[idx]) * w.fade_out + f64::from(incoming[idx]) * w.fade_in;
            output[idx] = mixed as f32;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeClickRampConfig {
    pub sample_rate_hz: u32,
    pub max_db_per_ms: f64,
    pub max_linear_step_per_sample: f64,
    pub min_ramp_samples: usize,
    pub discontinuity_threshold: f64,
}

impl DeClickRampConfig {
    pub fn validate(&self) -> Result<(), ClipSpliceError> {
        if self.sample_rate_hz == 0 {
            return Err(ClipSpliceError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.max_db_per_ms.is_finite() || self.max_db_per_ms <= 0.0 {
            return Err(ClipSpliceError::InvalidDeClickConfig {
                reason: String::from("每毫秒最大分贝变化率必须为正有限数"),
            });
        }
        if !self.max_linear_step_per_sample.is_finite() || self.max_linear_step_per_sample <= 0.0 {
            return Err(ClipSpliceError::InvalidDeClickConfig {
                reason: String::from("单采样最大线性步进必须为正有限数"),
            });
        }
        if !self.discontinuity_threshold.is_finite() || self.discontinuity_threshold <= 0.0 {
            return Err(ClipSpliceError::InvalidDeClickConfig {
                reason: String::from("波形跳变检测阈值必须为正有限数"),
            });
        }
        Ok(())
    }

    pub fn effective_max_step(&self) -> f64 {
        let samples_per_ms = f64::from(self.sample_rate_hz) / 1000.0;
        let db_step = self.max_db_per_ms / samples_per_ms.max(1.0);
        let linear_ratio_step = 10.0_f64.powf(db_step / 20.0) - 1.0;
        let ramp_bound = if self.min_ramp_samples > 0 {
            1.0 / (self.min_ramp_samples as f64)
        } else {
            self.max_linear_step_per_sample
        };
        self.max_linear_step_per_sample
            .min(linear_ratio_step.max(EPSILON))
            .min(ramp_bound)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeClickRampReport {
    pub clamped_samples: usize,
    pub max_observed_delta: f64,
    pub max_applied_delta: f64,
    pub ramp_segments: usize,
}

pub fn apply_declick_gain_ramp(
    target_gains: &[f64],
    initial_gain: f64,
    config: &DeClickRampConfig,
) -> Result<(Vec<f64>, DeClickRampReport), ClipSpliceError> {
    config.validate()?;
    if !initial_gain.is_finite() || initial_gain < 0.0 {
        return Err(ClipSpliceError::InvalidDeClickConfig {
            reason: String::from("初始线性增益必须为非负有限数"),
        });
    }
    let max_step = config.effective_max_step();
    let mut smoothed = Vec::with_capacity(target_gains.len());
    let mut current = initial_gain;
    let mut clamped_samples = 0usize;
    let mut max_observed_delta = 0.0_f64;
    let mut max_applied_delta = 0.0_f64;
    let mut ramp_segments = 0usize;
    let mut in_ramp = false;

    for &target in target_gains {
        if !target.is_finite() || target < 0.0 {
            return Err(ClipSpliceError::InvalidDeClickConfig {
                reason: String::from("目标增益序列包含非法负数或非有限值"),
            });
        }
        let delta = target - current;
        let abs_delta = delta.abs();
        if abs_delta > max_observed_delta {
            max_observed_delta = abs_delta;
        }
        let next_val = if abs_delta > max_step {
            clamped_samples += 1;
            if !in_ramp {
                ramp_segments += 1;
                in_ramp = true;
            }
            current + delta.signum() * max_step
        } else {
            in_ramp = false;
            target
        };
        let applied = (next_val - current).abs();
        if applied > max_applied_delta {
            max_applied_delta = applied;
        }
        current = next_val;
        smoothed.push(current);
    }

    Ok((
        smoothed,
        DeClickRampReport {
            clamped_samples,
            max_observed_delta,
            max_applied_delta,
            ramp_segments,
        },
    ))
}

pub fn detect_splice_discontinuities(
    channels: &[&[f32]],
    splice_sample: usize,
    threshold: f64,
) -> Result<Vec<(usize, f64)>, ClipSpliceError> {
    if !threshold.is_finite() || threshold <= 0.0 {
        return Err(ClipSpliceError::InvalidDeClickConfig {
            reason: String::from("波形跳变检测阈值必须为正有限数"),
        });
    }
    if channels.is_empty() {
        return Err(ClipSpliceError::EmptyAudioChannels);
    }
    let baseline = channels[0].len();
    for (idx, ch) in channels.iter().enumerate() {
        if ch.len() != baseline {
            return Err(ClipSpliceError::ChannelLengthMismatch {
                channel_index: idx,
                actual: ch.len(),
                baseline,
            });
        }
    }
    if splice_sample == 0 || splice_sample >= baseline {
        return Err(ClipSpliceError::TargetSampleOutOfBounds {
            target_sample: splice_sample,
            channel_len: baseline,
        });
    }
    let mut hits = Vec::new();
    for (idx, ch) in channels.iter().enumerate() {
        let jump = (f64::from(ch[splice_sample]) - f64::from(ch[splice_sample - 1])).abs();
        if jump > threshold {
            hits.push((idx, jump));
        }
    }
    Ok(hits)
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioClip {
    pub clip_id: u64,
    pub timeline_start: u64,
    pub source_offset: u64,
    pub envelope: ClipGainEnvelope,
}

impl AudioClip {
    pub fn length_samples(&self) -> u64 {
        self.envelope.length_samples()
    }

    pub fn timeline_end(&self) -> u64 {
        self.timeline_start.saturating_add(self.length_samples())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipEditOp {
    Split {
        clip_id: u64,
        timeline_sample: u64,
        right_clip_id: u64,
    },
    TrimStart {
        clip_id: u64,
        new_timeline_start: u64,
    },
    TrimEnd {
        clip_id: u64,
        new_length_samples: u64,
    },
    Heal {
        left_clip_id: u64,
        right_clip_id: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpliceAuditFinding {
    pub clip_id: u64,
    pub severity: AuditSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpliceAuditReport {
    pub audited_clip_ids: BTreeSet<u64>,
    pub findings: Vec<SpliceAuditFinding>,
}

impl SpliceAuditReport {
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipTimelineSession {
    clips: BTreeMap<u64, AudioClip>,
    crossfades: BTreeMap<(u64, u64), CrossfadeSchedule>,
}

impl ClipTimelineSession {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            crossfades: BTreeMap::new(),
        }
    }

    pub fn insert_clip(&mut self, clip: AudioClip) -> Result<(), ClipSpliceError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(ClipSpliceError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn register_crossfade(
        &mut self,
        left_clip_id: u64,
        right_clip_id: u64,
        schedule: CrossfadeSchedule,
    ) -> Result<(), ClipSpliceError> {
        if !self.clips.contains_key(&left_clip_id) {
            return Err(ClipSpliceError::ClipNotFound {
                clip_id: left_clip_id,
            });
        }
        if !self.clips.contains_key(&right_clip_id) {
            return Err(ClipSpliceError::ClipNotFound {
                clip_id: right_clip_id,
            });
        }
        self.crossfades
            .insert((left_clip_id, right_clip_id), schedule);
        Ok(())
    }

    pub fn clip(&self, clip_id: u64) -> Option<&AudioClip> {
        self.clips.get(&clip_id)
    }

    pub fn clips(&self) -> &BTreeMap<u64, AudioClip> {
        &self.clips
    }

    pub fn apply_batch_edits(&mut self, ops: &[ClipEditOp]) -> Result<(), ClipSpliceError> {
        let mut staged = self.clone();
        for op in ops {
            staged.apply_single_edit(op)?;
        }
        *self = staged;
        Ok(())
    }

    fn apply_single_edit(&mut self, op: &ClipEditOp) -> Result<(), ClipSpliceError> {
        match *op {
            ClipEditOp::Split {
                clip_id,
                timeline_sample,
                right_clip_id,
            } => {
                if self.clips.contains_key(&right_clip_id) {
                    return Err(ClipSpliceError::DuplicateClipId {
                        clip_id: right_clip_id,
                    });
                }
                let clip = self
                    .clips
                    .get(&clip_id)
                    .ok_or(ClipSpliceError::ClipNotFound { clip_id })?
                    .clone();
                if timeline_sample <= clip.timeline_start || timeline_sample >= clip.timeline_end()
                {
                    return Err(ClipSpliceError::InvalidSplitPoint {
                        clip_id,
                        timeline_sample,
                    });
                }
                let split_offset = timeline_sample - clip.timeline_start;
                let right_len = clip.length_samples() - split_offset;
                let split_db = clip.envelope.evaluate_envelope_db(split_offset)?;
                let split_curve = clip.envelope.curve_at_or_before(split_offset);

                let mut left_env =
                    ClipGainEnvelope::new(split_offset, clip.envelope.base_gain_db())?;
                for (&pos, bp) in clip.envelope.breakpoints().range(..split_offset) {
                    left_env.upsert_breakpoint(pos, bp.gain_db, bp.curve)?;
                }
                left_env.upsert_breakpoint(split_offset, split_db, split_curve)?;

                let mut right_env = ClipGainEnvelope::new(right_len, clip.envelope.base_gain_db())?;
                right_env.upsert_breakpoint(0, split_db, split_curve)?;
                for (&pos, bp) in clip.envelope.breakpoints().range((split_offset + 1)..) {
                    right_env.upsert_breakpoint(pos - split_offset, bp.gain_db, bp.curve)?;
                }

                let left_clip = AudioClip {
                    clip_id,
                    timeline_start: clip.timeline_start,
                    source_offset: clip.source_offset,
                    envelope: left_env,
                };
                let right_clip = AudioClip {
                    clip_id: right_clip_id,
                    timeline_start: timeline_sample,
                    source_offset: clip.source_offset + split_offset,
                    envelope: right_env,
                };
                self.clips.insert(clip_id, left_clip);
                self.clips.insert(right_clip_id, right_clip);
                Ok(())
            }
            ClipEditOp::TrimStart {
                clip_id,
                new_timeline_start,
            } => {
                let clip = self
                    .clips
                    .get(&clip_id)
                    .ok_or(ClipSpliceError::ClipNotFound { clip_id })?
                    .clone();
                if new_timeline_start < clip.timeline_start
                    || new_timeline_start >= clip.timeline_end()
                {
                    return Err(ClipSpliceError::InvalidTrimRange {
                        clip_id,
                        detail: String::from("新起始位置超出片段可裁剪范围"),
                    });
                }
                let delta = new_timeline_start - clip.timeline_start;
                if delta == 0 {
                    return Ok(());
                }
                let new_len = clip.length_samples() - delta;
                let boundary_db = clip.envelope.evaluate_envelope_db(delta)?;
                let boundary_curve = clip.envelope.curve_at_or_before(delta);

                let mut new_env = ClipGainEnvelope::new(new_len, clip.envelope.base_gain_db())?;
                new_env.upsert_breakpoint(0, boundary_db, boundary_curve)?;
                for (&pos, bp) in clip.envelope.breakpoints().range((delta + 1)..) {
                    new_env.upsert_breakpoint(pos - delta, bp.gain_db, bp.curve)?;
                }
                self.clips.insert(
                    clip_id,
                    AudioClip {
                        clip_id,
                        timeline_start: new_timeline_start,
                        source_offset: clip.source_offset + delta,
                        envelope: new_env,
                    },
                );
                Ok(())
            }
            ClipEditOp::TrimEnd {
                clip_id,
                new_length_samples,
            } => {
                let clip = self
                    .clips
                    .get(&clip_id)
                    .ok_or(ClipSpliceError::ClipNotFound { clip_id })?
                    .clone();
                if new_length_samples == 0 || new_length_samples > clip.length_samples() {
                    return Err(ClipSpliceError::InvalidTrimRange {
                        clip_id,
                        detail: String::from("新片段长度必须大于零且不超过原长度"),
                    });
                }
                if new_length_samples == clip.length_samples() {
                    return Ok(());
                }
                let boundary_db = clip.envelope.evaluate_envelope_db(new_length_samples)?;
                let boundary_curve = clip.envelope.curve_at_or_before(new_length_samples);

                let mut new_env =
                    ClipGainEnvelope::new(new_length_samples, clip.envelope.base_gain_db())?;
                for (&pos, bp) in clip.envelope.breakpoints().range(..new_length_samples) {
                    new_env.upsert_breakpoint(pos, bp.gain_db, bp.curve)?;
                }
                new_env.upsert_breakpoint(new_length_samples, boundary_db, boundary_curve)?;
                self.clips.insert(
                    clip_id,
                    AudioClip {
                        clip_id,
                        timeline_start: clip.timeline_start,
                        source_offset: clip.source_offset,
                        envelope: new_env,
                    },
                );
                Ok(())
            }
            ClipEditOp::Heal {
                left_clip_id,
                right_clip_id,
            } => {
                if left_clip_id == right_clip_id {
                    return Err(ClipSpliceError::NonContiguousHeal {
                        left_clip_id,
                        right_clip_id,
                    });
                }
                let left = self
                    .clips
                    .get(&left_clip_id)
                    .ok_or(ClipSpliceError::ClipNotFound {
                        clip_id: left_clip_id,
                    })?
                    .clone();
                let right = self
                    .clips
                    .get(&right_clip_id)
                    .ok_or(ClipSpliceError::ClipNotFound {
                        clip_id: right_clip_id,
                    })?
                    .clone();
                let timeline_contiguous = left.timeline_end() == right.timeline_start;
                let source_contiguous =
                    left.source_offset.saturating_add(left.length_samples()) == right.source_offset;
                let base_gain_match =
                    (left.envelope.base_gain_db() - right.envelope.base_gain_db()).abs() <= EPSILON;
                if !timeline_contiguous || !source_contiguous || !base_gain_match {
                    return Err(ClipSpliceError::NonContiguousHeal {
                        left_clip_id,
                        right_clip_id,
                    });
                }
                let left_len = left.length_samples();
                let total_len = left_len + right.length_samples();
                let mut merged_env =
                    ClipGainEnvelope::new(total_len, left.envelope.base_gain_db())?;
                for (&pos, bp) in left.envelope.breakpoints() {
                    merged_env.upsert_breakpoint(pos, bp.gain_db, bp.curve)?;
                }
                for (&pos, bp) in right.envelope.breakpoints() {
                    let target_pos = left_len + pos;
                    if pos == 0 {
                        if let Some(existing) = merged_env.breakpoints().get(&target_pos) {
                            if (existing.gain_db - bp.gain_db).abs() <= EPSILON {
                                merged_env.upsert_breakpoint(target_pos, bp.gain_db, bp.curve)?;
                                continue;
                            }
                        }
                    }
                    merged_env.upsert_breakpoint(target_pos, bp.gain_db, bp.curve)?;
                }
                self.clips.remove(&right_clip_id);
                self.crossfades.remove(&(left_clip_id, right_clip_id));
                self.clips.insert(
                    left_clip_id,
                    AudioClip {
                        clip_id: left_clip_id,
                        timeline_start: left.timeline_start,
                        source_offset: left.source_offset,
                        envelope: merged_env,
                    },
                );
                Ok(())
            }
        }
    }

    pub fn audit_session(&self, max_step_db_per_sample: f64) -> SpliceAuditReport {
        let mut audited_clip_ids = BTreeSet::new();
        let mut findings = Vec::new();
        let mut ordered: Vec<&AudioClip> = self.clips.values().collect();
        ordered.sort_by_key(|c| (c.timeline_start, c.clip_id));

        for clip in &ordered {
            audited_clip_ids.insert(clip.clip_id);
            let mut prev_bp: Option<EnvelopeBreakpoint> = None;
            for bp in clip.envelope.breakpoints().values() {
                if let Some(prev) = prev_bp {
                    let span = bp.sample_offset.saturating_sub(prev.sample_offset);
                    if span > 0 {
                        let slope = (bp.gain_db - prev.gain_db).abs() / (span as f64);
                        if slope > max_step_db_per_sample {
                            findings.push(SpliceAuditFinding {
                                clip_id: clip.clip_id,
                                severity: AuditSeverity::Warning,
                                message: format!(
                                    "包络区间 [{}, {}] 斜率过高（{:.3} 分贝/采样），建议启用防爆音斜率平滑",
                                    prev.sample_offset, bp.sample_offset, slope
                                ),
                            });
                        }
                    }
                }
                prev_bp = Some(*bp);
            }
        }

        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.timeline_end() > right.timeline_start {
                let has_xfade = self.crossfades.contains_key(&(left.clip_id, right.clip_id));
                if !has_xfade {
                    findings.push(SpliceAuditFinding {
                        clip_id: right.clip_id,
                        severity: AuditSeverity::Error,
                        message: format!(
                            "片段 {} 与片段 {} 在时间线存在重叠但缺少交叉淡变调度",
                            left.clip_id, right.clip_id
                        ),
                    });
                }
            }
        }

        for (&(left_id, right_id), schedule) in &self.crossfades {
            if let (Some(left), Some(right)) = (self.clips.get(&left_id), self.clips.get(&right_id))
            {
                let dur = schedule.spec().duration_samples;
                if dur > left.length_samples() || dur > right.length_samples() {
                    findings.push(SpliceAuditFinding {
                        clip_id: left_id,
                        severity: AuditSeverity::Error,
                        message: format!(
                            "片段 {left_id} 与 {right_id} 的交叉淡变时长 {dur} 超出片段自身长度"
                        ),
                    });
                }
            }
        }

        SpliceAuditReport {
            audited_clip_ids,
            findings,
        }
    }
}

impl Default for ClipTimelineSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
