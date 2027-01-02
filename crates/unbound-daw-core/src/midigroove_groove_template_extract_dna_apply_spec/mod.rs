use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrooveDnaError {
    InvalidConfig(String),
    InvalidTimeSignature(String),
    InvalidTempo(String),
    EmptySource(String),
    InvalidAudioSignal(String),
    InvalidMidiNote(String),
    InvalidTemplate(String),
    InvalidBlendWeights(String),
    TemplateNotFound(String),
    ClipNotFound(String),
    SnapshotMismatch(String),
    CommitRejected(String),
    SlotConflict(String),
}

impl fmt::Display for GrooveDnaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置参数无效：{}", msg),
            Self::InvalidTimeSignature(msg) => write!(f, "拍号参数无效：{}", msg),
            Self::InvalidTempo(msg) => write!(f, "速度参数无效：{}", msg),
            Self::EmptySource(msg) => write!(f, "输入源为空：{}", msg),
            Self::InvalidAudioSignal(msg) => write!(f, "音频信号数据无效：{}", msg),
            Self::InvalidMidiNote(msg) => write!(f, "MIDI 音符数据无效：{}", msg),
            Self::InvalidTemplate(msg) => write!(f, "律动 DNA 模板无效：{}", msg),
            Self::InvalidBlendWeights(msg) => write!(f, "三轴混合权重无效：{}", msg),
            Self::TemplateNotFound(msg) => write!(f, "未找到律动模板：{}", msg),
            Self::ClipNotFound(msg) => write!(f, "未找到 MIDI 片段：{}", msg),
            Self::SnapshotMismatch(msg) => write!(f, "片段快照校验不一致：{}", msg),
            Self::CommitRejected(msg) => write!(f, "非破坏性提交被拒绝：{}", msg),
            Self::SlotConflict(msg) => write!(f, "网格槽位冲突：{}", msg),
        }
    }
}

impl std::error::Error for GrooveDnaError {}

fn fnv1a_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn fnv1a_update_str(hash: u64, value: &str) -> u64 {
    let h = fnv1a_update_bytes(hash, &(value.len() as u64).to_le_bytes());
    fnv1a_update_bytes(h, value.as_bytes())
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let canonical = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &canonical.to_bits().to_le_bytes())
}

fn splitmix64_step(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn deterministic_bipolar_unit(seed: u64, key: u64) -> f64 {
    let mixed = splitmix64_step(seed ^ splitmix64_step(key));
    let unit = (mixed >> 11) as f64 / ((1_u64 << 53) as f64);
    unit * 2.0 - 1.0
}

fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn clamp_range(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() {
        return min;
    }
    value.clamp(min, max)
}

fn validate_finite_range(
    value: f64,
    min: f64,
    max: f64,
    field: &str,
) -> Result<(), GrooveDnaError> {
    if !value.is_finite() || value < min || value > max {
        return Err(GrooveDnaError::InvalidConfig(format!(
            "{} 必须在 [{:.4}, {:.4}] 范围内，当前为 {}",
            field, min, max, value
        )));
    }
    Ok(())
}

fn validate_non_empty_id(value: &str, field: &str) -> Result<(), GrooveDnaError> {
    if value.trim().is_empty() {
        return Err(GrooveDnaError::InvalidConfig(format!("{} 不能为空", field)));
    }
    Ok(())
}

fn compute_median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) * 0.5
    }
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn linear_to_db(amplitude: f64) -> f64 {
    if amplitude <= 1.0e-9 {
        -180.0
    } else {
        20.0 * amplitude.log10()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, GrooveDnaError> {
        if numerator == 0 || numerator > 32 {
            return Err(GrooveDnaError::InvalidTimeSignature(format!(
                "分子必须在 1 到 32 之间，当前为 {}",
                numerator
            )));
        }
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(GrooveDnaError::InvalidTimeSignature(format!(
                "分母必须为 1/2/4/8/16/32 之一，当前为 {}",
                denominator
            )));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn quarter_beats_per_bar(&self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, GrooveDnaError> {
        if ppq == 0 || ppq > 15_360 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "PPQ 必须在 1 到 15360 之间，当前为 {}",
                ppq
            )));
        }
        let raw = u64::from(self.numerator) * u64::from(ppq) * 4;
        let denom = u64::from(self.denominator);
        if raw % denom != 0 {
            return Err(GrooveDnaError::InvalidTimeSignature(format!(
                "拍号 {}/{} 在 PPQ={} 下无法整除为整数 tick",
                self.numerator, self.denominator, ppq
            )));
        }
        Ok(raw / denom)
    }

    pub fn is_compound(&self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubdivisionGrid {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    SixtyFourth,
    CustomStepsPerBar(u16),
}

impl SubdivisionGrid {
    pub fn steps_per_bar(&self, sig: TimeSignature) -> Result<u16, GrooveDnaError> {
        let quarter_beats = sig.quarter_beats_per_bar();
        let computed = match *self {
            Self::Quarter => quarter_beats,
            Self::Eighth => quarter_beats * 2.0,
            Self::EighthTriplet => quarter_beats * 3.0,
            Self::Sixteenth => quarter_beats * 4.0,
            Self::SixteenthTriplet => quarter_beats * 6.0,
            Self::ThirtySecond => quarter_beats * 8.0,
            Self::SixtyFourth => quarter_beats * 16.0,
            Self::CustomStepsPerBar(count) => {
                if count == 0 || count > 512 {
                    return Err(GrooveDnaError::InvalidConfig(format!(
                        "自定义每小节步数必须在 1 到 512 之间，当前为 {}",
                        count
                    )));
                }
                return Ok(count);
            }
        };
        let rounded = computed.round();
        if (computed - rounded).abs() > 1.0e-6 || rounded < 1.0 || rounded > 512.0 {
            return Err(GrooveDnaError::InvalidTimeSignature(format!(
                "拍号 {}/{} 与当前网格细分无法形成整数步数",
                sig.numerator, sig.denominator
            )));
        }
        Ok(rounded as u16)
    }

    pub fn ticks_per_step(&self, sig: TimeSignature, ppq: u32) -> Result<f64, GrooveDnaError> {
        let bar_ticks = sig.ticks_per_bar(ppq)?;
        let steps = self.steps_per_bar(sig)?;
        Ok(bar_ticks as f64 / f64::from(steps))
    }

    pub fn tag(&self) -> u64 {
        match *self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::EighthTriplet => 3,
            Self::Sixteenth => 4,
            Self::SixteenthTriplet => 5,
            Self::ThirtySecond => 6,
            Self::SixtyFourth => 7,
            Self::CustomStepsPerBar(n) => 1000 + u64::from(n),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridCoordinate {
    pub bar_index: u32,
    pub step_index: u16,
    pub cycle_slot: u16,
    pub microtiming_ticks: f64,
    pub microtiming_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSpan {
    pub bpm: f64,
    pub ppq: u32,
    pub sample_rate_hz: f64,
}

impl TempoSpan {
    pub fn new(bpm: f64, ppq: u32, sample_rate_hz: f64) -> Result<Self, GrooveDnaError> {
        if !bpm.is_finite() || bpm < 20.0 || bpm > 400.0 {
            return Err(GrooveDnaError::InvalidTempo(format!(
                "BPM 必须在 [20.0, 400.0] 范围内，当前为 {}",
                bpm
            )));
        }
        if ppq == 0 || ppq > 15_360 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "PPQ 必须在 1 到 15360 之间，当前为 {}",
                ppq
            )));
        }
        if !sample_rate_hz.is_finite() || sample_rate_hz < 8_000.0 || sample_rate_hz > 384_000.0 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "采样率必须在 [8000.0, 384000.0] 范围内，当前为 {}",
                sample_rate_hz
            )));
        }
        Ok(Self {
            bpm,
            ppq,
            sample_rate_hz,
        })
    }

    pub fn ticks_per_second(&self) -> f64 {
        (self.bpm / 60.0) * f64::from(self.ppq)
    }

    pub fn samples_to_ticks(&self, sample_offset: f64) -> f64 {
        (sample_offset / self.sample_rate_hz) * self.ticks_per_second()
    }

    pub fn ticks_to_ms(&self, ticks: f64) -> f64 {
        (ticks / self.ticks_per_second()) * 1000.0
    }

    pub fn ms_to_ticks(&self, ms: f64) -> f64 {
        (ms / 1000.0) * self.ticks_per_second()
    }

    pub fn ticks_to_samples(&self, ticks: f64) -> f64 {
        (ticks / self.ticks_per_second()) * self.sample_rate_hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OnsetDetectionMethod {
    EnergyRise,
    HighFrequencyContent,
    DualBandPercussive,
    EnvelopeSlope,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioTransientConfig {
    pub sample_rate_hz: f64,
    pub bpm: f64,
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub grid: SubdivisionGrid,
    pub bars: u16,
    pub frame_size: usize,
    pub hop_size: usize,
    pub min_inter_onset_ms: f64,
    pub adaptive_multiplier: f64,
    pub noise_floor_db: f64,
    pub lookback_frames: usize,
    pub decay_stop_ratio: f64,
    pub velocity_floor: u8,
    pub velocity_ceiling: u8,
    pub accent_gamma: f64,
    pub timing_clamp_ratio: f64,
    pub method: OnsetDetectionMethod,
    pub start_offset_samples: usize,
}

impl AudioTransientConfig {
    pub fn default_drum_groove(bpm: f64) -> Result<Self, GrooveDnaError> {
        let cfg = Self {
            sample_rate_hz: 48_000.0,
            bpm,
            ppq: 480,
            time_signature: TimeSignature::four_four(),
            grid: SubdivisionGrid::Sixteenth,
            bars: 1,
            frame_size: 512,
            hop_size: 128,
            min_inter_onset_ms: 45.0,
            adaptive_multiplier: 1.6,
            noise_floor_db: -48.0,
            lookback_frames: 6,
            decay_stop_ratio: 0.2,
            velocity_floor: 24,
            velocity_ceiling: 127,
            accent_gamma: 0.85,
            timing_clamp_ratio: 0.45,
            method: OnsetDetectionMethod::DualBandPercussive,
            start_offset_samples: 0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), GrooveDnaError> {
        let _ = TempoSpan::new(self.bpm, self.ppq, self.sample_rate_hz)?;
        let _ = self.time_signature.ticks_per_bar(self.ppq)?;
        let _ = self.grid.steps_per_bar(self.time_signature)?;
        if self.bars == 0 || self.bars > 16 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "模板小节数必须在 1 到 16 之间，当前为 {}",
                self.bars
            )));
        }
        if self.frame_size < 16 || self.frame_size > 16_384 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "分析帧长必须在 16 到 16384 之间，当前为 {}",
                self.frame_size
            )));
        }
        if self.hop_size == 0 || self.hop_size > self.frame_size {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "帧移必须大于 0 且不超过帧长 {}，当前为 {}",
                self.frame_size, self.hop_size
            )));
        }
        validate_finite_range(self.min_inter_onset_ms, 5.0, 2000.0, "最小起音间隔(ms)")?;
        validate_finite_range(self.adaptive_multiplier, 1.0, 12.0, "自适应阈值倍乘")?;
        validate_finite_range(self.noise_floor_db, -120.0, -3.0, "底噪门限(dBFS)")?;
        if self.lookback_frames == 0 || self.lookback_frames > 128 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "回看帧数必须在 1 到 128 之间，当前为 {}",
                self.lookback_frames
            )));
        }
        validate_finite_range(self.decay_stop_ratio, 0.01, 0.95, "衰减截止比例")?;
        if self.velocity_floor == 0
            || self.velocity_floor > self.velocity_ceiling
            || self.velocity_ceiling > 127
        {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "力度上下界无效：floor={} ceiling={}",
                self.velocity_floor, self.velocity_ceiling
            )));
        }
        validate_finite_range(self.accent_gamma, 0.2, 4.0, "重音映射伽马")?;
        validate_finite_range(self.timing_clamp_ratio, 0.05, 0.49, "微时差钳位比例")?;
        Ok(())
    }

    pub fn total_steps(&self) -> Result<u16, GrooveDnaError> {
        let per_bar = self.grid.steps_per_bar(self.time_signature)?;
        per_bar
            .checked_mul(self.bars)
            .ok_or_else(|| GrooveDnaError::InvalidConfig("总步数溢出".to_string()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetectedTransient {
    pub frame_index: usize,
    pub sample_offset: f64,
    pub time_ms: f64,
    pub tick_position: f64,
    pub strength_raw: f64,
    pub strength_normalized: f64,
    pub peak_db: f64,
    pub estimated_duration_ms: f64,
    pub estimated_velocity: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioAnalysisReport {
    pub total_samples: usize,
    pub analyzed_frames: usize,
    pub peak_amplitude: f64,
    pub noise_floor_linear: f64,
    pub transients: Vec<DetectedTransient>,
    pub method: OnsetDetectionMethod,
}

pub struct AudioTransientExtractor;

impl AudioTransientExtractor {
    pub fn detect_transients(
        samples: &[f32],
        cfg: &AudioTransientConfig,
    ) -> Result<AudioAnalysisReport, GrooveDnaError> {
        cfg.validate()?;
        if samples.is_empty() {
            return Err(GrooveDnaError::EmptySource(
                "音频采样缓冲区为空".to_string(),
            ));
        }
        if cfg.start_offset_samples >= samples.len() {
            return Err(GrooveDnaError::InvalidAudioSignal(
                "起始采样偏移超出音频长度".to_string(),
            ));
        }
        let slice = &samples[cfg.start_offset_samples..];
        if slice.len() < cfg.frame_size {
            return Err(GrooveDnaError::InvalidAudioSignal(format!(
                "音频长度 {} 小于分析帧长 {}",
                slice.len(),
                cfg.frame_size
            )));
        }

        let mut peak_amp = 0.0_f64;
        for &s in slice {
            let v = f64::from(s);
            if !v.is_finite() {
                return Err(GrooveDnaError::InvalidAudioSignal(
                    "音频信号包含 NaN 或无穷大样本".to_string(),
                ));
            }
            let av = v.abs();
            if av > peak_amp {
                peak_amp = av;
            }
        }

        let noise_floor_linear = 10.0_f64.powf(cfg.noise_floor_db / 20.0);
        let frame_count = (slice.len() - cfg.frame_size) / cfg.hop_size + 1;
        let mut rms_env = Vec::with_capacity(frame_count);
        let mut hf_env = Vec::with_capacity(frame_count);
        let mut peak_env = Vec::with_capacity(frame_count);

        for frame_idx in 0..frame_count {
            let start = frame_idx * cfg.hop_size;
            let frame = &slice[start..start + cfg.frame_size];
            let mut sum_sq = 0.0_f64;
            let mut hf_sq = 0.0_f64;
            let mut frame_pk = 0.0_f64;
            let mut prev = f64::from(frame[0]);
            for (idx, &raw) in frame.iter().enumerate() {
                let x = f64::from(raw);
                sum_sq += x * x;
                let ax = x.abs();
                if ax > frame_pk {
                    frame_pk = ax;
                }
                if idx > 0 {
                    let d = x - prev;
                    hf_sq += d * d;
                }
                prev = x;
            }
            let rms = (sum_sq / frame.len() as f64).sqrt();
            let hf_rms = (hf_sq / (frame.len().saturating_sub(1).max(1)) as f64).sqrt();
            rms_env.push(rms);
            hf_env.push(hf_rms);
            peak_env.push(frame_pk);
        }

        let mut novelty = vec![0.0_f64; frame_count];
        for i in 1..frame_count {
            let e_rise = (rms_env[i] - rms_env[i - 1]).max(0.0);
            let h_rise = (hf_env[i] - hf_env[i - 1]).max(0.0);
            let p_rise = (peak_env[i] - peak_env[i - 1]).max(0.0);
            let val = match cfg.method {
                OnsetDetectionMethod::EnergyRise => e_rise,
                OnsetDetectionMethod::HighFrequencyContent => hf_env[i] * h_rise.sqrt(),
                OnsetDetectionMethod::DualBandPercussive => e_rise * 0.65 + h_rise * 0.35,
                OnsetDetectionMethod::EnvelopeSlope => p_rise * 0.55 + e_rise * 0.45,
            };
            novelty[i] = val;
        }

        let min_gap_frames = ((cfg.min_inter_onset_ms / 1000.0) * cfg.sample_rate_hz
            / cfg.hop_size as f64)
            .ceil() as usize;
        let min_gap = min_gap_frames.max(1);
        let tempo = TempoSpan::new(cfg.bpm, cfg.ppq, cfg.sample_rate_hz)?;

        let mut raw_peaks: Vec<(usize, f64, f64)> = Vec::new();
        let mut last_idx: Option<usize> = None;

        for i in 1..frame_count.saturating_sub(1) {
            let cur = novelty[i];
            if cur <= 0.0 || peak_env[i] < noise_floor_linear {
                continue;
            }
            if cur < novelty[i - 1] || cur <= novelty[i + 1] {
                continue;
            }
            let win_start = i.saturating_sub(cfg.lookback_frames);
            let win_end = (i + cfg.lookback_frames + 1).min(frame_count);
            let mut local_vals: Vec<f64> = Vec::with_capacity(win_end - win_start);
            for (idx, &v) in novelty[win_start..win_end].iter().enumerate() {
                if win_start + idx != i {
                    local_vals.push(v);
                }
            }
            let local_med = compute_median(&mut local_vals);
            let thresh = (local_med * cfg.adaptive_multiplier).max(noise_floor_linear * 0.25);
            if cur < thresh {
                continue;
            }

            if let Some(prev_i) = last_idx
                && i.saturating_sub(prev_i) < min_gap
            {
                if let Some(last_entry) = raw_peaks.last_mut()
                    && cur > last_entry.2
                {
                    let refined =
                        Self::refine_parabolic_frame(i, novelty[i - 1], cur, novelty[i + 1]);
                    *last_entry = (i, refined, cur);
                    last_idx = Some(i);
                }
                continue;
            }

            let refined = Self::refine_parabolic_frame(i, novelty[i - 1], cur, novelty[i + 1]);
            raw_peaks.push((i, refined, cur));
            last_idx = Some(i);
        }

        if raw_peaks.is_empty() {
            return Ok(AudioAnalysisReport {
                total_samples: slice.len(),
                analyzed_frames: frame_count,
                peak_amplitude: peak_amp,
                noise_floor_linear,
                transients: Vec::new(),
                method: cfg.method,
            });
        }

        let mut max_strength = 0.0_f64;
        for &(_, _, s) in &raw_peaks {
            if s > max_strength {
                max_strength = s;
            }
        }
        let inv_max = if max_strength > 1.0e-12 {
            1.0 / max_strength
        } else {
            1.0
        };

        let mut transients = Vec::with_capacity(raw_peaks.len());
        for (pos, &(frame_idx, refined_frame, raw_strength)) in raw_peaks.iter().enumerate() {
            let next_frame = raw_peaks.get(pos + 1).map_or(frame_count, |entry| entry.0);
            let dur_ms =
                Self::estimate_decay_ms(&rms_env, frame_idx, next_frame, cfg.decay_stop_ratio, cfg);
            let sample_pos = (refined_frame * cfg.hop_size as f64).max(0.0);
            let time_ms = (sample_pos / cfg.sample_rate_hz) * 1000.0;
            let tick_pos = tempo.samples_to_ticks(sample_pos);
            let norm = clamp_unit(raw_strength * inv_max);
            let curved = norm.powf(cfg.accent_gamma);
            let vel_span = f64::from(cfg.velocity_ceiling - cfg.velocity_floor);
            let est_vel = (f64::from(cfg.velocity_floor) + curved * vel_span)
                .round()
                .clamp(
                    f64::from(cfg.velocity_floor),
                    f64::from(cfg.velocity_ceiling),
                ) as u8;
            transients.push(DetectedTransient {
                frame_index: frame_idx,
                sample_offset: sample_pos,
                time_ms,
                tick_position: tick_pos,
                strength_raw: raw_strength,
                strength_normalized: norm,
                peak_db: linear_to_db(peak_env[frame_idx]),
                estimated_duration_ms: dur_ms,
                estimated_velocity: est_vel,
            });
        }

        Ok(AudioAnalysisReport {
            total_samples: slice.len(),
            analyzed_frames: frame_count,
            peak_amplitude: peak_amp,
            noise_floor_linear,
            transients,
            method: cfg.method,
        })
    }

    pub fn extract_template(
        template_id: &str,
        name: &str,
        samples: &[f32],
        cfg: &AudioTransientConfig,
    ) -> Result<GrooveDnaTemplate, GrooveDnaError> {
        validate_non_empty_id(template_id, "模板标识")?;
        validate_non_empty_id(name, "模板名称")?;
        let report = Self::detect_transients(samples, cfg)?;
        if report.transients.is_empty() {
            return Err(GrooveDnaError::EmptySource(
                "未从音频信号中检测到有效瞬态起音".to_string(),
            ));
        }

        let steps_per_bar = cfg.grid.steps_per_bar(cfg.time_signature)?;
        let total_steps = cfg.total_steps()?;
        let bar_ticks = cfg.time_signature.ticks_per_bar(cfg.ppq)? as f64;
        let step_ticks = bar_ticks / f64::from(steps_per_bar);
        let cycle_ticks = bar_ticks * f64::from(cfg.bars);
        let tempo = TempoSpan::new(cfg.bpm, cfg.ppq, cfg.sample_rate_hz)?;

        let mut buckets: BTreeMap<u16, Vec<(f64, f64, f64)>> = BTreeMap::new();
        for tr in &report.transients {
            let wrapped = tr.tick_position.rem_euclid(cycle_ticks);
            let float_step = wrapped / step_ticks;
            let nearest = (float_step.round() as u32) % u32::from(total_steps);
            let nominal = f64::from(nearest) * step_ticks;
            let mut offset_ticks = wrapped - nominal;
            if offset_ticks > cycle_ticks * 0.5 {
                offset_ticks -= cycle_ticks;
            } else if offset_ticks < -cycle_ticks * 0.5 {
                offset_ticks += cycle_ticks;
            }
            let offset_ratio = clamp_range(
                offset_ticks / step_ticks,
                -cfg.timing_clamp_ratio,
                cfg.timing_clamp_ratio,
            );
            let dur_ticks = tempo.ms_to_ticks(tr.estimated_duration_ms);
            let dur_factor = clamp_range(dur_ticks / step_ticks, 0.1, 2.0);
            buckets.entry(nearest as u16).or_default().push((
                offset_ratio,
                tr.strength_normalized,
                dur_factor,
            ));
        }

        let mut slots = BTreeMap::new();
        for (slot_idx, entries) in buckets {
            let count = entries.len() as u32;
            let mut weight_sum = 0.0_f64;
            let mut t_sum = 0.0_f64;
            let mut v_max = 0.0_f64;
            let mut v_sum = 0.0_f64;
            let mut d_sum = 0.0_f64;
            for &(t, v, d) in &entries {
                let w = v.max(0.05);
                weight_sum += w;
                t_sum += t * w;
                v_sum += v;
                d_sum += d * w;
                if v > v_max {
                    v_max = v;
                }
            }
            let avg_t = if weight_sum > 0.0 {
                t_sum / weight_sum
            } else {
                0.0
            };
            let avg_d = if weight_sum > 0.0 {
                d_sum / weight_sum
            } else {
                1.0
            };
            let avg_v = v_sum / f64::from(count);
            let mut var_t = 0.0_f64;
            for &(t, _, _) in &entries {
                let diff = t - avg_t;
                var_t += diff * diff;
            }
            let spread = (var_t / f64::from(count)).sqrt();
            let accent = clamp_unit(v_max * 0.65 + avg_v * 0.35);
            let conf = clamp_unit(1.0 - spread * 2.0).max(0.25);

            slots.insert(
                slot_idx,
                GrooveDnaSlot {
                    slot_index: slot_idx,
                    nominal_position: f64::from(slot_idx) / f64::from(total_steps),
                    timing_offset_ratio: clamp_range(
                        avg_t,
                        -cfg.timing_clamp_ratio,
                        cfg.timing_clamp_ratio,
                    ),
                    timing_offset_ticks_at_ref: avg_t * step_ticks,
                    velocity_accent: accent,
                    duration_factor: clamp_range(avg_d, 0.1, 2.0),
                    confidence: conf,
                    hit_count: count,
                    source_spread_ratio: spread,
                },
            );
        }

        let mut tpl = GrooveDnaTemplate {
            template_id: template_id.to_string(),
            name: name.to_string(),
            source_kind: GrooveDnaSourceKind::AudioTransient,
            time_signature: cfg.time_signature,
            grid: cfg.grid,
            bars: cfg.bars,
            reference_ppq: cfg.ppq,
            reference_bpm: cfg.bpm,
            steps_per_bar,
            total_steps,
            slots,
            metrics: GrooveDnaMetrics::empty(),
            fingerprint_fnv64: 0,
        };
        tpl.recompute_metrics_and_fingerprint();
        tpl.validate()?;
        Ok(tpl)
    }

    fn refine_parabolic_frame(index: usize, prev: f64, cur: f64, next: f64) -> f64 {
        let denom = prev - 2.0 * cur + next;
        if denom.abs() < 1.0e-12 {
            return index as f64;
        }
        let delta = clamp_range(0.5 * (prev - next) / denom, -0.5, 0.5);
        index as f64 + delta
    }

    fn estimate_decay_ms(
        rms_env: &[f64],
        start_frame: usize,
        limit_frame: usize,
        stop_ratio: f64,
        cfg: &AudioTransientConfig,
    ) -> f64 {
        let peak_window_end = (start_frame + 3).min(limit_frame).min(rms_env.len());
        let mut local_peak = rms_env[start_frame];
        for &v in &rms_env[start_frame..peak_window_end] {
            if v > local_peak {
                local_peak = v;
            }
        }
        let threshold = (local_peak * stop_ratio).max(1.0e-6);
        let mut end_frame = limit_frame.min(rms_env.len());
        for (offset, &v) in rms_env[peak_window_end..limit_frame.min(rms_env.len())]
            .iter()
            .enumerate()
        {
            if v <= threshold {
                end_frame = peak_window_end + offset;
                break;
            }
        }
        let frames = end_frame.saturating_sub(start_frame).max(1);
        let samples = (frames * cfg.hop_size) as f64;
        (samples / cfg.sample_rate_hz) * 1000.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub release_velocity: u8,
    pub locked: bool,
    pub muted: bool,
}

impl MidiNoteEvent {
    pub fn new(
        note_id: u64,
        pitch: u8,
        channel: u8,
        start_tick: u64,
        duration_ticks: u64,
        velocity: u8,
    ) -> Result<Self, GrooveDnaError> {
        let note = Self {
            note_id,
            pitch,
            channel,
            start_tick,
            duration_ticks,
            velocity,
            release_velocity: 64,
            locked: false,
            muted: false,
        };
        note.validate()?;
        Ok(note)
    }

    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn validate(&self) -> Result<(), GrooveDnaError> {
        if self.pitch > 127 {
            return Err(GrooveDnaError::InvalidMidiNote(format!(
                "音高超出 0..=127 范围：{}",
                self.pitch
            )));
        }
        if self.channel > 15 {
            return Err(GrooveDnaError::InvalidMidiNote(format!(
                "MIDI 通道超出 0..=15 范围：{}",
                self.channel
            )));
        }
        if self.duration_ticks == 0 {
            return Err(GrooveDnaError::InvalidMidiNote(format!(
                "音符 {} 时值必须大于 0 tick",
                self.note_id
            )));
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(GrooveDnaError::InvalidMidiNote(format!(
                "音符 {} 力度必须在 1..=127 范围内，当前为 {}",
                self.note_id, self.velocity
            )));
        }
        if self.release_velocity > 127 {
            return Err(GrooveDnaError::InvalidMidiNote(format!(
                "音符 {} 离键力度超出 0..=127 范围：{}",
                self.note_id, self.release_velocity
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiClipDescriptor {
    pub clip_id: String,
    pub name: String,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub notes: Vec<MidiNoteEvent>,
}

impl MidiClipDescriptor {
    pub fn validate(&self) -> Result<(), GrooveDnaError> {
        validate_non_empty_id(&self.clip_id, "片段标识")?;
        validate_non_empty_id(&self.name, "片段名称")?;
        if self.length_ticks == 0 {
            return Err(GrooveDnaError::InvalidConfig(
                "MIDI 片段长度必须大于 0".to_string(),
            ));
        }
        let mut seen = BTreeSet::new();
        for note in &self.notes {
            note.validate()?;
            if !seen.insert(note.note_id) {
                return Err(GrooveDnaError::InvalidMidiNote(format!(
                    "片段 {} 存在重复音符编号 {}",
                    self.clip_id, note.note_id
                )));
            }
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_update_str(h, &self.clip_id);
        h = fnv1a_update_u64(h, self.start_tick);
        h = fnv1a_update_u64(h, self.length_ticks);
        let mut sorted: Vec<&MidiNoteEvent> = self.notes.iter().collect();
        sorted.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));
        h = fnv1a_update_u64(h, sorted.len() as u64);
        for n in sorted {
            h = fnv1a_update_u64(h, n.note_id);
            h = fnv1a_update_u64(h, u64::from(n.pitch));
            h = fnv1a_update_u64(h, u64::from(n.channel));
            h = fnv1a_update_u64(h, n.start_tick);
            h = fnv1a_update_u64(h, n.duration_ticks);
            h = fnv1a_update_u64(h, u64::from(n.velocity));
            h = fnv1a_update_u64(h, u64::from(n.locked));
            h = fnv1a_update_u64(h, u64::from(n.muted));
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotAggregationMode {
    StrongestVelocity,
    WeightedAverage,
    Median,
    EarliestOnset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentNormalizationMode {
    PeakToOne,
    MeanToHalf,
    RmsNormalized,
    RawUnit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiExtractionPolicy {
    pub ppq: u32,
    pub reference_bpm: f64,
    pub time_signature: TimeSignature,
    pub grid: SubdivisionGrid,
    pub bars: u16,
    pub min_velocity: u8,
    pub ignore_muted: bool,
    pub pitch_filter_min: u8,
    pub pitch_filter_max: u8,
    pub channel_filter: Option<u8>,
    pub aggregation: SlotAggregationMode,
    pub accent_normalization: AccentNormalizationMode,
    pub timing_clamp_ratio: f64,
    pub max_duration_factor: f64,
}

impl MidiExtractionPolicy {
    pub fn default_sixteenth(ppq: u32, bpm: f64) -> Result<Self, GrooveDnaError> {
        let policy = Self {
            ppq,
            reference_bpm: bpm,
            time_signature: TimeSignature::four_four(),
            grid: SubdivisionGrid::Sixteenth,
            bars: 1,
            min_velocity: 1,
            ignore_muted: true,
            pitch_filter_min: 0,
            pitch_filter_max: 127,
            channel_filter: None,
            aggregation: SlotAggregationMode::WeightedAverage,
            accent_normalization: AccentNormalizationMode::PeakToOne,
            timing_clamp_ratio: 0.45,
            max_duration_factor: 2.0,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), GrooveDnaError> {
        let _ = TempoSpan::new(self.reference_bpm, self.ppq, 48_000.0)?;
        let _ = self.time_signature.ticks_per_bar(self.ppq)?;
        let _ = self.grid.steps_per_bar(self.time_signature)?;
        if self.bars == 0 || self.bars > 16 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "模板小节数必须在 1 到 16 之间，当前为 {}",
                self.bars
            )));
        }
        if self.min_velocity == 0 || self.min_velocity > 127 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "最小抽取力度必须在 1..=127 之间，当前为 {}",
                self.min_velocity
            )));
        }
        if self.pitch_filter_min > self.pitch_filter_max || self.pitch_filter_max > 127 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "音高过滤范围无效：{}..={}",
                self.pitch_filter_min, self.pitch_filter_max
            )));
        }
        if let Some(ch) = self.channel_filter
            && ch > 15
        {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "通道过滤值超出 0..=15 范围：{}",
                ch
            )));
        }
        validate_finite_range(self.timing_clamp_ratio, 0.05, 0.49, "微时差钳位比例")?;
        validate_finite_range(self.max_duration_factor, 0.25, 4.0, "最大时值系数")?;
        Ok(())
    }
}

pub struct MidiGrooveExtractor;

impl MidiGrooveExtractor {
    pub fn extract_template(
        template_id: &str,
        name: &str,
        clip: &MidiClipDescriptor,
        policy: &MidiExtractionPolicy,
    ) -> Result<GrooveDnaTemplate, GrooveDnaError> {
        validate_non_empty_id(template_id, "模板标识")?;
        validate_non_empty_id(name, "模板名称")?;
        clip.validate()?;
        policy.validate()?;

        let steps_per_bar = policy.grid.steps_per_bar(policy.time_signature)?;
        let total_steps = steps_per_bar
            .checked_mul(policy.bars)
            .ok_or_else(|| GrooveDnaError::InvalidConfig("总步数溢出".to_string()))?;
        let bar_ticks = policy.time_signature.ticks_per_bar(policy.ppq)? as f64;
        let step_ticks = bar_ticks / f64::from(steps_per_bar);
        let cycle_ticks = bar_ticks * f64::from(policy.bars);

        let mut buckets: BTreeMap<u16, Vec<(f64, f64, f64)>> = BTreeMap::new();
        for note in &clip.notes {
            if policy.ignore_muted && note.muted {
                continue;
            }
            if note.velocity < policy.min_velocity {
                continue;
            }
            if note.pitch < policy.pitch_filter_min || note.pitch > policy.pitch_filter_max {
                continue;
            }
            if let Some(ch) = policy.channel_filter
                && note.channel != ch
            {
                continue;
            }
            let rel_tick = note.start_tick.saturating_sub(clip.start_tick) as f64;
            let wrapped = rel_tick.rem_euclid(cycle_ticks);
            let float_step = wrapped / step_ticks;
            let nearest = (float_step.round() as u32) % u32::from(total_steps);
            let nominal = f64::from(nearest) * step_ticks;
            let mut delta_ticks = wrapped - nominal;
            if delta_ticks > cycle_ticks * 0.5 {
                delta_ticks -= cycle_ticks;
            } else if delta_ticks < -cycle_ticks * 0.5 {
                delta_ticks += cycle_ticks;
            }
            let timing_ratio = clamp_range(
                delta_ticks / step_ticks,
                -policy.timing_clamp_ratio,
                policy.timing_clamp_ratio,
            );
            let vel_unit = f64::from(note.velocity) / 127.0;
            let dur_factor = clamp_range(
                note.duration_ticks as f64 / step_ticks,
                0.1,
                policy.max_duration_factor,
            );
            buckets
                .entry(nearest as u16)
                .or_default()
                .push((timing_ratio, vel_unit, dur_factor));
        }

        if buckets.is_empty() {
            return Err(GrooveDnaError::EmptySource(
                "过滤后没有可用于提取律动的 MIDI 音符".to_string(),
            ));
        }

        let mut raw_slots: Vec<(u16, f64, f64, f64, u32, f64)> = Vec::with_capacity(buckets.len());
        for (slot_idx, entries) in buckets {
            let count = entries.len() as u32;
            let (timing, vel, dur) = match policy.aggregation {
                SlotAggregationMode::StrongestVelocity => {
                    let mut best = entries[0];
                    for &e in &entries[1..] {
                        if e.1 > best.1 {
                            best = e;
                        }
                    }
                    best
                }
                SlotAggregationMode::EarliestOnset => {
                    let mut best = entries[0];
                    for &e in &entries[1..] {
                        if e.0 < best.0 {
                            best = e;
                        }
                    }
                    best
                }
                SlotAggregationMode::Median => {
                    let mut ts: Vec<f64> = entries.iter().map(|e| e.0).collect();
                    let mut vs: Vec<f64> = entries.iter().map(|e| e.1).collect();
                    let mut ds: Vec<f64> = entries.iter().map(|e| e.2).collect();
                    (
                        compute_median(&mut ts),
                        compute_median(&mut vs),
                        compute_median(&mut ds),
                    )
                }
                SlotAggregationMode::WeightedAverage => {
                    let mut w_sum = 0.0_f64;
                    let mut t_sum = 0.0_f64;
                    let mut v_sum = 0.0_f64;
                    let mut d_sum = 0.0_f64;
                    for &(t, v, d) in &entries {
                        let w = v.max(0.05);
                        w_sum += w;
                        t_sum += t * w;
                        v_sum += v;
                        d_sum += d * w;
                    }
                    (t_sum / w_sum, v_sum / f64::from(count), d_sum / w_sum)
                }
            };
            let mut var_t = 0.0_f64;
            for &(t, _, _) in &entries {
                let d = t - timing;
                var_t += d * d;
            }
            let spread = (var_t / f64::from(count)).sqrt();
            raw_slots.push((slot_idx, timing, vel, dur, count, spread));
        }

        let norm_scale = match policy.accent_normalization {
            AccentNormalizationMode::RawUnit => 1.0,
            AccentNormalizationMode::PeakToOne => {
                let mut pk = 0.0_f64;
                for &(_, _, v, _, _, _) in &raw_slots {
                    if v > pk {
                        pk = v;
                    }
                }
                if pk > 1.0e-9 { 1.0 / pk } else { 1.0 }
            }
            AccentNormalizationMode::MeanToHalf => {
                let sum: f64 = raw_slots.iter().map(|s| s.2).sum();
                let mean = sum / raw_slots.len() as f64;
                if mean > 1.0e-9 { 0.5 / mean } else { 1.0 }
            }
            AccentNormalizationMode::RmsNormalized => {
                let sum_sq: f64 = raw_slots.iter().map(|s| s.2 * s.2).sum();
                let rms = (sum_sq / raw_slots.len() as f64).sqrt();
                if rms > 1.0e-9 {
                    0.707_106_78 / rms
                } else {
                    1.0
                }
            }
        };

        let mut slots = BTreeMap::new();
        for (slot_idx, timing, vel, dur, count, spread) in raw_slots {
            let conf = clamp_unit(1.0 - spread * 1.8).max(0.2);
            let clamped_t = clamp_range(
                timing,
                -policy.timing_clamp_ratio,
                policy.timing_clamp_ratio,
            );
            slots.insert(
                slot_idx,
                GrooveDnaSlot {
                    slot_index: slot_idx,
                    nominal_position: f64::from(slot_idx) / f64::from(total_steps),
                    timing_offset_ratio: clamped_t,
                    timing_offset_ticks_at_ref: clamped_t * step_ticks,
                    velocity_accent: clamp_unit(vel * norm_scale),
                    duration_factor: clamp_range(dur, 0.1, policy.max_duration_factor),
                    confidence: conf,
                    hit_count: count,
                    source_spread_ratio: spread,
                },
            );
        }

        let mut tpl = GrooveDnaTemplate {
            template_id: template_id.to_string(),
            name: name.to_string(),
            source_kind: GrooveDnaSourceKind::MidiClip,
            time_signature: policy.time_signature,
            grid: policy.grid,
            bars: policy.bars,
            reference_ppq: policy.ppq,
            reference_bpm: policy.reference_bpm,
            steps_per_bar,
            total_steps,
            slots,
            metrics: GrooveDnaMetrics::empty(),
            fingerprint_fnv64: 0,
        };
        tpl.recompute_metrics_and_fingerprint();
        tpl.validate()?;
        Ok(tpl)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GrooveDnaSourceKind {
    AudioTransient,
    MidiClip,
    HybridMerged,
    SyntheticSwing,
}

impl GrooveDnaSourceKind {
    fn code(&self) -> u64 {
        match self {
            Self::AudioTransient => 1,
            Self::MidiClip => 2,
            Self::HybridMerged => 3,
            Self::SyntheticSwing => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveDnaSlot {
    pub slot_index: u16,
    pub nominal_position: f64,
    pub timing_offset_ratio: f64,
    pub timing_offset_ticks_at_ref: f64,
    pub velocity_accent: f64,
    pub duration_factor: f64,
    pub confidence: f64,
    pub hit_count: u32,
    pub source_spread_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveDnaMetrics {
    pub swing_percent: f64,
    pub mean_abs_timing_ratio: f64,
    pub max_abs_timing_ratio: f64,
    pub accent_contrast: f64,
    pub accent_energy_rms: f64,
    pub mean_duration_factor: f64,
    pub active_slot_density: f64,
    pub overall_confidence: f64,
}

impl GrooveDnaMetrics {
    fn empty() -> Self {
        Self {
            swing_percent: 50.0,
            mean_abs_timing_ratio: 0.0,
            max_abs_timing_ratio: 0.0,
            accent_contrast: 0.0,
            accent_energy_rms: 0.0,
            mean_duration_factor: 1.0,
            active_slot_density: 0.0,
            overall_confidence: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveSimilarityReport {
    pub timing_similarity: f64,
    pub velocity_similarity: f64,
    pub duration_similarity: f64,
    pub combined_similarity: f64,
    pub slot_overlap_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveDnaTemplate {
    pub template_id: String,
    pub name: String,
    pub source_kind: GrooveDnaSourceKind,
    pub time_signature: TimeSignature,
    pub grid: SubdivisionGrid,
    pub bars: u16,
    pub reference_ppq: u32,
    pub reference_bpm: f64,
    pub steps_per_bar: u16,
    pub total_steps: u16,
    pub slots: BTreeMap<u16, GrooveDnaSlot>,
    pub metrics: GrooveDnaMetrics,
    pub fingerprint_fnv64: u64,
}

impl GrooveDnaTemplate {
    pub fn swing_preset(
        template_id: &str,
        name: &str,
        time_signature: TimeSignature,
        grid: SubdivisionGrid,
        swing_percent: f64,
        accent_depth: f64,
        duration_factor: f64,
    ) -> Result<Self, GrooveDnaError> {
        validate_non_empty_id(template_id, "模板标识")?;
        validate_non_empty_id(name, "模板名称")?;
        validate_finite_range(swing_percent, 30.0, 75.0, "摇摆百分比")?;
        validate_finite_range(accent_depth, 0.0, 0.8, "重音深度")?;
        validate_finite_range(duration_factor, 0.2, 1.8, "时值系数")?;

        let ppq = 480_u32;
        let steps_per_bar = grid.steps_per_bar(time_signature)?;
        let step_ticks = grid.ticks_per_step(time_signature, ppq)?;
        let offbeat_ratio = clamp_range((swing_percent - 50.0) / 50.0, -0.45, 0.45);

        let mut slots = BTreeMap::new();
        for idx in 0..steps_per_bar {
            let is_odd = idx % 2 == 1;
            let is_downbeat = idx % 4 == 0;
            let offset_ratio = if is_odd { offbeat_ratio } else { 0.0 };
            let accent = if is_downbeat {
                clamp_unit(0.75 + accent_depth * 0.25)
            } else if is_odd {
                clamp_unit(0.75 - accent_depth * 0.65)
            } else {
                clamp_unit(0.75 - accent_depth * 0.2)
            };
            slots.insert(
                idx,
                GrooveDnaSlot {
                    slot_index: idx,
                    nominal_position: f64::from(idx) / f64::from(steps_per_bar),
                    timing_offset_ratio: offset_ratio,
                    timing_offset_ticks_at_ref: offset_ratio * step_ticks,
                    velocity_accent: accent,
                    duration_factor,
                    confidence: 1.0,
                    hit_count: 1,
                    source_spread_ratio: 0.0,
                },
            );
        }

        let mut tpl = Self {
            template_id: template_id.to_string(),
            name: name.to_string(),
            source_kind: GrooveDnaSourceKind::SyntheticSwing,
            time_signature,
            grid,
            bars: 1,
            reference_ppq: ppq,
            reference_bpm: 120.0,
            steps_per_bar,
            total_steps: steps_per_bar,
            slots,
            metrics: GrooveDnaMetrics::empty(),
            fingerprint_fnv64: 0,
        };
        tpl.recompute_metrics_and_fingerprint();
        tpl.validate()?;
        Ok(tpl)
    }

    pub fn recompute_metrics_and_fingerprint(&mut self) {
        if self.slots.is_empty() || self.total_steps == 0 {
            self.metrics = GrooveDnaMetrics::empty();
            self.fingerprint_fnv64 = self.compute_fingerprint();
            return;
        }
        let mut abs_t_sum = 0.0_f64;
        let mut max_abs_t = 0.0_f64;
        let mut v_min = 1.0_f64;
        let mut v_max = 0.0_f64;
        let mut v_sq_sum = 0.0_f64;
        let mut d_sum = 0.0_f64;
        let mut c_sum = 0.0_f64;
        let mut odd_t_sum = 0.0_f64;
        let mut odd_count = 0_u32;

        for slot in self.slots.values() {
            let at = slot.timing_offset_ratio.abs();
            abs_t_sum += at;
            if at > max_abs_t {
                max_abs_t = at;
            }
            if slot.velocity_accent < v_min {
                v_min = slot.velocity_accent;
            }
            if slot.velocity_accent > v_max {
                v_max = slot.velocity_accent;
            }
            v_sq_sum += slot.velocity_accent * slot.velocity_accent;
            d_sum += slot.duration_factor;
            c_sum += slot.confidence;
            if slot.slot_index % 2 == 1 {
                odd_t_sum += slot.timing_offset_ratio;
                odd_count += 1;
            }
        }

        let n = self.slots.len() as f64;
        let odd_avg = if odd_count > 0 {
            odd_t_sum / f64::from(odd_count)
        } else {
            0.0
        };
        let swing_percent = clamp_range(50.0 + odd_avg * 50.0, 25.0, 75.0);
        self.metrics = GrooveDnaMetrics {
            swing_percent,
            mean_abs_timing_ratio: abs_t_sum / n,
            max_abs_timing_ratio: max_abs_t,
            accent_contrast: (v_max - v_min).max(0.0),
            accent_energy_rms: (v_sq_sum / n).sqrt(),
            mean_duration_factor: d_sum / n,
            active_slot_density: n / f64::from(self.total_steps),
            overall_confidence: c_sum / n,
        };
        self.fingerprint_fnv64 = self.compute_fingerprint();
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_update_str(h, &self.template_id);
        h = fnv1a_update_u64(h, self.source_kind.code());
        h = fnv1a_update_u64(h, u64::from(self.time_signature.numerator));
        h = fnv1a_update_u64(h, u64::from(self.time_signature.denominator));
        h = fnv1a_update_u64(h, self.grid.tag());
        h = fnv1a_update_u64(h, u64::from(self.bars));
        h = fnv1a_update_u64(h, u64::from(self.reference_ppq));
        h = fnv1a_update_f64(h, self.reference_bpm);
        h = fnv1a_update_u64(h, u64::from(self.total_steps));
        h = fnv1a_update_u64(h, self.slots.len() as u64);
        for (&idx, slot) in &self.slots {
            h = fnv1a_update_u64(h, u64::from(idx));
            h = fnv1a_update_f64(h, slot.timing_offset_ratio);
            h = fnv1a_update_f64(h, slot.velocity_accent);
            h = fnv1a_update_f64(h, slot.duration_factor);
            h = fnv1a_update_f64(h, slot.confidence);
            h = fnv1a_update_u64(h, u64::from(slot.hit_count));
        }
        h
    }

    pub fn validate(&self) -> Result<(), GrooveDnaError> {
        validate_non_empty_id(&self.template_id, "模板标识")?;
        validate_non_empty_id(&self.name, "模板名称")?;
        if self.bars == 0 || self.bars > 16 {
            return Err(GrooveDnaError::InvalidTemplate(format!(
                "模板小节数无效：{}",
                self.bars
            )));
        }
        let expected_per_bar = self.grid.steps_per_bar(self.time_signature)?;
        if self.steps_per_bar != expected_per_bar {
            return Err(GrooveDnaError::InvalidTemplate(format!(
                "每小节步数 {} 与网格定义 {} 不匹配",
                self.steps_per_bar, expected_per_bar
            )));
        }
        let expected_total = expected_per_bar
            .checked_mul(self.bars)
            .ok_or_else(|| GrooveDnaError::InvalidTemplate("总步数溢出".to_string()))?;
        if self.total_steps != expected_total {
            return Err(GrooveDnaError::InvalidTemplate(format!(
                "总步数 {} 与预期 {} 不匹配",
                self.total_steps, expected_total
            )));
        }
        if self.slots.is_empty() {
            return Err(GrooveDnaError::InvalidTemplate(
                "模板不包含任何有效槽位".to_string(),
            ));
        }
        for (&key, slot) in &self.slots {
            if key != slot.slot_index || key >= self.total_steps {
                return Err(GrooveDnaError::InvalidTemplate(format!(
                    "槽位索引 {} 越界或与键 {} 不一致",
                    slot.slot_index, key
                )));
            }
            if !slot.timing_offset_ratio.is_finite() || slot.timing_offset_ratio.abs() > 0.49 {
                return Err(GrooveDnaError::InvalidTemplate(format!(
                    "槽位 {} 微时差比例越界：{}",
                    key, slot.timing_offset_ratio
                )));
            }
            if !slot.velocity_accent.is_finite()
                || slot.velocity_accent < 0.0
                || slot.velocity_accent > 1.5
            {
                return Err(GrooveDnaError::InvalidTemplate(format!(
                    "槽位 {} 力度重音越界：{}",
                    key, slot.velocity_accent
                )));
            }
            if !slot.duration_factor.is_finite()
                || slot.duration_factor < 0.1
                || slot.duration_factor > 4.0
            {
                return Err(GrooveDnaError::InvalidTemplate(format!(
                    "槽位 {} 时值系数越界：{}",
                    key, slot.duration_factor
                )));
            }
            if !slot.confidence.is_finite() || slot.confidence < 0.0 || slot.confidence > 1.0 {
                return Err(GrooveDnaError::InvalidTemplate(format!(
                    "槽位 {} 置信度越界：{}",
                    key, slot.confidence
                )));
            }
        }
        if self.fingerprint_fnv64 != self.compute_fingerprint() {
            return Err(GrooveDnaError::InvalidTemplate(
                "模板指纹与当前槽位内容不一致".to_string(),
            ));
        }
        Ok(())
    }

    pub fn normalize_to_cycle_bars(
        &self,
        target_bars: u16,
        new_id: &str,
        new_name: &str,
    ) -> Result<Self, GrooveDnaError> {
        self.validate()?;
        validate_non_empty_id(new_id, "目标模板标识")?;
        validate_non_empty_id(new_name, "目标模板名称")?;
        if target_bars == 0 || target_bars > 16 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "目标小节数必须在 1 到 16 之间，当前为 {}",
                target_bars
            )));
        }
        let target_total = self
            .steps_per_bar
            .checked_mul(target_bars)
            .ok_or_else(|| GrooveDnaError::InvalidConfig("目标总步数溢出".to_string()))?;
        let step_ticks = self
            .grid
            .ticks_per_step(self.time_signature, self.reference_ppq)?;

        let mut acc: BTreeMap<u16, Vec<&GrooveDnaSlot>> = BTreeMap::new();
        if target_bars >= self.bars {
            for bar_copy in 0..target_bars {
                let src_bar = bar_copy % self.bars;
                for step_in_bar in 0..self.steps_per_bar {
                    let src_idx = src_bar * self.steps_per_bar + step_in_bar;
                    if let Some(slot) = self.slots.get(&src_idx) {
                        let dst_idx = bar_copy * self.steps_per_bar + step_in_bar;
                        acc.entry(dst_idx).or_default().push(slot);
                    }
                }
            }
        } else {
            for slot in self.slots.values() {
                let dst_idx = slot.slot_index % target_total;
                acc.entry(dst_idx).or_default().push(slot);
            }
        }

        let mut slots = BTreeMap::new();
        for (dst_idx, list) in acc {
            let mut w_sum = 0.0_f64;
            let mut t_sum = 0.0_f64;
            let mut v_sum = 0.0_f64;
            let mut d_sum = 0.0_f64;
            let mut c_sum = 0.0_f64;
            let mut hits = 0_u32;
            for s in &list {
                let w = s.confidence.max(0.1) * f64::from(s.hit_count.max(1));
                w_sum += w;
                t_sum += s.timing_offset_ratio * w;
                v_sum += s.velocity_accent * w;
                d_sum += s.duration_factor * w;
                c_sum += s.confidence;
                hits = hits.saturating_add(s.hit_count);
            }
            let avg_t = t_sum / w_sum;
            slots.insert(
                dst_idx,
                GrooveDnaSlot {
                    slot_index: dst_idx,
                    nominal_position: f64::from(dst_idx) / f64::from(target_total),
                    timing_offset_ratio: avg_t,
                    timing_offset_ticks_at_ref: avg_t * step_ticks,
                    velocity_accent: v_sum / w_sum,
                    duration_factor: d_sum / w_sum,
                    confidence: c_sum / list.len() as f64,
                    hit_count: hits,
                    source_spread_ratio: 0.0,
                },
            );
        }

        let mut out = Self {
            template_id: new_id.to_string(),
            name: new_name.to_string(),
            source_kind: self.source_kind,
            time_signature: self.time_signature,
            grid: self.grid,
            bars: target_bars,
            reference_ppq: self.reference_ppq,
            reference_bpm: self.reference_bpm,
            steps_per_bar: self.steps_per_bar,
            total_steps: target_total,
            slots,
            metrics: GrooveDnaMetrics::empty(),
            fingerprint_fnv64: 0,
        };
        out.recompute_metrics_and_fingerprint();
        out.validate()?;
        Ok(out)
    }

    pub fn resample_grid(
        &self,
        target_grid: SubdivisionGrid,
        new_id: &str,
        new_name: &str,
    ) -> Result<Self, GrooveDnaError> {
        self.validate()?;
        validate_non_empty_id(new_id, "目标模板标识")?;
        validate_non_empty_id(new_name, "目标模板名称")?;
        let new_per_bar = target_grid.steps_per_bar(self.time_signature)?;
        let new_total = new_per_bar
            .checked_mul(self.bars)
            .ok_or_else(|| GrooveDnaError::InvalidConfig("重采样总步数溢出".to_string()))?;
        let new_step_ticks = target_grid.ticks_per_step(self.time_signature, self.reference_ppq)?;
        let ratio_scale = f64::from(new_per_bar) / f64::from(self.steps_per_bar);

        let mut buckets: BTreeMap<u16, Vec<(f64, f64, f64, f64, u32)>> = BTreeMap::new();
        for slot in self.slots.values() {
            let norm_pos = f64::from(slot.slot_index) / f64::from(self.total_steps);
            let mapped = (norm_pos * f64::from(new_total)).round() as u32 % u32::from(new_total);
            let scaled_t = clamp_range(slot.timing_offset_ratio * ratio_scale, -0.45, 0.45);
            buckets.entry(mapped as u16).or_default().push((
                scaled_t,
                slot.velocity_accent,
                clamp_range(slot.duration_factor * ratio_scale, 0.1, 4.0),
                slot.confidence,
                slot.hit_count,
            ));
        }

        let mut slots = BTreeMap::new();
        for (dst_idx, entries) in buckets {
            let n = entries.len() as f64;
            let avg_t = entries.iter().map(|e| e.0).sum::<f64>() / n;
            let avg_v = entries.iter().map(|e| e.1).sum::<f64>() / n;
            let avg_d = entries.iter().map(|e| e.2).sum::<f64>() / n;
            let avg_c = entries.iter().map(|e| e.3).sum::<f64>() / n;
            let hits = entries.iter().map(|e| e.4).sum();
            slots.insert(
                dst_idx,
                GrooveDnaSlot {
                    slot_index: dst_idx,
                    nominal_position: f64::from(dst_idx) / f64::from(new_total),
                    timing_offset_ratio: avg_t,
                    timing_offset_ticks_at_ref: avg_t * new_step_ticks,
                    velocity_accent: avg_v,
                    duration_factor: avg_d,
                    confidence: avg_c,
                    hit_count: hits,
                    source_spread_ratio: 0.0,
                },
            );
        }

        let mut out = Self {
            template_id: new_id.to_string(),
            name: new_name.to_string(),
            source_kind: self.source_kind,
            time_signature: self.time_signature,
            grid: target_grid,
            bars: self.bars,
            reference_ppq: self.reference_ppq,
            reference_bpm: self.reference_bpm,
            steps_per_bar: new_per_bar,
            total_steps: new_total,
            slots,
            metrics: GrooveDnaMetrics::empty(),
            fingerprint_fnv64: 0,
        };
        out.recompute_metrics_and_fingerprint();
        out.validate()?;
        Ok(out)
    }

    pub fn blend_with(
        &self,
        other: &Self,
        mix_ratio: f64,
        new_id: &str,
        new_name: &str,
    ) -> Result<Self, GrooveDnaError> {
        self.validate()?;
        other.validate()?;
        validate_finite_range(mix_ratio, 0.0, 1.0, "模板混合比例")?;
        if self.time_signature != other.time_signature || self.grid != other.grid {
            return Err(GrooveDnaError::InvalidTemplate(
                "混合两个模板需要相同的拍号与网格细分".to_string(),
            ));
        }
        let target_bars = {
            let a = u64::from(self.bars);
            let b = u64::from(other.bars);
            let g = gcd_u64(a, b);
            let lcm = (a / g) * b;
            lcm.min(16) as u16
        };
        let lhs = self.normalize_to_cycle_bars(target_bars, new_id, new_name)?;
        let rhs = other.normalize_to_cycle_bars(target_bars, new_id, new_name)?;
        let step_ticks = self
            .grid
            .ticks_per_step(self.time_signature, self.reference_ppq)?;

        let mut all_keys = BTreeSet::new();
        for &k in lhs.slots.keys() {
            all_keys.insert(k);
        }
        for &k in rhs.slots.keys() {
            all_keys.insert(k);
        }
        let inv = 1.0 - mix_ratio;
        let mut slots = BTreeMap::new();
        for k in all_keys {
            let merged = match (lhs.slots.get(&k), rhs.slots.get(&k)) {
                (Some(a), Some(b)) => GrooveDnaSlot {
                    slot_index: k,
                    nominal_position: f64::from(k) / f64::from(lhs.total_steps),
                    timing_offset_ratio: a.timing_offset_ratio * inv
                        + b.timing_offset_ratio * mix_ratio,
                    timing_offset_ticks_at_ref: (a.timing_offset_ratio * inv
                        + b.timing_offset_ratio * mix_ratio)
                        * step_ticks,
                    velocity_accent: a.velocity_accent * inv + b.velocity_accent * mix_ratio,
                    duration_factor: a.duration_factor * inv + b.duration_factor * mix_ratio,
                    confidence: a.confidence * inv + b.confidence * mix_ratio,
                    hit_count: a.hit_count.saturating_add(b.hit_count),
                    source_spread_ratio: a.source_spread_ratio * inv
                        + b.source_spread_ratio * mix_ratio,
                },
                (Some(a), None) => GrooveDnaSlot {
                    slot_index: k,
                    nominal_position: f64::from(k) / f64::from(lhs.total_steps),
                    timing_offset_ratio: a.timing_offset_ratio * inv,
                    timing_offset_ticks_at_ref: a.timing_offset_ratio * inv * step_ticks,
                    velocity_accent: a.velocity_accent,
                    duration_factor: a.duration_factor * inv + 1.0 * mix_ratio,
                    confidence: a.confidence * inv,
                    hit_count: a.hit_count,
                    source_spread_ratio: a.source_spread_ratio,
                },
                (None, Some(b)) => GrooveDnaSlot {
                    slot_index: k,
                    nominal_position: f64::from(k) / f64::from(lhs.total_steps),
                    timing_offset_ratio: b.timing_offset_ratio * mix_ratio,
                    timing_offset_ticks_at_ref: b.timing_offset_ratio * mix_ratio * step_ticks,
                    velocity_accent: b.velocity_accent,
                    duration_factor: 1.0 * inv + b.duration_factor * mix_ratio,
                    confidence: b.confidence * mix_ratio,
                    hit_count: b.hit_count,
                    source_spread_ratio: b.source_spread_ratio,
                },
                (None, None) => continue,
            };
            slots.insert(k, merged);
        }

        let mut out = Self {
            template_id: new_id.to_string(),
            name: new_name.to_string(),
            source_kind: GrooveDnaSourceKind::HybridMerged,
            time_signature: self.time_signature,
            grid: self.grid,
            bars: target_bars,
            reference_ppq: self.reference_ppq,
            reference_bpm: self.reference_bpm,
            steps_per_bar: self.steps_per_bar,
            total_steps: lhs.total_steps,
            slots,
            metrics: GrooveDnaMetrics::empty(),
            fingerprint_fnv64: 0,
        };
        out.recompute_metrics_and_fingerprint();
        out.validate()?;
        Ok(out)
    }

    pub fn invert_timing(&self, new_id: &str, new_name: &str) -> Result<Self, GrooveDnaError> {
        self.validate()?;
        validate_non_empty_id(new_id, "目标模板标识")?;
        validate_non_empty_id(new_name, "目标模板名称")?;
        let mut out = self.clone();
        out.template_id = new_id.to_string();
        out.name = new_name.to_string();
        for slot in out.slots.values_mut() {
            slot.timing_offset_ratio = -slot.timing_offset_ratio;
            slot.timing_offset_ticks_at_ref = -slot.timing_offset_ticks_at_ref;
        }
        out.recompute_metrics_and_fingerprint();
        out.validate()?;
        Ok(out)
    }

    pub fn compute_similarity(
        &self,
        other: &Self,
    ) -> Result<GrooveSimilarityReport, GrooveDnaError> {
        self.validate()?;
        other.validate()?;
        if self.time_signature != other.time_signature || self.grid != other.grid {
            return Err(GrooveDnaError::InvalidTemplate(
                "相似度比对要求拍号与网格细分一致".to_string(),
            ));
        }
        let target_bars = self.bars.max(other.bars);
        let lhs = self.normalize_to_cycle_bars(target_bars, "cmp_a", "比对A")?;
        let rhs = other.normalize_to_cycle_bars(target_bars, "cmp_b", "比对B")?;

        let mut union = BTreeSet::new();
        for &k in lhs.slots.keys() {
            union.insert(k);
        }
        for &k in rhs.slots.keys() {
            union.insert(k);
        }
        if union.is_empty() {
            return Ok(GrooveSimilarityReport {
                timing_similarity: 1.0,
                velocity_similarity: 1.0,
                duration_similarity: 1.0,
                combined_similarity: 1.0,
                slot_overlap_ratio: 1.0,
            });
        }
        let mut common = 0_u32;
        let mut t_err = 0.0_f64;
        let mut v_err = 0.0_f64;
        let mut d_err = 0.0_f64;
        for &k in &union {
            if let (Some(a), Some(b)) = (lhs.slots.get(&k), rhs.slots.get(&k)) {
                common += 1;
                t_err += (a.timing_offset_ratio - b.timing_offset_ratio).abs();
                v_err += (a.velocity_accent - b.velocity_accent).abs();
                d_err += (a.duration_factor - b.duration_factor).abs();
            }
        }
        let overlap = f64::from(common) / union.len() as f64;
        if common == 0 {
            return Ok(GrooveSimilarityReport {
                timing_similarity: 0.0,
                velocity_similarity: 0.0,
                duration_similarity: 0.0,
                combined_similarity: 0.0,
                slot_overlap_ratio: 0.0,
            });
        }
        let c = f64::from(common);
        let t_sim = clamp_unit(1.0 - (t_err / c) / 0.5);
        let v_sim = clamp_unit(1.0 - (v_err / c));
        let d_sim = clamp_unit(1.0 - (d_err / c));
        let combined = t_sim * 0.5 + v_sim * 0.3 + d_sim * 0.2;
        Ok(GrooveSimilarityReport {
            timing_similarity: t_sim,
            velocity_similarity: v_sim,
            duration_similarity: d_sim,
            combined_similarity: combined,
            slot_overlap_ratio: overlap,
        })
    }

    pub fn slot_for_step(&self, step_index: u32, phase_offset: i32) -> Option<&GrooveDnaSlot> {
        let total = i64::from(self.total_steps);
        if total == 0 {
            return None;
        }
        let shifted = (i64::from(step_index) + i64::from(phase_offset)).rem_euclid(total) as u16;
        self.slots.get(&shifted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimingDirectionMode {
    Bidirectional,
    LateOnly,
    EarlyOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VelocityBlendMode {
    MultiplyAccent,
    LerpToAccent,
    DeltaOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DurationBlendMode {
    ScaleNominal,
    ScaleExisting,
    PreserveOrClampLegato,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveBlendWeights {
    pub timing_weight: f64,
    pub velocity_weight: f64,
    pub duration_weight: f64,
    pub quantize_strength: f64,
    pub micro_humanize_ratio: f64,
    pub random_seed: u64,
    pub timing_direction: TimingDirectionMode,
    pub velocity_mode: VelocityBlendMode,
    pub duration_mode: DurationBlendMode,
    pub respect_locked_notes: bool,
    pub skip_muted_notes: bool,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub min_duration_ticks: u64,
    pub max_timing_shift_ticks: Option<u64>,
    pub prevent_negative_start: bool,
    pub prevent_same_pitch_overlap: bool,
    pub pitch_range_min: u8,
    pub pitch_range_max: u8,
    pub slot_phase_offset: i32,
    pub template_confidence_gate: f64,
}

impl GrooveBlendWeights {
    pub fn balanced() -> Self {
        Self {
            timing_weight: 0.75,
            velocity_weight: 0.5,
            duration_weight: 0.35,
            quantize_strength: 0.65,
            micro_humanize_ratio: 0.0,
            random_seed: 2027_0098,
            timing_direction: TimingDirectionMode::Bidirectional,
            velocity_mode: VelocityBlendMode::LerpToAccent,
            duration_mode: DurationBlendMode::ScaleNominal,
            respect_locked_notes: true,
            skip_muted_notes: true,
            min_velocity: 1,
            max_velocity: 127,
            min_duration_ticks: 10,
            max_timing_shift_ticks: None,
            prevent_negative_start: true,
            prevent_same_pitch_overlap: true,
            pitch_range_min: 0,
            pitch_range_max: 127,
            slot_phase_offset: 0,
            template_confidence_gate: 0.0,
        }
    }

    pub fn timing_only(weight: f64) -> Self {
        let mut w = Self::balanced();
        w.timing_weight = clamp_unit(weight);
        w.velocity_weight = 0.0;
        w.duration_weight = 0.0;
        w.quantize_strength = clamp_unit(weight);
        w
    }

    pub fn velocity_only(weight: f64) -> Self {
        let mut w = Self::balanced();
        w.timing_weight = 0.0;
        w.velocity_weight = clamp_unit(weight);
        w.duration_weight = 0.0;
        w.quantize_strength = 0.0;
        w
    }

    pub fn duration_only(weight: f64) -> Self {
        let mut w = Self::balanced();
        w.timing_weight = 0.0;
        w.velocity_weight = 0.0;
        w.duration_weight = clamp_unit(weight);
        w.quantize_strength = 0.0;
        w
    }

    pub fn validate(&self) -> Result<(), GrooveDnaError> {
        for (val, label) in [
            (self.timing_weight, "时序混合权重"),
            (self.velocity_weight, "力度混合权重"),
            (self.duration_weight, "时值混合权重"),
            (self.quantize_strength, "网格量化强度"),
            (self.template_confidence_gate, "槽位置信度门限"),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(GrooveDnaError::InvalidBlendWeights(format!(
                    "{} 必须在 [0.0, 1.0] 范围内，当前为 {}",
                    label, val
                )));
            }
        }
        if !self.micro_humanize_ratio.is_finite()
            || !(0.0..=0.25).contains(&self.micro_humanize_ratio)
        {
            return Err(GrooveDnaError::InvalidBlendWeights(format!(
                "微人性化抖动比例必须在 [0.0, 0.25] 范围内，当前为 {}",
                self.micro_humanize_ratio
            )));
        }
        if self.min_velocity == 0
            || self.min_velocity > self.max_velocity
            || self.max_velocity > 127
        {
            return Err(GrooveDnaError::InvalidBlendWeights(format!(
                "力度限制区间无效：{}..={}",
                self.min_velocity, self.max_velocity
            )));
        }
        if self.min_duration_ticks == 0 {
            return Err(GrooveDnaError::InvalidBlendWeights(
                "最小时值必须大于 0 tick".to_string(),
            ));
        }
        if self.pitch_range_min > self.pitch_range_max || self.pitch_range_max > 127 {
            return Err(GrooveDnaError::InvalidBlendWeights(format!(
                "音高应用区间无效：{}..={}",
                self.pitch_range_min, self.pitch_range_max
            )));
        }
        Ok(())
    }

    pub fn is_noop(&self) -> bool {
        self.timing_weight == 0.0
            && self.velocity_weight == 0.0
            && self.duration_weight == 0.0
            && self.quantize_strength == 0.0
            && self.micro_humanize_ratio == 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteSkipReason {
    Locked,
    Muted,
    OutOfPitchRange,
    LowSlotConfidence,
    MissingSlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedNoteDelta {
    pub note_id: u64,
    pub slot_index: u16,
    pub original_start_tick: u64,
    pub new_start_tick: u64,
    pub timing_delta_ticks: i64,
    pub original_velocity: u8,
    pub new_velocity: u8,
    pub velocity_delta: i16,
    pub original_duration_ticks: u64,
    pub new_duration_ticks: u64,
    pub duration_delta_ticks: i64,
    pub skipped_reason: Option<NoteSkipReason>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroovePreviewResult {
    pub clip_id: String,
    pub template_id: String,
    pub template_fingerprint: u64,
    pub weights: GrooveBlendWeights,
    pub notes: Vec<MidiNoteEvent>,
    pub deltas: Vec<AppliedNoteDelta>,
    pub applied_count: usize,
    pub skipped_count: usize,
    pub overlap_trimmed_count: usize,
    pub max_abs_timing_delta_ticks: u64,
    pub mean_abs_timing_delta_ticks: f64,
    pub mean_abs_velocity_delta: f64,
    pub preview_fingerprint: u64,
}

pub struct GrooveApplier;

impl GrooveApplier {
    pub fn apply_preview(
        clip: &MidiClipDescriptor,
        template: &GrooveDnaTemplate,
        weights: &GrooveBlendWeights,
        target_ppq: u32,
    ) -> Result<GroovePreviewResult, GrooveDnaError> {
        clip.validate()?;
        template.validate()?;
        weights.validate()?;

        let bar_ticks = template.time_signature.ticks_per_bar(target_ppq)? as f64;
        let step_ticks = bar_ticks / f64::from(template.steps_per_bar);
        let cycle_ticks = bar_ticks * f64::from(template.bars);
        let avg_accent = if template.metrics.accent_energy_rms > 1.0e-6 {
            template.metrics.accent_energy_rms
        } else {
            0.75
        };

        let mut output_notes = Vec::with_capacity(clip.notes.len());
        let mut deltas = Vec::with_capacity(clip.notes.len());
        let mut applied_count = 0_usize;
        let mut skipped_count = 0_usize;
        let mut max_abs_timing = 0_u64;
        let mut sum_abs_timing = 0_u128;
        let mut sum_abs_vel = 0_u64;

        for note in &clip.notes {
            let rel_tick = note.start_tick.saturating_sub(clip.start_tick) as f64;
            let bar_num = (rel_tick / bar_ticks).floor() as u32;
            let pos_in_bar = rel_tick - f64::from(bar_num) * bar_ticks;
            let step_in_bar = (pos_in_bar / step_ticks).round() as u32;
            let abs_step = bar_num
                .saturating_mul(u32::from(template.steps_per_bar))
                .saturating_add(step_in_bar);
            let wrapped = rel_tick.rem_euclid(cycle_ticks);
            let slot_idx_raw =
                (wrapped / step_ticks).round() as u32 % u32::from(template.total_steps);

            let skip_reason = if weights.respect_locked_notes && note.locked {
                Some(NoteSkipReason::Locked)
            } else if weights.skip_muted_notes && note.muted {
                Some(NoteSkipReason::Muted)
            } else if note.pitch < weights.pitch_range_min || note.pitch > weights.pitch_range_max {
                Some(NoteSkipReason::OutOfPitchRange)
            } else {
                None
            };

            if let Some(reason) = skip_reason {
                output_notes.push(note.clone());
                deltas.push(AppliedNoteDelta {
                    note_id: note.note_id,
                    slot_index: slot_idx_raw as u16,
                    original_start_tick: note.start_tick,
                    new_start_tick: note.start_tick,
                    timing_delta_ticks: 0,
                    original_velocity: note.velocity,
                    new_velocity: note.velocity,
                    velocity_delta: 0,
                    original_duration_ticks: note.duration_ticks,
                    new_duration_ticks: note.duration_ticks,
                    duration_delta_ticks: 0,
                    skipped_reason: Some(reason),
                });
                skipped_count += 1;
                continue;
            }

            let Some(slot) = template.slot_for_step(abs_step, weights.slot_phase_offset) else {
                output_notes.push(note.clone());
                deltas.push(AppliedNoteDelta {
                    note_id: note.note_id,
                    slot_index: slot_idx_raw as u16,
                    original_start_tick: note.start_tick,
                    new_start_tick: note.start_tick,
                    timing_delta_ticks: 0,
                    original_velocity: note.velocity,
                    new_velocity: note.velocity,
                    velocity_delta: 0,
                    original_duration_ticks: note.duration_ticks,
                    new_duration_ticks: note.duration_ticks,
                    duration_delta_ticks: 0,
                    skipped_reason: Some(NoteSkipReason::MissingSlot),
                });
                skipped_count += 1;
                continue;
            };

            if slot.confidence < weights.template_confidence_gate {
                output_notes.push(note.clone());
                deltas.push(AppliedNoteDelta {
                    note_id: note.note_id,
                    slot_index: slot.slot_index,
                    original_start_tick: note.start_tick,
                    new_start_tick: note.start_tick,
                    timing_delta_ticks: 0,
                    original_velocity: note.velocity,
                    new_velocity: note.velocity,
                    velocity_delta: 0,
                    original_duration_ticks: note.duration_ticks,
                    new_duration_ticks: note.duration_ticks,
                    duration_delta_ticks: 0,
                    skipped_reason: Some(NoteSkipReason::LowSlotConfidence),
                });
                skipped_count += 1;
                continue;
            }

            let nominal_rel = f64::from(abs_step) * step_ticks;
            let quantized_rel = rel_tick + (nominal_rel - rel_tick) * weights.quantize_strength;
            let raw_offset_ratio = match weights.timing_direction {
                TimingDirectionMode::Bidirectional => slot.timing_offset_ratio,
                TimingDirectionMode::LateOnly => slot.timing_offset_ratio.max(0.0),
                TimingDirectionMode::EarlyOnly => slot.timing_offset_ratio.min(0.0),
            };
            let jitter = if weights.micro_humanize_ratio > 0.0 {
                deterministic_bipolar_unit(weights.random_seed, note.note_id)
                    * weights.micro_humanize_ratio
                    * step_ticks
            } else {
                0.0
            };
            let groove_offset_ticks =
                raw_offset_ratio * step_ticks * weights.timing_weight + jitter;
            let mut target_rel = quantized_rel + groove_offset_ticks;
            if let Some(max_shift) = weights.max_timing_shift_ticks {
                let lim = max_shift as f64;
                let diff = clamp_range(target_rel - rel_tick, -lim, lim);
                target_rel = rel_tick + diff;
            }
            let min_start = if weights.prevent_negative_start {
                clip.start_tick as f64
            } else {
                0.0
            };
            let new_start_tick =
                (clip.start_tick as f64 + target_rel).round().max(min_start) as u64;

            let orig_v = f64::from(note.velocity);
            let target_v = match weights.velocity_mode {
                VelocityBlendMode::LerpToAccent => {
                    let tpl_v = (slot.velocity_accent * 127.0).clamp(1.0, 127.0);
                    orig_v + (tpl_v - orig_v) * weights.velocity_weight
                }
                VelocityBlendMode::MultiplyAccent => {
                    let factor = (slot.velocity_accent / avg_accent).clamp(0.2, 2.5);
                    let blended = 1.0 + (factor - 1.0) * weights.velocity_weight;
                    orig_v * blended
                }
                VelocityBlendMode::DeltaOffset => {
                    let delta = (slot.velocity_accent - 0.5) * 127.0 * weights.velocity_weight;
                    orig_v + delta
                }
            };
            let new_velocity = target_v.round().clamp(
                f64::from(weights.min_velocity),
                f64::from(weights.max_velocity),
            ) as u8;

            let orig_d = note.duration_ticks as f64;
            let target_d = match weights.duration_mode {
                DurationBlendMode::ScaleNominal => {
                    let tpl_d = slot.duration_factor * step_ticks;
                    orig_d + (tpl_d - orig_d) * weights.duration_weight
                }
                DurationBlendMode::ScaleExisting => {
                    let blended = 1.0 + (slot.duration_factor - 1.0) * weights.duration_weight;
                    orig_d * blended
                }
                DurationBlendMode::PreserveOrClampLegato => {
                    let tpl_d = slot.duration_factor * step_ticks;
                    let mixed = orig_d + (tpl_d - orig_d) * weights.duration_weight;
                    mixed.min(step_ticks * 1.95)
                }
            };
            let new_duration_ticks = target_d.round().max(weights.min_duration_ticks as f64) as u64;

            let mut updated = note.clone();
            updated.start_tick = new_start_tick;
            updated.velocity = new_velocity;
            updated.duration_ticks = new_duration_ticks;
            output_notes.push(updated);

            let t_delta = new_start_tick as i64 - note.start_tick as i64;
            let v_delta = i16::from(new_velocity) - i16::from(note.velocity);
            let d_delta = new_duration_ticks as i64 - note.duration_ticks as i64;
            let abs_t = t_delta.unsigned_abs();
            if abs_t > max_abs_timing {
                max_abs_timing = abs_t;
            }
            sum_abs_timing += u128::from(abs_t);
            sum_abs_vel += u64::from(v_delta.unsigned_abs());
            applied_count += 1;

            deltas.push(AppliedNoteDelta {
                note_id: note.note_id,
                slot_index: slot.slot_index,
                original_start_tick: note.start_tick,
                new_start_tick,
                timing_delta_ticks: t_delta,
                original_velocity: note.velocity,
                new_velocity,
                velocity_delta: v_delta,
                original_duration_ticks: note.duration_ticks,
                new_duration_ticks,
                duration_delta_ticks: d_delta,
                skipped_reason: None,
            });
        }

        let mut overlap_trimmed_count = 0_usize;
        if weights.prevent_same_pitch_overlap {
            overlap_trimmed_count =
                Self::trim_same_pitch_overlaps(&mut output_notes, weights.min_duration_ticks);
        }

        let preview_clip = MidiClipDescriptor {
            clip_id: clip.clip_id.clone(),
            name: clip.name.clone(),
            start_tick: clip.start_tick,
            length_ticks: clip.length_ticks,
            notes: output_notes.clone(),
        };
        let preview_fp = preview_clip.fingerprint();
        let mean_t = if applied_count > 0 {
            sum_abs_timing as f64 / applied_count as f64
        } else {
            0.0
        };
        let mean_v = if applied_count > 0 {
            sum_abs_vel as f64 / applied_count as f64
        } else {
            0.0
        };

        Ok(GroovePreviewResult {
            clip_id: clip.clip_id.clone(),
            template_id: template.template_id.clone(),
            template_fingerprint: template.fingerprint_fnv64,
            weights: weights.clone(),
            notes: output_notes,
            deltas,
            applied_count,
            skipped_count,
            overlap_trimmed_count,
            max_abs_timing_delta_ticks: max_abs_timing,
            mean_abs_timing_delta_ticks: mean_t,
            mean_abs_velocity_delta: mean_v,
            preview_fingerprint: preview_fp,
        })
    }

    fn trim_same_pitch_overlaps(notes: &mut [MidiNoteEvent], min_duration_ticks: u64) -> usize {
        let mut by_key: BTreeMap<(u8, u8), Vec<usize>> = BTreeMap::new();
        for (idx, note) in notes.iter().enumerate() {
            if !note.muted {
                by_key
                    .entry((note.channel, note.pitch))
                    .or_default()
                    .push(idx);
            }
        }
        let mut trimmed = 0_usize;
        for indices in by_key.values_mut() {
            indices.sort_by_key(|&i| (notes[i].start_tick, notes[i].note_id));
            for pair in indices.windows(2) {
                let cur_idx = pair[0];
                let next_idx = pair[1];
                let cur_end = notes[cur_idx].end_tick();
                let next_start = notes[next_idx].start_tick;
                if cur_end > next_start && next_start > notes[cur_idx].start_tick {
                    let allowed = next_start
                        .saturating_sub(notes[cur_idx].start_tick)
                        .max(min_duration_ticks);
                    if allowed < notes[cur_idx].duration_ticks {
                        notes[cur_idx].duration_ticks = allowed;
                        trimmed += 1;
                    }
                }
            }
        }
        trimmed
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipSnapshot {
    pub revision: u64,
    pub clip: MidiClipDescriptor,
    pub fingerprint_fnv64: u64,
    pub source_template_id: Option<String>,
    pub source_template_fingerprint: Option<u64>,
    pub applied_weights: Option<GrooveBlendWeights>,
}

impl ClipSnapshot {
    fn from_clip(
        revision: u64,
        clip: MidiClipDescriptor,
        source_template_id: Option<String>,
        source_template_fingerprint: Option<u64>,
        applied_weights: Option<GrooveBlendWeights>,
    ) -> Self {
        let fp = clip.fingerprint();
        Self {
            revision,
            clip,
            fingerprint_fnv64: fp,
            source_template_id,
            source_template_fingerprint,
            applied_weights,
        }
    }

    pub fn verify_integrity(&self) -> Result<(), GrooveDnaError> {
        self.clip.validate()?;
        let computed = self.clip.fingerprint();
        if computed != self.fingerprint_fnv64 {
            return Err(GrooveDnaError::SnapshotMismatch(format!(
                "片段 {} 版本 {} 指纹校验失败",
                self.clip.clip_id, self.revision
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveCommitRecord {
    pub commit_id: u64,
    pub clip_id: String,
    pub base_revision: u64,
    pub new_revision: u64,
    pub template_id: String,
    pub template_fingerprint: u64,
    pub weights: GrooveBlendWeights,
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
    pub applied_count: usize,
    pub skipped_count: usize,
    pub overlap_trimmed_count: usize,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveDiagnosticsSnapshot {
    pub template_count: usize,
    pub loaded_clip_count: usize,
    pub total_commits: usize,
    pub total_undo_depth: usize,
    pub total_redo_depth: usize,
    pub template_ids: Vec<String>,
    pub modified_clip_ids: Vec<String>,
}

pub struct GrooveDnaEngine {
    templates: BTreeMap<String, GrooveDnaTemplate>,
    baseline_clips: BTreeMap<String, ClipSnapshot>,
    working_clips: BTreeMap<String, ClipSnapshot>,
    undo_stacks: BTreeMap<String, Vec<ClipSnapshot>>,
    redo_stacks: BTreeMap<String, Vec<ClipSnapshot>>,
    commit_history: Vec<GrooveCommitRecord>,
    next_commit_id: u64,
    max_history_per_clip: usize,
}

impl GrooveDnaEngine {
    pub fn new(max_history_per_clip: usize) -> Result<Self, GrooveDnaError> {
        if max_history_per_clip == 0 || max_history_per_clip > 256 {
            return Err(GrooveDnaError::InvalidConfig(format!(
                "单片段最大历史深度必须在 1 到 256 之间，当前为 {}",
                max_history_per_clip
            )));
        }
        Ok(Self {
            templates: BTreeMap::new(),
            baseline_clips: BTreeMap::new(),
            working_clips: BTreeMap::new(),
            undo_stacks: BTreeMap::new(),
            redo_stacks: BTreeMap::new(),
            commit_history: Vec::new(),
            next_commit_id: 1,
            max_history_per_clip,
        })
    }

    pub fn register_template(
        &mut self,
        template: GrooveDnaTemplate,
    ) -> Result<u64, GrooveDnaError> {
        template.validate()?;
        let fp = template.fingerprint_fnv64;
        self.templates
            .insert(template.template_id.clone(), template);
        Ok(fp)
    }

    pub fn remove_template(
        &mut self,
        template_id: &str,
    ) -> Result<GrooveDnaTemplate, GrooveDnaError> {
        self.templates
            .remove(template_id)
            .ok_or_else(|| GrooveDnaError::TemplateNotFound(template_id.to_string()))
    }

    pub fn get_template(&self, template_id: &str) -> Result<&GrooveDnaTemplate, GrooveDnaError> {
        self.templates
            .get(template_id)
            .ok_or_else(|| GrooveDnaError::TemplateNotFound(template_id.to_string()))
    }

    pub fn list_template_ids(&self) -> Vec<String> {
        self.templates.keys().cloned().collect()
    }

    pub fn extract_and_register_from_audio(
        &mut self,
        template_id: &str,
        name: &str,
        samples: &[f32],
        cfg: &AudioTransientConfig,
    ) -> Result<u64, GrooveDnaError> {
        let tpl = AudioTransientExtractor::extract_template(template_id, name, samples, cfg)?;
        self.register_template(tpl)
    }

    pub fn extract_and_register_from_midi(
        &mut self,
        template_id: &str,
        name: &str,
        clip_id: &str,
        policy: &MidiExtractionPolicy,
    ) -> Result<u64, GrooveDnaError> {
        let snap = self.get_working_snapshot(clip_id)?;
        let tpl = MidiGrooveExtractor::extract_template(template_id, name, &snap.clip, policy)?;
        self.register_template(tpl)
    }

    pub fn load_clip(&mut self, clip: MidiClipDescriptor) -> Result<u64, GrooveDnaError> {
        clip.validate()?;
        let clip_id = clip.clip_id.clone();
        let baseline = ClipSnapshot::from_clip(0, clip.clone(), None, None, None);
        let fp = baseline.fingerprint_fnv64;
        self.baseline_clips
            .insert(clip_id.clone(), baseline.clone());
        self.working_clips.insert(clip_id.clone(), baseline);
        self.undo_stacks.insert(clip_id.clone(), Vec::new());
        self.redo_stacks.insert(clip_id, Vec::new());
        Ok(fp)
    }

    pub fn get_baseline_snapshot(&self, clip_id: &str) -> Result<&ClipSnapshot, GrooveDnaError> {
        self.baseline_clips
            .get(clip_id)
            .ok_or_else(|| GrooveDnaError::ClipNotFound(clip_id.to_string()))
    }

    pub fn get_working_snapshot(&self, clip_id: &str) -> Result<&ClipSnapshot, GrooveDnaError> {
        self.working_clips
            .get(clip_id)
            .ok_or_else(|| GrooveDnaError::ClipNotFound(clip_id.to_string()))
    }

    pub fn preview_apply(
        &self,
        clip_id: &str,
        template_id: &str,
        weights: &GrooveBlendWeights,
        target_ppq: u32,
        from_baseline: bool,
    ) -> Result<GroovePreviewResult, GrooveDnaError> {
        let snap = if from_baseline {
            self.get_baseline_snapshot(clip_id)?
        } else {
            self.get_working_snapshot(clip_id)?
        };
        snap.verify_integrity()?;
        let template = self.get_template(template_id)?;
        GrooveApplier::apply_preview(&snap.clip, template, weights, target_ppq)
    }

    pub fn commit_apply(
        &mut self,
        clip_id: &str,
        template_id: &str,
        weights: &GrooveBlendWeights,
        target_ppq: u32,
        expected_revision: u64,
        from_baseline: bool,
        label: &str,
    ) -> Result<GrooveCommitRecord, GrooveDnaError> {
        validate_non_empty_id(label, "提交说明")?;
        let current = self.get_working_snapshot(clip_id)?.clone();
        current.verify_integrity()?;
        if current.revision != expected_revision {
            return Err(GrooveDnaError::CommitRejected(format!(
                "期望修订号 {} 与当前修订号 {} 不一致",
                expected_revision, current.revision
            )));
        }
        let preview =
            self.preview_apply(clip_id, template_id, weights, target_ppq, from_baseline)?;
        if weights.is_noop() && preview.preview_fingerprint == current.fingerprint_fnv64 {
            return Err(GrooveDnaError::CommitRejected(
                "三轴权重均为 0 且内容无变化，拒绝空提交".to_string(),
            ));
        }

        let new_clip = MidiClipDescriptor {
            clip_id: current.clip.clip_id.clone(),
            name: current.clip.name.clone(),
            start_tick: current.clip.start_tick,
            length_ticks: current.clip.length_ticks,
            notes: preview.notes,
        };
        let new_rev = current.revision.saturating_add(1);
        let new_snap = ClipSnapshot::from_clip(
            new_rev,
            new_clip,
            Some(preview.template_id.clone()),
            Some(preview.template_fingerprint),
            Some(weights.clone()),
        );
        new_snap.verify_integrity()?;

        let record = GrooveCommitRecord {
            commit_id: self.next_commit_id,
            clip_id: clip_id.to_string(),
            base_revision: current.revision,
            new_revision: new_rev,
            template_id: preview.template_id,
            template_fingerprint: preview.template_fingerprint,
            weights: weights.clone(),
            before_fingerprint: current.fingerprint_fnv64,
            after_fingerprint: new_snap.fingerprint_fnv64,
            applied_count: preview.applied_count,
            skipped_count: preview.skipped_count,
            overlap_trimmed_count: preview.overlap_trimmed_count,
            label: label.to_string(),
        };
        self.next_commit_id = self.next_commit_id.saturating_add(1);

        let undo_stack = self.undo_stacks.entry(clip_id.to_string()).or_default();
        if undo_stack.len() >= self.max_history_per_clip {
            undo_stack.remove(0);
        }
        undo_stack.push(current);
        self.redo_stacks
            .entry(clip_id.to_string())
            .or_default()
            .clear();
        self.working_clips.insert(clip_id.to_string(), new_snap);
        self.commit_history.push(record.clone());
        Ok(record)
    }

    pub fn undo_last_commit(&mut self, clip_id: &str) -> Result<u64, GrooveDnaError> {
        let current = self.get_working_snapshot(clip_id)?.clone();
        let undo_stack = self
            .undo_stacks
            .get_mut(clip_id)
            .ok_or_else(|| GrooveDnaError::ClipNotFound(clip_id.to_string()))?;
        let prev = undo_stack.pop().ok_or_else(|| {
            GrooveDnaError::CommitRejected("当前片段没有可撤销的律动提交".to_string())
        })?;
        prev.verify_integrity()?;
        let restored_rev = prev.revision;
        self.redo_stacks
            .entry(clip_id.to_string())
            .or_default()
            .push(current);
        self.working_clips.insert(clip_id.to_string(), prev);
        Ok(restored_rev)
    }

    pub fn redo_last_commit(&mut self, clip_id: &str) -> Result<u64, GrooveDnaError> {
        let current = self.get_working_snapshot(clip_id)?.clone();
        let redo_stack = self
            .redo_stacks
            .get_mut(clip_id)
            .ok_or_else(|| GrooveDnaError::ClipNotFound(clip_id.to_string()))?;
        let next = redo_stack.pop().ok_or_else(|| {
            GrooveDnaError::CommitRejected("当前片段没有可重做的律动提交".to_string())
        })?;
        next.verify_integrity()?;
        let restored_rev = next.revision;
        self.undo_stacks
            .entry(clip_id.to_string())
            .or_default()
            .push(current);
        self.working_clips.insert(clip_id.to_string(), next);
        Ok(restored_rev)
    }

    pub fn revert_clip_to_baseline(&mut self, clip_id: &str) -> Result<u64, GrooveDnaError> {
        let baseline = self.get_baseline_snapshot(clip_id)?.clone();
        baseline.verify_integrity()?;
        let current = self.get_working_snapshot(clip_id)?.clone();
        if current.fingerprint_fnv64 == baseline.fingerprint_fnv64 {
            return Ok(current.revision);
        }
        let undo_stack = self.undo_stacks.entry(clip_id.to_string()).or_default();
        if undo_stack.len() >= self.max_history_per_clip {
            undo_stack.remove(0);
        }
        undo_stack.push(current.clone());
        self.redo_stacks
            .entry(clip_id.to_string())
            .or_default()
            .clear();
        let restored = ClipSnapshot::from_clip(
            current.revision.saturating_add(1),
            baseline.clip,
            None,
            None,
            None,
        );
        let rev = restored.revision;
        self.working_clips.insert(clip_id.to_string(), restored);
        Ok(rev)
    }

    pub fn commit_history(&self) -> &[GrooveCommitRecord] {
        &self.commit_history
    }

    pub fn diagnostics(&self) -> GrooveDiagnosticsSnapshot {
        let mut modified = Vec::new();
        for (id, work) in &self.working_clips {
            if let Some(base) = self.baseline_clips.get(id)
                && work.fingerprint_fnv64 != base.fingerprint_fnv64
            {
                modified.push(id.clone());
            }
        }
        let total_undo = self.undo_stacks.values().map(Vec::len).sum();
        let total_redo = self.redo_stacks.values().map(Vec::len).sum();
        GrooveDiagnosticsSnapshot {
            template_count: self.templates.len(),
            loaded_clip_count: self.working_clips.len(),
            total_commits: self.commit_history.len(),
            total_undo_depth: total_undo,
            total_redo_depth: total_redo,
            template_ids: self.templates.keys().cloned().collect(),
            modified_clip_ids: modified,
        }
    }

    pub fn verify_engine_invariants(&self) -> Result<(), GrooveDnaError> {
        for template in self.templates.values() {
            template.validate()?;
        }
        for snap in self.baseline_clips.values() {
            snap.verify_integrity()?;
        }
        for snap in self.working_clips.values() {
            snap.verify_integrity()?;
        }
        for stack in self.undo_stacks.values() {
            for snap in stack {
                snap.verify_integrity()?;
            }
        }
        for stack in self.redo_stacks.values() {
            for snap in stack {
                snap.verify_integrity()?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
