use super::error::FmAdditiveModelError;
use super::{FM_OPERATOR_COUNT, MSEG_MAX_POINTS, canonical_zero, sanitize_finite_clamp};

pub const MSEG_MIN_POINTS: usize = 2;
pub const MSEG_MAX_TIME_SEC: f32 = 60.0;
pub const MSEG_MIN_TIME_STEP_SEC: f32 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MsegLoopMode {
    OneShot,
    SustainLoop,
    FreeLoop,
}

impl MsegLoopMode {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::OneShot => 0,
            Self::SustainLoop => 1,
            Self::FreeLoop => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MsegPoint {
    pub time_sec: f32,
    pub level: f32,
    pub tension: f32,
}

impl Default for MsegPoint {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MsegTarget {
    OperatorLevel(u8),
    OperatorPitch(u8),
    MatrixDepth { src: u8, dst: u8 },
    AdditiveMix,
    HarmonicPrism,
    FormantShift,
    MasterGain,
}

impl MsegTarget {
    pub fn sanitize(&mut self) {
        let max_idx = (FM_OPERATOR_COUNT - 1) as u8;
        match self {
            Self::OperatorLevel(idx) | Self::OperatorPitch(idx) => {
                *idx = (*idx).min(max_idx);
            }
            Self::MatrixDepth { src, dst } => {
                *src = (*src).min(max_idx);
                *dst = (*dst).min(max_idx);
            }
            Self::AdditiveMix | Self::HarmonicPrism | Self::FormantShift | Self::MasterGain => {}
        }
    }

    pub fn validate(&self, channel: usize) -> Result<(), FmAdditiveModelError> {
        let max_exclusive = FM_OPERATOR_COUNT as u8;
        match *self {
            Self::OperatorLevel(idx) | Self::OperatorPitch(idx) => {
                if idx >= max_exclusive {
                    return Err(FmAdditiveModelError::InvalidOperatorIndex {
                        channel,
                        index: idx,
                        max_exclusive,
                    });
                }
            }
            Self::MatrixDepth { src, dst } => {
                if src >= max_exclusive {
                    return Err(FmAdditiveModelError::InvalidOperatorIndex {
                        channel,
                        index: src,
                        max_exclusive,
                    });
                }
                if dst >= max_exclusive {
                    return Err(FmAdditiveModelError::InvalidOperatorIndex {
                        channel,
                        index: dst,
                        max_exclusive,
                    });
                }
            }
            Self::AdditiveMix | Self::HarmonicPrism | Self::FormantShift | Self::MasterGain => {}
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MsegChannelSpec {
    pub enabled: bool,
    pub loop_mode: MsegLoopMode,
    pub tempo_sync: bool,
    pub point_count: u8,
    pub loop_start_idx: u8,
    pub loop_end_idx: u8,
    pub release_idx: u8,
    pub points: [MsegPoint; MSEG_MAX_POINTS],
    pub target: MsegTarget,
    pub depth: f32,
}

impl Default for MsegChannelSpec {
    fn default() -> Self {
        Self::default_for_channel(0)
    }
}

impl MsegChannelSpec {
    pub fn default_for_channel(channel_idx: usize) -> Self {
        let mut points = [MsegPoint::default(); MSEG_MAX_POINTS];
        points[0] = MsegPoint {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.0,
        };
        points[1] = MsegPoint {
            time_sec: 0.01,
            level: 1.0,
            tension: 0.0,
        };
        points[2] = MsegPoint {
            time_sec: 0.25,
            level: 0.7,
            tension: 0.0,
        };
        points[3] = MsegPoint {
            time_sec: 0.6,
            level: 0.0,
            tension: 0.0,
        };
        let op_idx = (channel_idx % FM_OPERATOR_COUNT) as u8;
        Self {
            enabled: channel_idx == 0,
            loop_mode: MsegLoopMode::OneShot,
            tempo_sync: false,
            point_count: 4,
            loop_start_idx: 1,
            loop_end_idx: 2,
            release_idx: 2,
            points,
            target: MsegTarget::OperatorLevel(op_idx),
            depth: 1.0,
        }
    }

    pub fn sanitize(&mut self) {
        let count = usize::from(self.point_count).clamp(MSEG_MIN_POINTS, MSEG_MAX_POINTS);
        self.point_count = count as u8;
        self.target.sanitize();
        self.depth = sanitize_finite_clamp(self.depth, -1.0, 1.0, 0.0);

        let mut prev_time = 0.0_f32;
        for (idx, point) in self.points.iter_mut().enumerate().take(count) {
            let remaining = (count - 1 - idx) as f32;
            let max_allowed = (MSEG_MAX_TIME_SEC - remaining * MSEG_MIN_TIME_STEP_SEC).max(0.0);
            let min_allowed = if idx == 0 {
                0.0
            } else {
                prev_time + MSEG_MIN_TIME_STEP_SEC
            };
            let raw_time = if point.time_sec.is_finite() {
                point.time_sec
            } else {
                min_allowed
            };
            let clamped_time = if min_allowed <= max_allowed {
                raw_time.clamp(min_allowed, max_allowed)
            } else {
                min_allowed
            };
            point.time_sec = canonical_zero(clamped_time);
            point.level = sanitize_finite_clamp(point.level, 0.0, 1.0, 0.0);
            point.tension = sanitize_finite_clamp(point.tension, -1.0, 1.0, 0.0);
            prev_time = point.time_sec;
        }
        for point in &mut self.points[count..] {
            *point = MsegPoint::default();
        }

        let last_idx = (count - 1) as u8;
        self.loop_start_idx = self.loop_start_idx.min(last_idx);
        self.loop_end_idx = self.loop_end_idx.min(last_idx);
        if self.loop_start_idx > self.loop_end_idx {
            std::mem::swap(&mut self.loop_start_idx, &mut self.loop_end_idx);
        }
        self.release_idx = self.release_idx.min(last_idx);
    }

    pub fn validate(&self, channel: usize) -> Result<(), FmAdditiveModelError> {
        self.target.validate(channel)?;
        if !self.depth.is_finite() {
            return Err(FmAdditiveModelError::NonFiniteParameter {
                field: "mseg.depth",
            });
        }
        let count = usize::from(self.point_count);
        if !(MSEG_MIN_POINTS..=MSEG_MAX_POINTS).contains(&count) {
            return Err(FmAdditiveModelError::InvalidMsegPoints {
                channel,
                reason: format!(
                    "point_count {count} out of range {MSEG_MIN_POINTS}..={MSEG_MAX_POINTS}"
                ),
            });
        }
        for idx in 0..count {
            let pt = self.points[idx];
            if !pt.time_sec.is_finite() || !pt.level.is_finite() || !pt.tension.is_finite() {
                return Err(FmAdditiveModelError::InvalidMsegPoints {
                    channel,
                    reason: format!("point {idx} contains non-finite value"),
                });
            }
            if pt.time_sec < 0.0 {
                return Err(FmAdditiveModelError::InvalidMsegPoints {
                    channel,
                    reason: format!("point {idx} has negative time {}", pt.time_sec),
                });
            }
            if idx > 0 && pt.time_sec <= self.points[idx - 1].time_sec {
                return Err(FmAdditiveModelError::InvalidMsegPoints {
                    channel,
                    reason: format!(
                        "point {idx} time {} is not strictly greater than previous {}",
                        pt.time_sec,
                        self.points[idx - 1].time_sec
                    ),
                });
            }
        }
        let last_idx = (count - 1) as u8;
        if self.loop_start_idx > last_idx || self.loop_end_idx > last_idx {
            return Err(FmAdditiveModelError::InvalidMsegPoints {
                channel,
                reason: format!(
                    "loop indices ({}, {}) exceed last point index {last_idx}",
                    self.loop_start_idx, self.loop_end_idx
                ),
            });
        }
        if self.loop_start_idx > self.loop_end_idx {
            return Err(FmAdditiveModelError::InvalidMsegPoints {
                channel,
                reason: format!(
                    "loop_start_idx {} exceeds loop_end_idx {}",
                    self.loop_start_idx, self.loop_end_idx
                ),
            });
        }
        if self.release_idx > last_idx {
            return Err(FmAdditiveModelError::InvalidMsegPoints {
                channel,
                reason: format!(
                    "release_idx {} exceeds last point index {last_idx}",
                    self.release_idx
                ),
            });
        }
        Ok(())
    }
}
