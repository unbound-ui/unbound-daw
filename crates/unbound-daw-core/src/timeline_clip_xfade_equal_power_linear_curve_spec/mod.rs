use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum CrossfadeError {
    InvalidClipSpan {
        clip_id: u64,
        start: u64,
        end: u64,
    },
    DuplicateClip {
        clip_id: u64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    DuplicateCrossfadeId {
        id: u64,
    },
    DuplicateClipPair {
        left_clip_id: u64,
        right_clip_id: u64,
    },
    NoOverlap {
        left_clip_id: u64,
        right_clip_id: u64,
    },
    InvalidPosition {
        position: f64,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    InvalidConstraint {
        reason: &'static str,
    },
    InvalidRequestedWindow {
        start: u64,
        end: u64,
    },
    WindowTooShort {
        actual: u64,
        min_required: u64,
    },
    SampleOutOfWindow {
        sample: u64,
        start: u64,
        end: u64,
    },
    SymmetryViolated {
        asymmetry_ratio: f64,
        tolerance: f64,
    },
}

impl fmt::Display for CrossfadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidClipSpan {
                clip_id,
                start,
                end,
            } => {
                write!(
                    f,
                    "片段 {} 的时间区间无效：起点 {} 必须小于终点 {}",
                    clip_id, start, end
                )
            }
            Self::DuplicateClip { clip_id } => {
                write!(f, "片段 {} 已注册，不能重复添加", clip_id)
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到片段 {}", clip_id)
            }
            Self::DuplicateCrossfadeId { id } => {
                write!(f, "交叉淡化编号 {} 已存在，不能重复创建", id)
            }
            Self::DuplicateClipPair {
                left_clip_id,
                right_clip_id,
            } => {
                write!(
                    f,
                    "片段对 ({}, {}) 已存在交叉淡化规范",
                    left_clip_id, right_clip_id
                )
            }
            Self::NoOverlap {
                left_clip_id,
                right_clip_id,
            } => {
                write!(
                    f,
                    "片段 {} 与片段 {} 不存在重叠区间",
                    left_clip_id, right_clip_id
                )
            }
            Self::InvalidPosition { position } => {
                write!(
                    f,
                    "归一化曲线位置 {} 无效，必须为 [0.0, 1.0] 内的有限数值",
                    position
                )
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "容差 {} 无效，必须为 [0.0, 1.0] 内的有限数值", tolerance)
            }
            Self::InvalidConstraint { reason } => {
                write!(f, "对称约束参数无效：{}", reason)
            }
            Self::InvalidRequestedWindow { start, end } => {
                write!(f, "请求的淡化区间无效：起点 {} 必须小于终点 {}", start, end)
            }
            Self::WindowTooShort {
                actual,
                min_required,
            } => {
                write!(
                    f,
                    "裁剪后淡化区间长度为 {}，低于最小要求 {}",
                    actual, min_required
                )
            }
            Self::SampleOutOfWindow { sample, start, end } => {
                write!(f, "采样位置 {} 超出淡化区间 [{}, {})", sample, start, end)
            }
            Self::SymmetryViolated {
                asymmetry_ratio,
                tolerance,
            } => {
                write!(
                    f,
                    "淡化区间不对称比例 {:.6} 超出容差 {:.6}",
                    asymmetry_ratio, tolerance
                )
            }
        }
    }
}

impl Error for CrossfadeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurveKind {
    Linear,
    EqualPower,
    SCurve,
}

impl CrossfadeCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPower => "等功率",
            Self::SCurve => "S曲线",
        }
    }

    pub fn gains_at(self, position: f64) -> Result<(f64, f64), CrossfadeError> {
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(CrossfadeError::InvalidPosition { position });
        }
        match self {
            Self::Linear => Ok((1.0 - position, position)),
            Self::EqualPower => {
                let angle = position * core::f64::consts::FRAC_PI_2;
                Ok((angle.cos(), angle.sin()))
            }
            Self::SCurve => {
                let shaped = position * position * (3.0 - 2.0 * position);
                Ok((1.0 - shaped, shaped))
            }
        }
    }

    pub fn energy_sum_at(self, position: f64) -> Result<f64, CrossfadeError> {
        let (fade_out, fade_in) = self.gains_at(position)?;
        Ok(fade_out * fade_out + fade_in * fade_in)
    }

    pub fn amplitude_sum_at(self, position: f64) -> Result<f64, CrossfadeError> {
        let (fade_out, fade_in) = self.gains_at(position)?;
        Ok(fade_out + fade_in)
    }

    pub fn is_symmetric_at(self, position: f64, tolerance: f64) -> Result<bool, CrossfadeError> {
        if !tolerance.is_finite() || !(0.0..=1.0).contains(&tolerance) {
            return Err(CrossfadeError::InvalidTolerance { tolerance });
        }
        let (out_a, in_a) = self.gains_at(position)?;
        let (out_b, in_b) = self.gains_at(1.0 - position)?;
        Ok((out_a - in_b).abs() <= tolerance && (in_a - out_b).abs() <= tolerance)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SymmetryMode {
    SymmetricCenter,
    LeftAnchored,
    RightAnchored,
    FreeWithinOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipSpan {
    pub clip_id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
}

impl ClipSpan {
    pub fn new(clip_id: u64, start_sample: u64, end_sample: u64) -> Result<Self, CrossfadeError> {
        if start_sample >= end_sample {
            return Err(CrossfadeError::InvalidClipSpan {
                clip_id,
                start: start_sample,
                end: end_sample,
            });
        }
        Ok(Self {
            clip_id,
            start_sample,
            end_sample,
        })
    }

    pub fn duration_samples(&self) -> u64 {
        self.end_sample - self.start_sample
    }

    pub fn overlap_with(&self, other: &Self) -> Option<OverlapWindow> {
        let start = self.start_sample.max(other.start_sample);
        let end = self.end_sample.min(other.end_sample);
        if start >= end {
            return None;
        }
        let (left_id, right_id) = if self.start_sample <= other.start_sample {
            (self.clip_id, other.clip_id)
        } else {
            (other.clip_id, self.clip_id)
        };
        Some(OverlapWindow {
            left_clip_id: left_id,
            right_clip_id: right_id,
            start_sample: start,
            end_sample: end,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlapWindow {
    pub left_clip_id: u64,
    pub right_clip_id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
}

impl OverlapWindow {
    pub fn duration_samples(&self) -> u64 {
        self.end_sample - self.start_sample
    }

    pub fn midpoint_sample(&self) -> u64 {
        self.start_sample + (self.end_sample - self.start_sample) / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymmetryConstraint {
    pub mode: SymmetryMode,
    pub min_samples: u64,
    pub max_samples: u64,
    pub ratio_tolerance: f64,
}

impl SymmetryConstraint {
    pub fn validate(&self) -> Result<(), CrossfadeError> {
        if self.min_samples == 0 {
            return Err(CrossfadeError::InvalidConstraint {
                reason: "最小淡化长度必须大于 0",
            });
        }
        if self.max_samples < self.min_samples {
            return Err(CrossfadeError::InvalidConstraint {
                reason: "最大淡化长度不能小于最小淡化长度",
            });
        }
        if !self.ratio_tolerance.is_finite() || !(0.0..=1.0).contains(&self.ratio_tolerance) {
            return Err(CrossfadeError::InvalidConstraint {
                reason: "对称容差必须为 [0.0, 1.0] 内的有限数值",
            });
        }
        Ok(())
    }

    pub fn resolve_window(
        &self,
        overlap: &OverlapWindow,
        requested_start: u64,
        requested_end: u64,
    ) -> Result<TrimmedCrossfadeWindow, CrossfadeError> {
        self.validate()?;
        if requested_start >= requested_end {
            return Err(CrossfadeError::InvalidRequestedWindow {
                start: requested_start,
                end: requested_end,
            });
        }

        let mut start = requested_start.max(overlap.start_sample);
        let mut end = requested_end.min(overlap.end_sample);
        if start >= end {
            return Err(CrossfadeError::WindowTooShort {
                actual: 0,
                min_required: self.min_samples,
            });
        }

        let mut duration = end - start;
        if duration > self.max_samples {
            let excess = duration - self.max_samples;
            match self.mode {
                SymmetryMode::SymmetricCenter => {
                    let trim_left = excess / 2;
                    let trim_right = excess - trim_left;
                    start += trim_left;
                    end -= trim_right;
                }
                SymmetryMode::LeftAnchored => {
                    end = start + self.max_samples;
                }
                SymmetryMode::RightAnchored => {
                    start = end - self.max_samples;
                }
                SymmetryMode::FreeWithinOverlap => {
                    end = start + self.max_samples;
                }
            }
            duration = end - start;
        }

        if self.mode == SymmetryMode::SymmetricCenter {
            let mid = overlap.midpoint_sample();
            let left_span = mid.saturating_sub(start);
            let right_span = end.saturating_sub(mid);
            let balanced_half = left_span.min(right_span);
            if balanced_half > 0 {
                start = mid - balanced_half;
                end = mid + balanced_half;
                duration = end - start;
            }
        }

        if duration < self.min_samples {
            return Err(CrossfadeError::WindowTooShort {
                actual: duration,
                min_required: self.min_samples,
            });
        }

        let mid = overlap.midpoint_sample();
        let left_half_samples = mid.saturating_sub(start);
        let right_half_samples = end.saturating_sub(mid);
        let asymmetry_ratio = if duration == 0 {
            0.0
        } else {
            let diff = left_half_samples.abs_diff(right_half_samples);
            diff as f64 / duration as f64
        };

        if self.mode == SymmetryMode::SymmetricCenter && asymmetry_ratio > self.ratio_tolerance {
            return Err(CrossfadeError::SymmetryViolated {
                asymmetry_ratio,
                tolerance: self.ratio_tolerance,
            });
        }

        Ok(TrimmedCrossfadeWindow {
            start_sample: start,
            end_sample: end,
            clipped_left_samples: start.saturating_sub(requested_start),
            clipped_right_samples: requested_end.saturating_sub(end),
            left_half_samples,
            right_half_samples,
            asymmetry_ratio,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimmedCrossfadeWindow {
    pub start_sample: u64,
    pub end_sample: u64,
    pub clipped_left_samples: u64,
    pub clipped_right_samples: u64,
    pub left_half_samples: u64,
    pub right_half_samples: u64,
    pub asymmetry_ratio: f64,
}

impl TrimmedCrossfadeWindow {
    pub fn duration_samples(&self) -> u64 {
        self.end_sample - self.start_sample
    }

    pub fn is_clipped(&self) -> bool {
        self.clipped_left_samples > 0 || self.clipped_right_samples > 0
    }

    pub fn is_symmetric(&self, tolerance: f64) -> bool {
        tolerance.is_finite() && tolerance >= 0.0 && self.asymmetry_ratio <= tolerance
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeSpec {
    pub id: u64,
    pub left_clip_id: u64,
    pub right_clip_id: u64,
    pub curve: CrossfadeCurveKind,
    pub window: TrimmedCrossfadeWindow,
}

impl CrossfadeSpec {
    pub fn gain_at_sample(&self, sample: u64) -> Result<(f64, f64), CrossfadeError> {
        if sample < self.window.start_sample || sample >= self.window.end_sample {
            return Err(CrossfadeError::SampleOutOfWindow {
                sample,
                start: self.window.start_sample,
                end: self.window.end_sample,
            });
        }
        let duration = self.window.duration_samples();
        let position = if duration <= 1 {
            0.5
        } else {
            (sample - self.window.start_sample) as f64 / (duration - 1) as f64
        };
        self.curve.gains_at(position)
    }
}

#[derive(Debug, Default)]
pub struct CrossfadeRegistry {
    clips: BTreeMap<u64, ClipSpan>,
    crossfades: BTreeMap<u64, CrossfadeSpec>,
    active_pairs: BTreeSet<(u64, u64)>,
    next_auto_id: u64,
}

impl CrossfadeRegistry {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            crossfades: BTreeMap::new(),
            active_pairs: BTreeSet::new(),
            next_auto_id: 1,
        }
    }

    pub fn register_clip(&mut self, clip: ClipSpan) -> Result<(), CrossfadeError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(CrossfadeError::DuplicateClip {
                clip_id: clip.clip_id,
            });
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: u64) -> Option<ClipSpan> {
        let removed = self.clips.remove(&clip_id)?;
        let stale_ids: Vec<u64> = self
            .crossfades
            .iter()
            .filter(|(_, spec)| spec.left_clip_id == clip_id || spec.right_clip_id == clip_id)
            .map(|(id, _)| *id)
            .collect();
        for id in stale_ids {
            if let Some(spec) = self.crossfades.remove(&id) {
                self.active_pairs
                    .remove(&(spec.left_clip_id, spec.right_clip_id));
            }
        }
        Some(removed)
    }

    pub fn detect_overlaps(&self) -> Vec<OverlapWindow> {
        let mut sorted: Vec<&ClipSpan> = self.clips.values().collect();
        sorted.sort_by_key(|clip| (clip.start_sample, clip.end_sample, clip.clip_id));

        let mut overlaps = Vec::new();
        for i in 0..sorted.len() {
            for j in (i + 1)..sorted.len() {
                if sorted[j].start_sample >= sorted[i].end_sample {
                    break;
                }
                if let Some(window) = sorted[i].overlap_with(sorted[j]) {
                    overlaps.push(window);
                }
            }
        }
        overlaps.sort_by_key(|w| (w.start_sample, w.left_clip_id, w.right_clip_id));
        overlaps
    }

    pub fn auto_create_crossfade(
        &mut self,
        id: u64,
        left_clip_id: u64,
        right_clip_id: u64,
        curve: CrossfadeCurveKind,
        constraint: &SymmetryConstraint,
        requested_start: u64,
        requested_end: u64,
    ) -> Result<CrossfadeSpec, CrossfadeError> {
        if self.crossfades.contains_key(&id) {
            return Err(CrossfadeError::DuplicateCrossfadeId { id });
        }
        let left = self
            .clips
            .get(&left_clip_id)
            .ok_or(CrossfadeError::ClipNotFound {
                clip_id: left_clip_id,
            })?;
        let right = self
            .clips
            .get(&right_clip_id)
            .ok_or(CrossfadeError::ClipNotFound {
                clip_id: right_clip_id,
            })?;
        let overlap = left.overlap_with(right).ok_or(CrossfadeError::NoOverlap {
            left_clip_id,
            right_clip_id,
        })?;
        let pair = (overlap.left_clip_id, overlap.right_clip_id);
        if self.active_pairs.contains(&pair) {
            return Err(CrossfadeError::DuplicateClipPair {
                left_clip_id: pair.0,
                right_clip_id: pair.1,
            });
        }
        let window = constraint.resolve_window(&overlap, requested_start, requested_end)?;
        let spec = CrossfadeSpec {
            id,
            left_clip_id: pair.0,
            right_clip_id: pair.1,
            curve,
            window,
        };
        self.crossfades.insert(id, spec);
        self.active_pairs.insert(pair);
        if id >= self.next_auto_id {
            self.next_auto_id = id + 1;
        }
        Ok(spec)
    }

    pub fn auto_create_all(
        &mut self,
        curve: CrossfadeCurveKind,
        constraint: &SymmetryConstraint,
    ) -> Result<Vec<CrossfadeSpec>, CrossfadeError> {
        constraint.validate()?;
        let overlaps = self.detect_overlaps();
        let mut created = Vec::new();
        for overlap in overlaps {
            let pair = (overlap.left_clip_id, overlap.right_clip_id);
            if self.active_pairs.contains(&pair) {
                continue;
            }
            let id = self.next_auto_id;
            let spec = self.auto_create_crossfade(
                id,
                pair.0,
                pair.1,
                curve,
                constraint,
                overlap.start_sample,
                overlap.end_sample,
            )?;
            created.push(spec);
        }
        Ok(created)
    }

    pub fn get_crossfade(&self, id: u64) -> Option<&CrossfadeSpec> {
        self.crossfades.get(&id)
    }

    pub fn list_crossfades(&self) -> Vec<&CrossfadeSpec> {
        self.crossfades.values().collect()
    }

    pub fn clip_pair_exists(&self, left_clip_id: u64, right_clip_id: u64) -> bool {
        self.active_pairs.contains(&(left_clip_id, right_clip_id))
            || self.active_pairs.contains(&(right_clip_id, left_clip_id))
    }
}

#[cfg(test)]
mod tests;
