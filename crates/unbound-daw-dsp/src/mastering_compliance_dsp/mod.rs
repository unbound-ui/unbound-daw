pub mod bs1770_meter;
pub mod codec_predictor;
pub mod norm_simulator;
pub mod platforms;
pub mod qc_scanner;
pub mod true_peak_4x;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub use bs1770_meter::{Bs1770Measurement, Bs1770Meter, SILENCE_FLOOR_LUFS, measure_bs1770_4};
pub use codec_predictor::{CodecClipPrediction, predict_lossy_codec_clipping};
pub use norm_simulator::{LiveComplianceMeterSnapshot, PlatformNormSimulator};
pub use platforms::{
    CodecClipRiskLevel, DeliveryPlatform, LossyCodecKind, PlatformTargetSpec,
    all_delivery_platforms, compute_platform_normalization_gain_db, platform_target_spec,
};
pub use qc_scanner::{
    EdgeClickPosition, EdgeClickWarning, MasterQcScanResult, MsfTimecode, PhaseInversionRegion,
    PlatformComplianceEval, PlatformComplianceStatus, QcChannel, TruePeakViolationEvent,
    scan_master_compliance,
};
pub use true_peak_4x::{
    OversampledTruePeakDetector, SILENCE_FLOOR_DBTP, TRUE_PEAK_OVERSAMPLING_FACTOR,
    TRUE_PEAK_TAPS_PER_PHASE, dbtp_to_linear, linear_peak_to_dbtp,
};

pub const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ComplianceDspError {
    #[error("不支持的采样率：{0} Hz")]
    UnsupportedSampleRate(u32),
    #[error("左右声道长度不一致：左声道 {left} 帧，右声道 {right} 帧")]
    ChannelLengthMismatch { left: usize, right: usize },
    #[error("输入音频缓冲区为空")]
    EmptyAudio,
}

pub(crate) fn validate_stereo_input(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
) -> Result<(), ComplianceDspError> {
    if !(MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(ComplianceDspError::UnsupportedSampleRate(sample_rate_hz));
    }
    if left.len() != right.len() {
        return Err(ComplianceDspError::ChannelLengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    if left.is_empty() {
        return Err(ComplianceDspError::EmptyAudio);
    }
    Ok(())
}
