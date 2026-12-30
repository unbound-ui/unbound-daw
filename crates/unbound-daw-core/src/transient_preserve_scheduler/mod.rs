use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const WARP_SCHEMA_VERSION: u32 = 1;
pub const MIN_STRETCH_FACTOR: f64 = 0.25;
pub const MAX_STRETCH_FACTOR: f64 = 4.0;
pub const MAX_DFT_WINDOW_SIZE: usize = 4096;
pub const MIN_WINDOW_SIZE: usize = 4;
pub const DEFAULT_MAX_HISTORY_DEPTH: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransientSchedulerError {
    #[error("采样率无效：{sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },

    #[error("分析窗口大小无效：{window_size}（需为 {MIN_WINDOW_SIZE}..={MAX_DFT_WINDOW_SIZE} 的偶数）")]
    InvalidWindowSize { window_size: usize },

    #[error("分析步长无效：{hop_size}（需大于 0 且不超过窗口大小 {window_size}）")]
    InvalidHopSize { hop_size: usize, window_size: usize },

    #[error("音频样本为空，无法执行瞬态检测")]
    EmptyAudioSamples,

    #[error("音频样本长度不足：{actual}（至少需要 {required}）")]
    InsufficientSamples { actual: usize, required: usize },

    #[error("音频样本包含非有限浮点值，索引：{index}")]
    NonFiniteSample { index: usize },

    #[error("阈值参数 {field} 无效：{value}（需为 0.0..=1.0 的有限值）")]
    InvalidThreshold { field: &'static str, value: String },

    #[error("权重参数 {field} 无效：{value}（需为非负有限值且总和大于 0）")]
    InvalidWeight { field: &'static str, value: String },

    #[error("伸缩倍率无效：{stretch_factor}（需在 {MIN_STRETCH_FACTOR}..={MAX_STRETCH_FACTOR} 范围内）")]
    InvalidStretchFactor { stretch_factor: String },

    #[error("未找到瞬态锚点：{anchor_id}")]
    AnchorNotFound { anchor_id: u64 },

    #[error("未找到 Warp 标记：{marker_id}")]
    MarkerNotFound { marker_id: u64 },

    #[error("Warp 标记 ID 重复：{marker_id}")]
    DuplicateMarkerId { marker_id: u64 },

    #[error("瞬态锚点 ID 重复：{anchor_id}")]
    DuplicateAnchorId { anchor_id: u64 },

    #[error("Warp 标记已锁定，无法修改或删除：{marker_id}")]
    MarkerLocked { marker_id: u64 },

    #[error("Warp 标记源帧位置重复：{source_frame}")]
    DuplicateSourceFrame { source_frame: u64 },

    #[error(
        "Warp 标记目标帧位置非单调递增：标记 {marker_id} 的目标帧 {target_frame} 小于前驱 {previous_target_frame}"
    )]
    NonMonotonicTargetFrame {
        marker_id: u64,
        target_frame: u64,
        previous_target_frame: u64,
    },

    #[error("未找到主参考轨：{leader_track_id}")]
    LeaderTrackNotFound { leader_track_id: u64 },

    #[error("轨道 ID 重复：{track_id}")]
    DuplicateTrackId { track_id: u64 },

    #[error("未找到对齐映射轨道：{track_id}")]
    TrackMappingNotFound { track_id: u64 },

    #[error("容差帧数无效：{tolerance_frames}")]
    InvalidToleranceFrames { tolerance_frames: u64 },

    #[error("历史深度无效：{max_depth}（需大于 0）")]
    InvalidHistoryDepth { max_depth: usize },

    #[error("不支持的 Warp 架构版本：{found}（当前支持 {expected}）")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },

    #[error("瞬态锚点置信度无效：{value}（需为 0.0..=1.0 的有限值）")]
    InvalidConfidence { value: String },

    #[error("JSON 序列化失败：{detail}")]
    SerializationFailed { detail: String },

    #[error("JSON 反序列化失败：{detail}")]
    DeserializationFailed { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TransientAnchorId(u64);

impl TransientAnchorId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WarpMarkerId(u64);

impl WarpMarkerId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectionMethod {
    EnergyEnvelope,
    SpectralFlux,
    Hybrid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransientAnchor {
    pub id: TransientAnchorId,
    pub frame_index: u64,
    pub time_sec: f64,
    pub energy_score: f64,
    pub spectral_flux_score: f64,
    pub combined_confidence: f64,
    pub method: DetectionMethod,
    pub locked: bool,
}

impl TransientAnchor {
    pub fn validate(&self) -> Result<(), TransientSchedulerError> {
        validate_unit_score(self.energy_score)?;
        validate_unit_score(self.spectral_flux_score)?;
        validate_unit_score(self.combined_confidence)?;
        if !self.time_sec.is_finite() || self.time_sec < 0.0 {
            return Err(TransientSchedulerError::InvalidConfidence {
                value: self.time_sec.to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectorConfig {
    pub sample_rate_hz: u32,
    pub window_size: usize,
    pub hop_size: usize,
    pub energy_threshold: f64,
    pub flux_threshold: f64,
    pub energy_weight: f64,
    pub flux_weight: f64,
    pub min_spacing_frames: u64,
    pub method: DetectionMethod,
}

impl DetectorConfig {
    pub fn new(
        sample_rate_hz: u32,
        window_size: usize,
        hop_size: usize,
        energy_threshold: f64,
        flux_threshold: f64,
        energy_weight: f64,
        flux_weight: f64,
        min_spacing_frames: u64,
        method: DetectionMethod,
    ) -> Result<Self, TransientSchedulerError> {
        let cfg = Self {
            sample_rate_hz,
            window_size,
            hop_size,
            energy_threshold,
            flux_threshold,
            energy_weight,
            flux_weight,
            min_spacing_frames,
            method,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), TransientSchedulerError> {
        if self.sample_rate_hz == 0 {
            return Err(TransientSchedulerError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.window_size < MIN_WINDOW_SIZE
            || self.window_size > MAX_DFT_WINDOW_SIZE
            || !self.window_size.is_multiple_of(2)
        {
            return Err(TransientSchedulerError::InvalidWindowSize {
                window_size: self.window_size,
            });
        }
        if self.hop_size == 0 || self.hop_size > self.window_size {
            return Err(TransientSchedulerError::InvalidHopSize {
                hop_size: self.hop_size,
                window_size: self.window_size,
            });
        }
        if !self.energy_threshold.is_finite() || !(0.0..=1.0).contains(&self.energy_threshold) {
            return Err(TransientSchedulerError::InvalidThreshold {
                field: "energy_threshold",
                value: self.energy_threshold.to_string(),
            });
        }
        if !self.flux_threshold.is_finite() || !(0.0..=1.0).contains(&self.flux_threshold) {
            return Err(TransientSchedulerError::InvalidThreshold {
                field: "flux_threshold",
                value: self.flux_threshold.to_string(),
            });
        }
        if !self.energy_weight.is_finite() || self.energy_weight < 0.0 {
            return Err(TransientSchedulerError::InvalidWeight {
                field: "energy_weight",
                value: self.energy_weight.to_string(),
            });
        }
        if !self.flux_weight.is_finite() || self.flux_weight < 0.0 {
            return Err(TransientSchedulerError::InvalidWeight {
                field: "flux_weight",
                value: self.flux_weight.to_string(),
            });
        }
        let weight_sum = self.energy_weight + self.flux_weight;
        if !weight_sum.is_finite() || weight_sum <= 0.0 {
            return Err(TransientSchedulerError::InvalidWeight {
                field: "energy_weight+flux_weight",
                value: weight_sum.to_string(),
            });
        }
        Ok(())
    }
}

fn validate_unit_score(value: f64) -> Result<(), TransientSchedulerError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(TransientSchedulerError::InvalidConfidence {
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_samples(samples: &[f32], window_size: usize) -> Result<(), TransientSchedulerError> {
    if samples.is_empty() {
        return Err(TransientSchedulerError::EmptyAudioSamples);
    }
    if samples.len() < window_size {
        return Err(TransientSchedulerError::InsufficientSamples {
            actual: samples.len(),
            required: window_size,
        });
    }
    for (index, sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(TransientSchedulerError::NonFiniteSample { index });
        }
    }
    Ok(())
}

fn validate_window_and_hop(
    window_size: usize,
    hop_size: usize,
) -> Result<(), TransientSchedulerError> {
    if !(MIN_WINDOW_SIZE..=MAX_DFT_WINDOW_SIZE).contains(&window_size)
        || !window_size.is_multiple_of(2)
    {
        return Err(TransientSchedulerError::InvalidWindowSize { window_size });
    }
    if hop_size == 0 || hop_size > window_size {
        return Err(TransientSchedulerError::InvalidHopSize {
            hop_size,
            window_size,
        });
    }
    Ok(())
}

pub fn compute_energy_envelope(
    samples: &[f32],
    window_size: usize,
    hop_size: usize,
) -> Result<Vec<f64>, TransientSchedulerError> {
    validate_window_and_hop(window_size, hop_size)?;
    validate_samples(samples, window_size)?;

    let mut energies = Vec::new();
    let mut start = 0usize;
    while start + window_size <= samples.len() {
        let frame = &samples[start..start + window_size];
        let mut sum_sq = 0.0_f64;
        for &s in frame {
            let v = f64::from(s);
            sum_sq += v * v;
        }
        let rms = (sum_sq / window_size as f64).sqrt();
        energies.push(rms);
        start = start.saturating_add(hop_size);
    }

    Ok(normalize_series(&energies))
}

pub fn compute_spectral_flux(
    samples: &[f32],
    window_size: usize,
    hop_size: usize,
) -> Result<Vec<f64>, TransientSchedulerError> {
    validate_window_and_hop(window_size, hop_size)?;
    validate_samples(samples, window_size)?;

    let bins = window_size / 2 + 1;
    let hann: Vec<f64> = (0..window_size)
        .map(|n| 0.5 * (1.0 - (2.0 * PI * n as f64 / (window_size as f64 - 1.0)).cos()))
        .collect();

    let mut prev_mag = vec![0.0_f64; bins];
    let mut has_prev = false;
    let mut flux = Vec::new();
    let mut start = 0usize;

    while start + window_size <= samples.len() {
        let frame = &samples[start..start + window_size];
        let mut mag = Vec::with_capacity(bins);
        for k in 0..bins {
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            let angle_step = -2.0 * PI * k as f64 / window_size as f64;
            for (n, &sample) in frame.iter().enumerate() {
                let windowed = f64::from(sample) * hann[n];
                let angle = angle_step * n as f64;
                re += windowed * angle.cos();
                im += windowed * angle.sin();
            }
            mag.push((re * re + im * im).sqrt());
        }

        if has_prev {
            let mut diff_sum = 0.0_f64;
            for (curr, prev) in mag.iter().zip(prev_mag.iter()) {
                let delta = curr - prev;
                if delta > 0.0 {
                    diff_sum += delta;
                }
            }
            flux.push(diff_sum);
        } else {
            flux.push(0.0);
            has_prev = true;
        }

        prev_mag = mag;
        start = start.saturating_add(hop_size);
    }

    Ok(normalize_series(&flux))
}

fn normalize_series(values: &[f64]) -> Vec<f64> {
    let mut max_val = 0.0_f64;
    for &v in values {
        if v.is_finite() && v > max_val {
            max_val = v;
        }
    }
    if max_val <= 0.0 {
        return vec![0.0; values.len()];
    }
    values
        .iter()
        .map(|&v| {
            if v.is_finite() {
                (v / max_val).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .collect()
}

pub fn detect_transient_anchors(
    samples: &[f32],
    config: &DetectorConfig,
    start_id: u64,
) -> Result<Vec<TransientAnchor>, TransientSchedulerError> {
    config.validate()?;
    let energy = compute_energy_envelope(samples, config.window_size, config.hop_size)?;
    let flux = compute_spectral_flux(samples, config.window_size, config.hop_size)?;
    let frame_count = energy.len().min(flux.len());
    if frame_count == 0 {
        return Ok(Vec::new());
    }

    let weight_sum = config.energy_weight + config.flux_weight;
    let e_w = config.energy_weight / weight_sum;
    let f_w = config.flux_weight / weight_sum;

    let mut scores = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        let e = energy[i];
        let f = flux[i];
        let combined = match config.method {
            DetectionMethod::EnergyEnvelope => e,
            DetectionMethod::SpectralFlux => f,
            DetectionMethod::Hybrid => (e * e_w + f * f_w).clamp(0.0, 1.0),
        };
        scores.push(combined);
    }

    let mut candidates = Vec::new();
    let mut next_id = start_id;
    for i in 0..frame_count {
        let prev = if i > 0 { scores[i - 1] } else { 0.0 };
        let next = if i + 1 < frame_count {
            scores[i + 1]
        } else {
            0.0
        };
        let curr = scores[i];
        let is_peak = curr >= prev && curr > next;
        let passes = match config.method {
            DetectionMethod::EnergyEnvelope => energy[i] >= config.energy_threshold,
            DetectionMethod::SpectralFlux => flux[i] >= config.flux_threshold,
            DetectionMethod::Hybrid => {
                energy[i] >= config.energy_threshold || flux[i] >= config.flux_threshold
            }
        };
        if is_peak && passes && curr > 0.0 {
            let frame_index = (i as u64).saturating_mul(config.hop_size as u64);
            let time_sec = frame_index as f64 / f64::from(config.sample_rate_hz);
            candidates.push(TransientAnchor {
                id: TransientAnchorId::new(next_id),
                frame_index,
                time_sec,
                energy_score: energy[i],
                spectral_flux_score: flux[i],
                combined_confidence: curr,
                method: config.method,
                locked: false,
            });
            next_id = next_id.saturating_add(1);
        }
    }

    Ok(deduplicate_anchors(&candidates, config.min_spacing_frames))
}

pub fn deduplicate_anchors(
    anchors: &[TransientAnchor],
    min_spacing_frames: u64,
) -> Vec<TransientAnchor> {
    if anchors.is_empty() {
        return Vec::new();
    }

    let mut sorted = anchors.to_vec();
    sorted.sort_by(|a, b| {
        a.frame_index
            .cmp(&b.frame_index)
            .then_with(|| b.locked.cmp(&a.locked))
            .then_with(|| b.combined_confidence.total_cmp(&a.combined_confidence))
            .then_with(|| a.id.cmp(&b.id))
    });

    if min_spacing_frames == 0 {
        return sorted;
    }

    let mut kept: Vec<TransientAnchor> = Vec::with_capacity(sorted.len());
    for candidate in sorted {
        let Some(last_idx) = kept.len().checked_sub(1) else {
            kept.push(candidate);
            continue;
        };
        let last = &kept[last_idx];
        let gap = candidate.frame_index.saturating_sub(last.frame_index);
        if gap >= min_spacing_frames {
            kept.push(candidate);
            continue;
        }
        match (last.locked, candidate.locked) {
            (true, true) => kept.push(candidate),
            (true, false) => {}
            (false, true) => {
                kept[last_idx] = candidate;
            }
            (false, false) => {
                let candidate_wins = candidate
                    .combined_confidence
                    .total_cmp(&last.combined_confidence)
                    .is_gt();
                if candidate_wins {
                    kept[last_idx] = candidate;
                }
            }
        }
    }

    kept
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignmentMode {
    SnapToLeader,
    Proportional,
    NearestWithinTolerance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackAnchorSet {
    pub track_id: u64,
    pub clip_id: u64,
    pub anchors: Vec<TransientAnchor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignedAnchorPair {
    pub leader_anchor_id: TransientAnchorId,
    pub follower_anchor_id: TransientAnchorId,
    pub leader_frame: u64,
    pub follower_frame: u64,
    pub target_frame: u64,
    pub stretch_ratio: f64,
    pub drift_frames: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackAlignmentMap {
    pub leader_track_id: u64,
    pub stretch_factor: f64,
    pub tolerance_frames: u64,
    pub mode: AlignmentMode,
    pub track_pairs: BTreeMap<u64, Vec<AlignedAnchorPair>>,
}

impl TrackAlignmentMap {
    pub fn pairs_for_track(&self, track_id: u64) -> Option<&[AlignedAnchorPair]> {
        self.track_pairs.get(&track_id).map(Vec::as_slice)
    }

    pub fn map_source_to_target_frame(
        &self,
        track_id: u64,
        source_frame: u64,
    ) -> Result<u64, TransientSchedulerError> {
        let pairs = self
            .track_pairs
            .get(&track_id)
            .ok_or(TransientSchedulerError::TrackMappingNotFound { track_id })?;
        if pairs.is_empty() {
            return Ok(scale_frame(source_frame, self.stretch_factor));
        }

        if source_frame <= pairs[0].follower_frame {
            if pairs[0].follower_frame == 0 {
                return Ok(pairs[0].target_frame);
            }
            let ratio = pairs[0].target_frame as f64 / pairs[0].follower_frame as f64;
            return Ok(scale_frame(source_frame, ratio));
        }

        for pair_window in pairs.windows(2) {
            let left = &pair_window[0];
            let right = &pair_window[1];
            if source_frame <= right.follower_frame {
                let src_span = right.follower_frame.saturating_sub(left.follower_frame);
                if src_span == 0 {
                    return Ok(left.target_frame);
                }
                let t =
                    (source_frame.saturating_sub(left.follower_frame)) as f64 / src_span as f64;
                let dst_span = right.target_frame as f64 - left.target_frame as f64;
                let mapped = left.target_frame as f64 + t * dst_span;
                return Ok(mapped.max(0.0).round() as u64);
            }
        }

        let last = &pairs[pairs.len() - 1];
        let tail = source_frame.saturating_sub(last.follower_frame);
        Ok(last
            .target_frame
            .saturating_add(scale_frame(tail, self.stretch_factor)))
    }

    pub fn map_target_to_source_frame(
        &self,
        track_id: u64,
        target_frame: u64,
    ) -> Result<u64, TransientSchedulerError> {
        let pairs = self
            .track_pairs
            .get(&track_id)
            .ok_or(TransientSchedulerError::TrackMappingNotFound { track_id })?;
        if pairs.is_empty() {
            return Ok(scale_frame(target_frame, 1.0 / self.stretch_factor));
        }

        if target_frame <= pairs[0].target_frame {
            if pairs[0].target_frame == 0 {
                return Ok(pairs[0].follower_frame);
            }
            let ratio = pairs[0].follower_frame as f64 / pairs[0].target_frame as f64;
            return Ok(scale_frame(target_frame, ratio));
        }

        for pair_window in pairs.windows(2) {
            let left = &pair_window[0];
            let right = &pair_window[1];
            if target_frame <= right.target_frame {
                let dst_span = right.target_frame.saturating_sub(left.target_frame);
                if dst_span == 0 {
                    return Ok(left.follower_frame);
                }
                let t = (target_frame.saturating_sub(left.target_frame)) as f64 / dst_span as f64;
                let src_span = right.follower_frame as f64 - left.follower_frame as f64;
                let mapped = left.follower_frame as f64 + t * src_span;
                return Ok(mapped.max(0.0).round() as u64);
            }
        }

        let last = &pairs[pairs.len() - 1];
        let tail = target_frame.saturating_sub(last.target_frame);
        Ok(last
            .follower_frame
            .saturating_add(scale_frame(tail, 1.0 / self.stretch_factor)))
    }
}

fn scale_frame(frame: u64, factor: f64) -> u64 {
    if !factor.is_finite() || factor <= 0.0 {
        return frame;
    }
    (frame as f64 * factor).max(0.0).round() as u64
}

pub fn build_multitrack_alignment_map(
    tracks: &[TrackAnchorSet],
    leader_track_id: u64,
    stretch_factor: f64,
    tolerance_frames: u64,
    mode: AlignmentMode,
) -> Result<TrackAlignmentMap, TransientSchedulerError> {
    if !stretch_factor.is_finite()
        || !(MIN_STRETCH_FACTOR..=MAX_STRETCH_FACTOR).contains(&stretch_factor)
    {
        return Err(TransientSchedulerError::InvalidStretchFactor {
            stretch_factor: stretch_factor.to_string(),
        });
    }
    if tolerance_frames == 0 && matches!(mode, AlignmentMode::NearestWithinTolerance) {
        return Err(TransientSchedulerError::InvalidToleranceFrames { tolerance_frames });
    }

    let mut seen_tracks = BTreeSet::new();
    let mut leader_set: Option<&TrackAnchorSet> = None;
    for track in tracks {
        if !seen_tracks.insert(track.track_id) {
            return Err(TransientSchedulerError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        if track.track_id == leader_track_id {
            leader_set = Some(track);
        }
    }

    let leader = leader_set.ok_or(TransientSchedulerError::LeaderTrackNotFound {
        leader_track_id,
    })?;

    let mut leader_anchors = leader.anchors.clone();
    leader_anchors.sort_by_key(|a| (a.frame_index, a.id));

    let mut track_pairs = BTreeMap::new();
    for track in tracks {
        let mut follower_anchors = track.anchors.clone();
        follower_anchors.sort_by_key(|a| (a.frame_index, a.id));

        if track.track_id == leader_track_id {
            let pairs = leader_anchors
                .iter()
                .map(|a| {
                    let target = scale_frame(a.frame_index, stretch_factor);
                    AlignedAnchorPair {
                        leader_anchor_id: a.id,
                        follower_anchor_id: a.id,
                        leader_frame: a.frame_index,
                        follower_frame: a.frame_index,
                        target_frame: target,
                        stretch_ratio: stretch_factor,
                        drift_frames: 0,
                    }
                })
                .collect();
            track_pairs.insert(track.track_id, pairs);
            continue;
        }

        let mut pairs = Vec::new();
        let mut used_followers = BTreeSet::new();
        let mut last_target = 0u64;

        for leader_anchor in &leader_anchors {
            let mut best_match: Option<(usize, u64)> = None;
            for (idx, follower_anchor) in follower_anchors.iter().enumerate() {
                if used_followers.contains(&idx) {
                    continue;
                }
                let dist = leader_anchor
                    .frame_index
                    .abs_diff(follower_anchor.frame_index);
                if matches!(mode, AlignmentMode::NearestWithinTolerance) && dist > tolerance_frames
                {
                    continue;
                }
                if dist <= tolerance_frames {
                    let replace = match best_match {
                        None => true,
                        Some((_, best_dist)) => dist < best_dist,
                    };
                    if replace {
                        best_match = Some((idx, dist));
                    }
                }
            }

            if let Some((idx, _)) = best_match {
                used_followers.insert(idx);
                let follower_anchor = &follower_anchors[idx];
                let raw_target = match mode {
                    AlignmentMode::SnapToLeader | AlignmentMode::NearestWithinTolerance => {
                        scale_frame(leader_anchor.frame_index, stretch_factor)
                    }
                    AlignmentMode::Proportional => {
                        let midpoint = (leader_anchor.frame_index + follower_anchor.frame_index)
                            as f64
                            * 0.5;
                        (midpoint * stretch_factor).max(0.0).round() as u64
                    }
                };
                let target_frame = if follower_anchor.locked {
                    scale_frame(follower_anchor.frame_index, stretch_factor).max(last_target)
                } else {
                    raw_target.max(last_target)
                };
                last_target = target_frame;

                let drift_frames =
                    follower_anchor.frame_index as i64 - leader_anchor.frame_index as i64;
                let stretch_ratio = if follower_anchor.frame_index > 0 {
                    target_frame as f64 / follower_anchor.frame_index as f64
                } else {
                    stretch_factor
                };

                pairs.push(AlignedAnchorPair {
                    leader_anchor_id: leader_anchor.id,
                    follower_anchor_id: follower_anchor.id,
                    leader_frame: leader_anchor.frame_index,
                    follower_frame: follower_anchor.frame_index,
                    target_frame,
                    stretch_ratio,
                    drift_frames,
                });
            }
        }

        track_pairs.insert(track.track_id, pairs);
    }

    Ok(TrackAlignmentMap {
        leader_track_id,
        stretch_factor,
        tolerance_frames,
        mode,
        track_pairs,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub source_frame: u64,
    pub target_frame: u64,
    pub anchor_id: Option<TransientAnchorId>,
    pub locked: bool,
    pub preserve_transient: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpMarkerList {
    pub schema_version: u32,
    pub clip_id: u64,
    pub sample_rate_hz: u32,
    pub anchors: Vec<TransientAnchor>,
    pub markers: Vec<WarpMarker>,
}

impl WarpMarkerList {
    pub fn new(
        clip_id: u64,
        sample_rate_hz: u32,
        anchors: Vec<TransientAnchor>,
        markers: Vec<WarpMarker>,
    ) -> Result<Self, TransientSchedulerError> {
        let list = Self {
            schema_version: WARP_SCHEMA_VERSION,
            clip_id,
            sample_rate_hz,
            anchors,
            markers,
        };
        list.validate()?;
        Ok(list)
    }

    pub fn validate(&self) -> Result<(), TransientSchedulerError> {
        if self.schema_version != WARP_SCHEMA_VERSION {
            return Err(TransientSchedulerError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: WARP_SCHEMA_VERSION,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(TransientSchedulerError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }

        let mut anchor_ids = BTreeSet::new();
        for anchor in &self.anchors {
            anchor.validate()?;
            if !anchor_ids.insert(anchor.id) {
                return Err(TransientSchedulerError::DuplicateAnchorId {
                    anchor_id: anchor.id.get(),
                });
            }
        }

        let mut marker_ids = BTreeSet::new();
        let mut source_frames = BTreeSet::new();
        let mut sorted_markers = self.markers.clone();
        sorted_markers.sort_by_key(|m| (m.source_frame, m.id));

        let mut prev_target: Option<u64> = None;
        for marker in &sorted_markers {
            if !marker_ids.insert(marker.id) {
                return Err(TransientSchedulerError::DuplicateMarkerId {
                    marker_id: marker.id.get(),
                });
            }
            if !source_frames.insert(marker.source_frame) {
                return Err(TransientSchedulerError::DuplicateSourceFrame {
                    source_frame: marker.source_frame,
                });
            }
            if let Some(prev) = prev_target
                && marker.target_frame < prev
            {
                return Err(TransientSchedulerError::NonMonotonicTargetFrame {
                    marker_id: marker.id.get(),
                    target_frame: marker.target_frame,
                    previous_target_frame: prev,
                });
            }
            prev_target = Some(marker.target_frame);
            if let Some(aid) = marker.anchor_id
                && !anchor_ids.contains(&aid)
            {
                return Err(TransientSchedulerError::AnchorNotFound {
                    anchor_id: aid.get(),
                });
            }
        }

        Ok(())
    }

    pub fn to_json_string(&self) -> Result<String, TransientSchedulerError> {
        self.validate()?;
        serde_json::to_string_pretty(self).map_err(|err| {
            TransientSchedulerError::SerializationFailed {
                detail: err.to_string(),
            }
        })
    }

    pub fn from_json_str(json: &str) -> Result<Self, TransientSchedulerError> {
        let parsed: Self = serde_json::from_str(json).map_err(|err| {
            TransientSchedulerError::DeserializationFailed {
                detail: err.to_string(),
            }
        })?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn lock_anchor(
        &mut self,
        anchor_id: TransientAnchorId,
    ) -> Result<(), TransientSchedulerError> {
        self.set_anchor_locked(anchor_id, true)
    }

    pub fn unlock_anchor(
        &mut self,
        anchor_id: TransientAnchorId,
    ) -> Result<(), TransientSchedulerError> {
        self.set_anchor_locked(anchor_id, false)
    }

    pub fn set_anchor_locked(
        &mut self,
        anchor_id: TransientAnchorId,
        locked: bool,
    ) -> Result<(), TransientSchedulerError> {
        let anchor = self
            .anchors
            .iter_mut()
            .find(|a| a.id == anchor_id)
            .ok_or(TransientSchedulerError::AnchorNotFound {
                anchor_id: anchor_id.get(),
            })?;
        anchor.locked = locked;
        for marker in &mut self.markers {
            if marker.anchor_id == Some(anchor_id) {
                marker.locked = locked;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarpCommand {
    InsertMarker {
        marker: WarpMarker,
    },
    RemoveMarker {
        marker_id: WarpMarkerId,
    },
    MoveMarker {
        marker_id: WarpMarkerId,
        new_target_frame: u64,
    },
    SetMarkerLocked {
        marker_id: WarpMarkerId,
        locked: bool,
    },
    SetAnchorLocked {
        anchor_id: TransientAnchorId,
        locked: bool,
    },
    SetPreserveTransient {
        marker_id: WarpMarkerId,
        preserve: bool,
    },
    ReplaceAnchors {
        anchors: Vec<TransientAnchor>,
    },
    ApplyDeduplication {
        min_spacing_frames: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpUndoRecord {
    pub command: WarpCommand,
    pub before_anchors: Vec<TransientAnchor>,
    pub before_markers: Vec<WarpMarker>,
    pub after_anchors: Vec<TransientAnchor>,
    pub after_markers: Vec<WarpMarker>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpHistory {
    pub max_depth: usize,
    undo_stack: Vec<WarpUndoRecord>,
    redo_stack: Vec<WarpUndoRecord>,
}

impl WarpHistory {
    pub fn new(max_depth: usize) -> Result<Self, TransientSchedulerError> {
        if max_depth == 0 {
            return Err(TransientSchedulerError::InvalidHistoryDepth { max_depth });
        }
        Ok(Self {
            max_depth,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn apply_command(
        &mut self,
        state: &mut WarpMarkerList,
        command: WarpCommand,
    ) -> Result<(), TransientSchedulerError> {
        let mut working = state.clone();
        execute_command_on_list(&mut working, &command)?;
        working.validate()?;

        let record = WarpUndoRecord {
            command,
            before_anchors: state.anchors.clone(),
            before_markers: state.markers.clone(),
            after_anchors: working.anchors.clone(),
            after_markers: working.markers.clone(),
        };

        state.anchors = working.anchors;
        state.markers = working.markers;

        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record);
        self.redo_stack.clear();
        Ok(())
    }

    pub fn undo(
        &mut self,
        state: &mut WarpMarkerList,
    ) -> Result<Option<WarpCommand>, TransientSchedulerError> {
        let Some(record) = self.undo_stack.pop() else {
            return Ok(None);
        };
        let mut restored = state.clone();
        restored.anchors = record.before_anchors.clone();
        restored.markers = record.before_markers.clone();
        restored.validate()?;

        state.anchors = restored.anchors;
        state.markers = restored.markers;
        let cmd = record.command.clone();
        self.redo_stack.push(record);
        Ok(Some(cmd))
    }

    pub fn redo(
        &mut self,
        state: &mut WarpMarkerList,
    ) -> Result<Option<WarpCommand>, TransientSchedulerError> {
        let Some(record) = self.redo_stack.pop() else {
            return Ok(None);
        };
        let mut reapplied = state.clone();
        reapplied.anchors = record.after_anchors.clone();
        reapplied.markers = record.after_markers.clone();
        reapplied.validate()?;

        state.anchors = reapplied.anchors;
        state.markers = reapplied.markers;
        let cmd = record.command.clone();
        self.undo_stack.push(record);
        Ok(Some(cmd))
    }
}

fn execute_command_on_list(
    list: &mut WarpMarkerList,
    command: &WarpCommand,
) -> Result<(), TransientSchedulerError> {
    match command {
        WarpCommand::InsertMarker { marker } => {
            if list.markers.iter().any(|m| m.id == marker.id) {
                return Err(TransientSchedulerError::DuplicateMarkerId {
                    marker_id: marker.id.get(),
                });
            }
            list.markers.push(marker.clone());
            list.markers.sort_by_key(|m| (m.source_frame, m.id));
        }
        WarpCommand::RemoveMarker { marker_id } => {
            let idx = list
                .markers
                .iter()
                .position(|m| m.id == *marker_id)
                .ok_or(TransientSchedulerError::MarkerNotFound {
                    marker_id: marker_id.get(),
                })?;
            if list.markers[idx].locked {
                return Err(TransientSchedulerError::MarkerLocked {
                    marker_id: marker_id.get(),
                });
            }
            list.markers.remove(idx);
        }
        WarpCommand::MoveMarker {
            marker_id,
            new_target_frame,
        } => {
            let marker = list
                .markers
                .iter_mut()
                .find(|m| m.id == *marker_id)
                .ok_or(TransientSchedulerError::MarkerNotFound {
                    marker_id: marker_id.get(),
                })?;
            if marker.locked {
                return Err(TransientSchedulerError::MarkerLocked {
                    marker_id: marker_id.get(),
                });
            }
            marker.target_frame = *new_target_frame;
        }
        WarpCommand::SetMarkerLocked { marker_id, locked } => {
            let marker = list
                .markers
                .iter_mut()
                .find(|m| m.id == *marker_id)
                .ok_or(TransientSchedulerError::MarkerNotFound {
                    marker_id: marker_id.get(),
                })?;
            marker.locked = *locked;
        }
        WarpCommand::SetAnchorLocked { anchor_id, locked } => {
            list.set_anchor_locked(*anchor_id, *locked)?;
        }
        WarpCommand::SetPreserveTransient {
            marker_id,
            preserve,
        } => {
            let marker = list
                .markers
                .iter_mut()
                .find(|m| m.id == *marker_id)
                .ok_or(TransientSchedulerError::MarkerNotFound {
                    marker_id: marker_id.get(),
                })?;
            marker.preserve_transient = *preserve;
        }
        WarpCommand::ReplaceAnchors { anchors } => {
            list.anchors = anchors.clone();
            let valid_ids: BTreeSet<TransientAnchorId> =
                list.anchors.iter().map(|a| a.id).collect();
            for marker in &mut list.markers {
                if let Some(aid) = marker.anchor_id
                    && !valid_ids.contains(&aid)
                {
                    marker.anchor_id = None;
                }
            }
        }
        WarpCommand::ApplyDeduplication { min_spacing_frames } => {
            list.anchors = deduplicate_anchors(&list.anchors, *min_spacing_frames);
            let valid_ids: BTreeSet<TransientAnchorId> =
                list.anchors.iter().map(|a| a.id).collect();
            for marker in &mut list.markers {
                if let Some(aid) = marker.anchor_id
                    && !valid_ids.contains(&aid)
                {
                    marker.anchor_id = None;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
