use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MIN_RATE: f64 = 0.25;
const DEFAULT_MAX_RATE: f64 = 4.0;
const DEFAULT_MAX_SEMITONES: f64 = 24.0;
const SEMITONES_PER_OCTAVE: f64 = 12.0;
const CENTS_PER_SEMITONE: f64 = 100.0;
const NEUTRAL_RATE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VarispeedMode {
    Off,
    TapeCoupled,
    SpeedOnly,
    PitchOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VarispeedError {
    InvalidRate,
    RateOutOfRange { min: f64, max: f64, actual: f64 },
    SemitonesOutOfRange { max_abs: f64, actual: f64 },
    InvalidBpm,
    InvalidSampleRate,
    InvalidTransientThreshold,
    InvalidWindowFrames,
    InvalidBounds,
    DuplicateTrackId(u64),
    TrackNotFound(u64),
    MarkerOutOfOrder { track_id: u64, frame: u64 },
    InvalidMarkerStrength { marker_id: u64 },
    InvalidDuration,
}

impl fmt::Display for VarispeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRate => write!(f, "变速比例必须为有限正数"),
            Self::RateOutOfRange { min, max, actual } => {
                write!(f, "变速比例 {actual:.4} 超出允许范围 [{min:.4}, {max:.4}]")
            }
            Self::SemitonesOutOfRange { max_abs, actual } => {
                write!(
                    f,
                    "音高偏移 {actual:.2} 半音超出允许范围 [-{max_abs:.2}, {max_abs:.2}]"
                )
            }
            Self::InvalidBpm => write!(f, "基准速度必须为有限正数"),
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidTransientThreshold => write!(f, "瞬态保护阈值必须在 0.0 到 1.0 之间"),
            Self::InvalidWindowFrames => write!(f, "瞬态保护窗口帧数必须大于零"),
            Self::InvalidBounds => write!(f, "变速比例上下界无效"),
            Self::DuplicateTrackId(id) => write!(f, "轨道编号 {id} 已存在"),
            Self::TrackNotFound(id) => write!(f, "未找到轨道编号 {id}"),
            Self::MarkerOutOfOrder { track_id, frame } => {
                write!(f, "轨道 {track_id} 的瞬态标记帧位置 {frame} 未严格递增")
            }
            Self::InvalidMarkerStrength { marker_id } => {
                write!(f, "瞬态标记 {marker_id} 的强度必须在 0.0 到 1.0 之间")
            }
            Self::InvalidDuration => write!(f, "片段时长帧数必须大于零"),
        }
    }
}

impl std::error::Error for VarispeedError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientProtectionConfig {
    pub enabled: bool,
    pub sensitivity: f64,
    pub attack_preserve_frames: u32,
    pub min_spacing_frames: u32,
    pub crossfade_frames: u32,
    pub high_speed_clamp_ratio: f64,
}

impl Default for TransientProtectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sensitivity: 0.35,
            attack_preserve_frames: 256,
            min_spacing_frames: 512,
            crossfade_frames: 64,
            high_speed_clamp_ratio: 0.5,
        }
    }
}

impl TransientProtectionConfig {
    pub fn validate(&self) -> Result<(), VarispeedError> {
        if !self.sensitivity.is_finite() || self.sensitivity < 0.0 || self.sensitivity > 1.0 {
            return Err(VarispeedError::InvalidTransientThreshold);
        }
        if !self.high_speed_clamp_ratio.is_finite()
            || self.high_speed_clamp_ratio <= 0.0
            || self.high_speed_clamp_ratio > 1.0
        {
            return Err(VarispeedError::InvalidTransientThreshold);
        }
        if self.attack_preserve_frames == 0 {
            return Err(VarispeedError::InvalidWindowFrames);
        }
        Ok(())
    }

    pub fn effective_attack_frames(&self, rate: f64) -> Result<u32, VarispeedError> {
        validate_positive_finite(rate, VarispeedError::InvalidRate)?;
        self.validate()?;
        if !self.enabled {
            return Ok(0);
        }
        let scale = if rate > NEUTRAL_RATE {
            (NEUTRAL_RATE / rate).max(self.high_speed_clamp_ratio)
        } else {
            NEUTRAL_RATE
        };
        let frames = (self.attack_preserve_frames as f64 * scale).round();
        Ok(frames.max(1.0) as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientMarker {
    pub id: u64,
    pub position_frames: u64,
    pub strength: f64,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientProtectionSpan {
    pub marker_id: u64,
    pub start_frame: u64,
    pub peak_frame: u64,
    pub end_frame: u64,
    pub preserved_attack_frames: u32,
    pub fade_frames: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoupledTempoPitch {
    pub mode: VarispeedMode,
    pub rate: f64,
    pub semitones: f64,
    pub cents: f64,
    pub effective_bpm: f64,
    pub effective_sample_rate: f64,
    pub duration_scale: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackVarispeedState {
    pub track_id: u64,
    pub bypass_couple: bool,
    pub markers: Vec<TransientMarker>,
    pub last_applied_rate: f64,
    pub protected_span_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarispeedSessionSpec {
    base_bpm: f64,
    sample_rate: u32,
    min_rate: f64,
    max_rate: f64,
    max_semitones: f64,
    mode: VarispeedMode,
    rate: f64,
    semitones: f64,
    tracks: BTreeMap<u64, TrackVarispeedState>,
    pinned_tracks: BTreeSet<u64>,
}

impl VarispeedSessionSpec {
    pub fn new(base_bpm: f64, sample_rate: u32) -> Result<Self, VarispeedError> {
        validate_positive_finite(base_bpm, VarispeedError::InvalidBpm)?;
        if sample_rate == 0 {
            return Err(VarispeedError::InvalidSampleRate);
        }
        Ok(Self {
            base_bpm,
            sample_rate,
            min_rate: DEFAULT_MIN_RATE,
            max_rate: DEFAULT_MAX_RATE,
            max_semitones: DEFAULT_MAX_SEMITONES,
            mode: VarispeedMode::Off,
            rate: NEUTRAL_RATE,
            semitones: 0.0,
            tracks: BTreeMap::new(),
            pinned_tracks: BTreeSet::new(),
        })
    }

    pub fn with_rate_bounds(
        mut self,
        min_rate: f64,
        max_rate: f64,
    ) -> Result<Self, VarispeedError> {
        validate_positive_finite(min_rate, VarispeedError::InvalidBounds)?;
        validate_positive_finite(max_rate, VarispeedError::InvalidBounds)?;
        if min_rate >= max_rate || min_rate > NEUTRAL_RATE || max_rate < NEUTRAL_RATE {
            return Err(VarispeedError::InvalidBounds);
        }
        self.min_rate = min_rate;
        self.max_rate = max_rate;
        self.max_semitones =
            (max_rate.log2().abs().max(min_rate.log2().abs())) * SEMITONES_PER_OCTAVE;
        Ok(self)
    }

    pub fn set_mode_and_rate(
        &mut self,
        mode: VarispeedMode,
        rate: f64,
    ) -> Result<CoupledTempoPitch, VarispeedError> {
        validate_positive_finite(rate, VarispeedError::InvalidRate)?;
        if rate < self.min_rate || rate > self.max_rate {
            return Err(VarispeedError::RateOutOfRange {
                min: self.min_rate,
                max: self.max_rate,
                actual: rate,
            });
        }
        self.mode = mode;
        match mode {
            VarispeedMode::Off => {
                self.rate = NEUTRAL_RATE;
                self.semitones = 0.0;
            }
            VarispeedMode::TapeCoupled => {
                self.rate = rate;
                self.semitones = rate_to_semitones(rate)?;
            }
            VarispeedMode::SpeedOnly => {
                self.rate = rate;
                self.semitones = 0.0;
            }
            VarispeedMode::PitchOnly => {
                self.rate = NEUTRAL_RATE;
                self.semitones = rate_to_semitones(rate)?;
            }
        }
        Ok(self.snapshot())
    }

    pub fn set_semitones(&mut self, semitones: f64) -> Result<CoupledTempoPitch, VarispeedError> {
        if !semitones.is_finite() || semitones.abs() > self.max_semitones {
            return Err(VarispeedError::SemitonesOutOfRange {
                max_abs: self.max_semitones,
                actual: semitones,
            });
        }
        let rate = semitones_to_rate(semitones)?;
        if rate < self.min_rate || rate > self.max_rate {
            return Err(VarispeedError::RateOutOfRange {
                min: self.min_rate,
                max: self.max_rate,
                actual: rate,
            });
        }
        self.mode = VarispeedMode::TapeCoupled;
        self.rate = rate;
        self.semitones = semitones;
        Ok(self.snapshot())
    }

    pub fn reset(&mut self) -> CoupledTempoPitch {
        self.mode = VarispeedMode::Off;
        self.rate = NEUTRAL_RATE;
        self.semitones = 0.0;
        self.snapshot()
    }

    pub fn snapshot(&self) -> CoupledTempoPitch {
        let effective_rate = match self.mode {
            VarispeedMode::Off | VarispeedMode::PitchOnly => NEUTRAL_RATE,
            VarispeedMode::TapeCoupled | VarispeedMode::SpeedOnly => self.rate,
        };
        let effective_semitones = match self.mode {
            VarispeedMode::Off | VarispeedMode::SpeedOnly => 0.0,
            VarispeedMode::TapeCoupled | VarispeedMode::PitchOnly => self.semitones,
        };
        CoupledTempoPitch {
            mode: self.mode,
            rate: effective_rate,
            semitones: effective_semitones,
            cents: effective_semitones * CENTS_PER_SEMITONE,
            effective_bpm: self.base_bpm * effective_rate,
            effective_sample_rate: self.sample_rate as f64 * effective_rate,
            duration_scale: NEUTRAL_RATE / effective_rate,
        }
    }

    pub fn is_tape_coupled(&self) -> bool {
        self.mode == VarispeedMode::TapeCoupled
    }

    pub fn register_track(
        &mut self,
        track_id: u64,
        bypass_couple: bool,
    ) -> Result<(), VarispeedError> {
        if self.tracks.contains_key(&track_id) {
            return Err(VarispeedError::DuplicateTrackId(track_id));
        }
        self.tracks.insert(
            track_id,
            TrackVarispeedState {
                track_id,
                bypass_couple,
                markers: Vec::new(),
                last_applied_rate: NEUTRAL_RATE,
                protected_span_count: 0,
            },
        );
        Ok(())
    }

    pub fn set_track_bypass(&mut self, track_id: u64, bypass: bool) -> Result<(), VarispeedError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VarispeedError::TrackNotFound(track_id))?;
        track.bypass_couple = bypass;
        Ok(())
    }

    pub fn pin_transient_track(&mut self, track_id: u64) -> Result<(), VarispeedError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(VarispeedError::TrackNotFound(track_id));
        }
        self.pinned_tracks.insert(track_id);
        Ok(())
    }

    pub fn unpin_transient_track(&mut self, track_id: u64) -> bool {
        self.pinned_tracks.remove(&track_id)
    }

    pub fn replace_track_markers(
        &mut self,
        track_id: u64,
        markers: Vec<TransientMarker>,
    ) -> Result<(), VarispeedError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(VarispeedError::TrackNotFound(track_id));
        }
        let mut prev_pos: Option<u64> = None;
        for marker in &markers {
            if !marker.strength.is_finite() || marker.strength < 0.0 || marker.strength > 1.0 {
                return Err(VarispeedError::InvalidMarkerStrength {
                    marker_id: marker.id,
                });
            }
            if let Some(prev) = prev_pos {
                if marker.position_frames <= prev {
                    return Err(VarispeedError::MarkerOutOfOrder {
                        track_id,
                        frame: marker.position_frames,
                    });
                }
            }
            prev_pos = Some(marker.position_frames);
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.markers = markers;
        }
        Ok(())
    }

    pub fn evaluate_track_protection(
        &mut self,
        track_id: u64,
        config: TransientProtectionConfig,
    ) -> Result<Vec<TransientProtectionSpan>, VarispeedError> {
        config.validate()?;
        let snap = self.snapshot();
        let is_pinned = self.pinned_tracks.contains(&track_id);
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(VarispeedError::TrackNotFound(track_id))?;

        let applied_rate = if track.bypass_couple {
            NEUTRAL_RATE
        } else {
            snap.rate
        };
        track.last_applied_rate = applied_rate;

        if !config.enabled && !is_pinned {
            track.protected_span_count = 0;
            return Ok(Vec::new());
        }

        let effective_attack = if config.enabled {
            config.effective_attack_frames(applied_rate)?
        } else {
            config.attack_preserve_frames
        };
        let min_spacing = config.min_spacing_frames as u64;
        let fade_cap = config.crossfade_frames;
        let mut spans: Vec<TransientProtectionSpan> = Vec::new();
        let mut last_peak: Option<u64> = None;

        for marker in &track.markers {
            let qualifies = marker.locked || is_pinned || marker.strength >= config.sensitivity;
            if !qualifies {
                continue;
            }
            let timeline_peak = map_source_frame_to_timeline(marker.position_frames, applied_rate)?;
            if let Some(prev_peak) = last_peak {
                if !marker.locked && timeline_peak.saturating_sub(prev_peak) < min_spacing {
                    continue;
                }
            }
            let half_pre = (effective_attack / 4) as u64;
            let raw_start = timeline_peak.saturating_sub(half_pre);
            let start_frame = if let Some(prev_span) = spans.last_mut() {
                if raw_start < prev_span.end_frame {
                    let midpoint =
                        prev_span.peak_frame + (timeline_peak - prev_span.peak_frame) / 2;
                    prev_span.end_frame = prev_span.end_frame.min(midpoint);
                    midpoint
                } else {
                    raw_start
                }
            } else {
                raw_start
            };
            let end_frame = timeline_peak.saturating_add(effective_attack as u64);
            let span_len = end_frame.saturating_sub(start_frame);
            let fade_frames = fade_cap.min((span_len / 2) as u32);
            spans.push(TransientProtectionSpan {
                marker_id: marker.id,
                start_frame,
                peak_frame: timeline_peak,
                end_frame,
                preserved_attack_frames: effective_attack,
                fade_frames,
            });
            last_peak = Some(timeline_peak);
        }

        track.protected_span_count = spans.len();
        Ok(spans)
    }

    pub fn effective_clip_duration_frames(
        &self,
        source_frames: u64,
    ) -> Result<u64, VarispeedError> {
        if source_frames == 0 {
            return Err(VarispeedError::InvalidDuration);
        }
        let snap = self.snapshot();
        map_source_frame_to_timeline(source_frames, snap.rate)
    }

    pub fn track_ids(&self) -> Vec<u64> {
        self.tracks.keys().copied().collect()
    }

    pub fn pinned_tracks(&self) -> BTreeSet<u64> {
        self.pinned_tracks.clone()
    }
}

pub fn rate_to_semitones(rate: f64) -> Result<f64, VarispeedError> {
    validate_positive_finite(rate, VarispeedError::InvalidRate)?;
    Ok(SEMITONES_PER_OCTAVE * rate.log2())
}

pub fn semitones_to_rate(semitones: f64) -> Result<f64, VarispeedError> {
    if !semitones.is_finite() {
        return Err(VarispeedError::SemitonesOutOfRange {
            max_abs: DEFAULT_MAX_SEMITONES,
            actual: semitones,
        });
    }
    let rate = (semitones / SEMITONES_PER_OCTAVE).exp2();
    validate_positive_finite(rate, VarispeedError::InvalidRate)?;
    Ok(rate)
}

pub fn rate_to_cents(rate: f64) -> Result<f64, VarispeedError> {
    let semitones = rate_to_semitones(rate)?;
    Ok(semitones * CENTS_PER_SEMITONE)
}

pub fn map_source_frame_to_timeline(source_frame: u64, rate: f64) -> Result<u64, VarispeedError> {
    validate_positive_finite(rate, VarispeedError::InvalidRate)?;
    let mapped = (source_frame as f64 / rate).round();
    if !mapped.is_finite() || mapped < 0.0 {
        return Err(VarispeedError::InvalidRate);
    }
    Ok(mapped as u64)
}

pub fn map_timeline_frame_to_source(timeline_frame: u64, rate: f64) -> Result<u64, VarispeedError> {
    validate_positive_finite(rate, VarispeedError::InvalidRate)?;
    let mapped = (timeline_frame as f64 * rate).round();
    if !mapped.is_finite() || mapped < 0.0 {
        return Err(VarispeedError::InvalidRate);
    }
    Ok(mapped as u64)
}

fn validate_positive_finite(value: f64, err: VarispeedError) -> Result<(), VarispeedError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
