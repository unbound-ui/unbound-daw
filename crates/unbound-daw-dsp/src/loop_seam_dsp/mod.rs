pub mod error;
pub mod silence_trim;
pub mod xcorr_loop;
pub mod xfade_loop;
pub mod yin_pitch;
pub mod zero_cross;

#[cfg(test)]
mod tests;

pub use error::LoopSeamDspError;
pub use silence_trim::{SilenceTrimBounds, trim_silence_bounds};
pub use xcorr_loop::{
    BestLoopResult, LoopSearchConfig, SeamDiscontinuityMetrics, SeamOverlaySnapshot,
    build_seam_overlay_snapshot, build_seam_overlay_snapshot_with_curve,
    measure_seam_discontinuity,
};
pub use xfade_loop::{
    CrossfadeCurve, EqualPowerLoopReader, bake_loop_region, evaluate_loop_crossfade_gains,
};
pub use yin_pitch::YinPitchResult;
pub use zero_cross::{
    ZeroCrossCandidate, ZeroCrossSlope, find_nearest_zero_crossing,
    find_nearest_zero_crossing_detail, find_nearest_zero_crossing_stereo,
};

pub const MAX_YIN_WINDOW_FRAMES: usize = 4096;
pub const MAX_XCORR_WINDOW_FRAMES: usize = 2048;
pub const SEAM_OVERLAY_PREVIEW_POINTS: usize = 128;
pub const MIN_LOOP_LENGTH_FRAMES: usize = 32;
pub const MIN_CROSSFADE_FRAMES: usize = 16;
pub const DENORMAL_FLOOR_F32: f32 = 1.0e-24;
pub const DENORMAL_FLOOR_F64: f64 = 1.0e-24;

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        value
    }
}

struct LoopSeamBuffers {
    xcorr: xcorr_loop::XcorrScratch,
    yin: yin_pitch::YinScratch,
}

pub struct LoopSeamWorkspace {
    buffers: Box<LoopSeamBuffers>,
}

impl Default for LoopSeamWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl LoopSeamWorkspace {
    pub fn new() -> Self {
        Self {
            buffers: Box::new(LoopSeamBuffers {
                xcorr: xcorr_loop::XcorrScratch::new(),
                yin: yin_pitch::YinScratch::new(),
            }),
        }
    }

    pub fn find_nearest_zero_crossing(
        samples: &[f32],
        target_frame: usize,
        radius_frames: usize,
        slope: ZeroCrossSlope,
    ) -> Result<usize, LoopSeamDspError> {
        zero_cross::find_nearest_zero_crossing(samples, target_frame, radius_frames, slope)
    }

    pub fn find_nearest_zero_crossing_stereo(
        left: &[f32],
        right: &[f32],
        target_frame: usize,
        radius_frames: usize,
        slope: ZeroCrossSlope,
    ) -> Result<ZeroCrossCandidate, LoopSeamDspError> {
        zero_cross::find_nearest_zero_crossing_stereo(
            left,
            right,
            target_frame,
            radius_frames,
            slope,
        )
    }

    pub fn find_best_loop(
        &mut self,
        mono_samples: &[f32],
        cfg: &LoopSearchConfig,
    ) -> Result<BestLoopResult, LoopSeamDspError> {
        xcorr_loop::find_best_loop_mono_with_scratch(&mut self.buffers.xcorr, mono_samples, cfg)
    }

    pub fn find_best_loop_stereo(
        &mut self,
        left: &[f32],
        right: &[f32],
        cfg: &LoopSearchConfig,
    ) -> Result<BestLoopResult, LoopSeamDspError> {
        xcorr_loop::find_best_loop_stereo_with_scratch(&mut self.buffers.xcorr, left, right, cfg)
    }

    pub fn detect_pitch_yin(
        &mut self,
        mono_samples: &[f32],
        sample_rate_hz: f64,
        min_hz: f64,
        max_hz: f64,
    ) -> Result<YinPitchResult, LoopSeamDspError> {
        yin_pitch::detect_pitch_yin_with_scratch(
            &mut self.buffers.yin,
            mono_samples,
            sample_rate_hz,
            min_hz,
            max_hz,
        )
    }

    pub fn trim_silence_bounds(
        mono_samples: &[f32],
        sample_rate_hz: f64,
        head_threshold_db: f32,
        tail_threshold_db: f32,
        lead_in_frames: usize,
    ) -> Result<SilenceTrimBounds, LoopSeamDspError> {
        silence_trim::trim_silence_bounds(
            mono_samples,
            sample_rate_hz,
            head_threshold_db,
            tail_threshold_db,
            lead_in_frames,
        )
    }

    pub fn build_seam_overlay_snapshot(
        mono_samples: &[f32],
        loop_start: usize,
        loop_end: usize,
        crossfade_frames: usize,
    ) -> Result<SeamOverlaySnapshot, LoopSeamDspError> {
        xcorr_loop::build_seam_overlay_snapshot(
            mono_samples,
            loop_start,
            loop_end,
            crossfade_frames,
        )
    }

    pub fn measure_seam_discontinuity(
        mono_samples: &[f32],
        loop_start: usize,
        loop_end: usize,
    ) -> Result<SeamDiscontinuityMetrics, LoopSeamDspError> {
        xcorr_loop::measure_seam_discontinuity(mono_samples, loop_start, loop_end)
    }
}
