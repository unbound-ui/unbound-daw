use serde::{Deserialize, Serialize};

use super::RecordingPipelineError;

pub const MIN_MANUAL_OFFSET_FRAMES: i32 = -4_800;
pub const MAX_MANUAL_OFFSET_FRAMES: i32 = 4_800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordingLatencyConfig {
    pub driver_round_trip_frames: u32,
    pub measured_round_trip_frames: Option<u32>,
    pub manual_offset_frames: i32,
    pub auto_compensate: bool,
}

impl Default for RecordingLatencyConfig {
    fn default() -> Self {
        Self {
            driver_round_trip_frames: 256,
            measured_round_trip_frames: None,
            manual_offset_frames: 0,
            auto_compensate: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatencyCompensationPlan {
    pub effective_offset_frames: i64,
    pub trim_leading_frames: usize,
    pub prepend_silence_frames: usize,
}

impl RecordingLatencyConfig {
    pub fn validate(&self) -> Result<(), RecordingPipelineError> {
        if !(MIN_MANUAL_OFFSET_FRAMES..=MAX_MANUAL_OFFSET_FRAMES)
            .contains(&self.manual_offset_frames)
        {
            return Err(RecordingPipelineError::InvalidManualOffset {
                offset: self.manual_offset_frames,
            });
        }
        Ok(())
    }

    #[must_use]
    pub const fn active_round_trip_frames(&self) -> u32 {
        match self.measured_round_trip_frames {
            Some(measured) => measured,
            None => self.driver_round_trip_frames,
        }
    }

    #[must_use]
    pub const fn compute_effective_offset_frames(&self) -> i64 {
        if !self.auto_compensate {
            return 0;
        }
        (self.active_round_trip_frames() as i64) + (self.manual_offset_frames as i64)
    }

    pub fn build_compensation_plan(
        &self,
        recorded_frames: usize,
    ) -> Result<LatencyCompensationPlan, RecordingPipelineError> {
        self.validate()?;
        let effective = self.compute_effective_offset_frames();
        if effective >= 0 {
            let trim = (effective as usize).min(recorded_frames);
            Ok(LatencyCompensationPlan {
                effective_offset_frames: effective,
                trim_leading_frames: trim,
                prepend_silence_frames: 0,
            })
        } else {
            let prepend = effective.unsigned_abs() as usize;
            Ok(LatencyCompensationPlan {
                effective_offset_frames: effective,
                trim_leading_frames: 0,
                prepend_silence_frames: prepend,
            })
        }
    }
}
