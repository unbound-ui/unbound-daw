use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::RenderSeed;

use super::bs1770_meter::{Bs1770Measurement, measure_bs1770_4};
use super::codec_predictor::{CodecClipPrediction, predict_lossy_codec_clipping};
use super::platforms::{
    CodecClipRiskLevel, DeliveryPlatform, all_delivery_platforms, platform_target_spec,
};
use super::true_peak_4x::{
    OversampledTruePeakDetector, TRUE_PEAK_GROUP_DELAY_SAMPLES, dbtp_to_linear, linear_peak_to_dbtp,
};
use super::{ComplianceDspError, validate_stereo_input};

const RED_BOOK_FPS: u64 = 75;
const STREAMING_VIOLATION_CEILING_DBTP: f64 = -1.0;
const VIOLATION_MERGE_WINDOW_SECS: f64 = 0.25;
const DC_OFFSET_WARN_LINEAR: f64 = 0.003_162_277_660_168_379_4;
const PHASE_WINDOW_SECS: f64 = 0.20;
const PHASE_MIN_DURATION_SECS: f64 = 0.15;
const PHASE_INVERSION_THRESHOLD: f64 = -0.25;
const PHASE_LOCAL_REFINE_WINDOW: usize = 16;
const EDGE_CLICK_WINDOW_SECS: f64 = 0.005;
const EDGE_CLICK_STEP_THRESHOLD: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlatformComplianceStatus {
    Pass,
    Warn,
    Fail,
}

impl PlatformComplianceStatus {
    pub const fn display_name_zh_cn(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "告警",
            Self::Fail => "未通过",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlatformComplianceEval {
    pub platform: DeliveryPlatform,
    pub status: PlatformComplianceStatus,
    pub target_lufs: f64,
    pub measured_lufs: f64,
    pub loudness_delta_lu: f64,
    pub normalized_gain_db: f64,
    pub post_norm_true_peak_dbtp: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub codec_prediction: CodecClipPrediction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum QcChannel {
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MsfTimecode {
    pub minutes: u16,
    pub seconds: u8,
    pub frames: u8,
}

impl MsfTimecode {
    pub fn from_sample_frame(sample_frame: u64, sample_rate_hz: u32) -> Self {
        let sr = u64::from(sample_rate_hz.max(1));
        let total_cd_frames = (sample_frame.saturating_mul(RED_BOOK_FPS)) / sr;
        let frames = (total_cd_frames % RED_BOOK_FPS) as u8;
        let total_seconds = total_cd_frames / RED_BOOK_FPS;
        let seconds = (total_seconds % 60) as u8;
        let minutes = (total_seconds / 60).min(u64::from(u16::MAX)) as u16;
        Self {
            minutes,
            seconds,
            frames,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TruePeakViolationEvent {
    pub sample_frame: u64,
    pub timecode: MsfTimecode,
    pub channel: QcChannel,
    pub peak_dbtp: f64,
    pub duration_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhaseInversionRegion {
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_timecode: MsfTimecode,
    pub min_correlation: f64,
    pub mono_cancellation_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EdgeClickPosition {
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EdgeClickWarning {
    pub position: EdgeClickPosition,
    pub sample_frame: u64,
    pub max_step_amplitude: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasterQcScanResult {
    pub loudness: Bs1770Measurement,
    pub platform_results: BTreeMap<DeliveryPlatform, PlatformComplianceEval>,
    pub true_peak_violations: Vec<TruePeakViolationEvent>,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
    pub dc_offset_alert: bool,
    pub phase_inversion_regions: Vec<PhaseInversionRegion>,
    pub edge_click_warnings: Vec<EdgeClickWarning>,
}

fn scan_true_peak_violations(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
) -> Vec<TruePeakViolationEvent> {
    let ceiling_lin = dbtp_to_linear(STREAMING_VIOLATION_CEILING_DBTP);
    let merge_gap =
        ((f64::from(sample_rate_hz) * VIOLATION_MERGE_WINDOW_SECS).round() as u64).max(1);
    let mut detector = OversampledTruePeakDetector::new();
    let mut events: Vec<TruePeakViolationEvent> = Vec::new();
    let mut last_event_end: u64 = 0;

    let total_len = left.len();
    for i in 0..(total_len + TRUE_PEAK_GROUP_DELAY_SAMPLES) {
        let l = if i < total_len { left[i] } else { 0.0 };
        let r = if i < total_len { right[i] } else { 0.0 };
        let (pl, pr) = detector.process_frame_stereo(l, r);
        let peak = pl.max(pr);
        if peak <= ceiling_lin {
            continue;
        }
        let aligned_frame = (i.saturating_sub(TRUE_PEAK_GROUP_DELAY_SAMPLES))
            .min(total_len.saturating_sub(1)) as u64;
        let peak_dbtp = linear_peak_to_dbtp(peak);
        let channel = match (pl > ceiling_lin, pr > ceiling_lin) {
            (true, true) => QcChannel::Both,
            (true, false) => QcChannel::Left,
            _ => QcChannel::Right,
        };

        if let Some(last) = events.last_mut()
            && aligned_frame.saturating_sub(last_event_end) <= merge_gap
        {
            if peak_dbtp > last.peak_dbtp {
                last.peak_dbtp = peak_dbtp;
                last.sample_frame = aligned_frame;
                last.timecode = MsfTimecode::from_sample_frame(aligned_frame, sample_rate_hz);
                last.channel = channel;
            }
            last.duration_frames = last
                .duration_frames
                .saturating_add(aligned_frame.saturating_sub(last_event_end).max(1));
            last_event_end = aligned_frame;
            continue;
        }

        last_event_end = aligned_frame;
        events.push(TruePeakViolationEvent {
            sample_frame: aligned_frame,
            timecode: MsfTimecode::from_sample_frame(aligned_frame, sample_rate_hz),
            channel,
            peak_dbtp,
            duration_frames: 1,
        });
    }

    events
}

fn scan_dc_offset(left: &[f64], right: &[f64], sample_rate_hz: u32) -> (f64, f64, bool) {
    let n = left.len();
    let mut sum_l = 0.0_f64;
    let mut sum_r = 0.0_f64;
    for (&l, &r) in left.iter().zip(right.iter()) {
        if l.is_finite() {
            sum_l += l;
        }
        if r.is_finite() {
            sum_r += r;
        }
    }
    let dc_l = sum_l / (n as f64);
    let dc_r = sum_r / (n as f64);

    let mut max_abs_dc = dc_l.abs().max(dc_r.abs());
    let win = (sample_rate_hz as usize).max(1).min(n);
    if win < n {
        let mut w_l = 0.0_f64;
        let mut w_r = 0.0_f64;
        for i in 0..win {
            if left[i].is_finite() {
                w_l += left[i];
            }
            if right[i].is_finite() {
                w_r += right[i];
            }
        }
        max_abs_dc = max_abs_dc.max((w_l / (win as f64)).abs().max((w_r / (win as f64)).abs()));
        for i in win..n {
            if left[i].is_finite() {
                w_l += left[i];
            }
            if left[i - win].is_finite() {
                w_l -= left[i - win];
            }
            if right[i].is_finite() {
                w_r += right[i];
            }
            if right[i - win].is_finite() {
                w_r -= right[i - win];
            }
            let cur = (w_l / (win as f64)).abs().max((w_r / (win as f64)).abs());
            if cur > max_abs_dc {
                max_abs_dc = cur;
            }
        }
    }

    (dc_l, dc_r, max_abs_dc > DC_OFFSET_WARN_LINEAR)
}

fn local_correlation(left: &[f64], right: &[f64], start: usize, len: usize) -> f64 {
    let end = (start + len).min(left.len());
    if end <= start {
        return 0.0;
    }
    let mut sum_lr = 0.0_f64;
    let mut sum_ll = 0.0_f64;
    let mut sum_rr = 0.0_f64;
    for i in start..end {
        let l = if left[i].is_finite() { left[i] } else { 0.0 };
        let r = if right[i].is_finite() { right[i] } else { 0.0 };
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
    }
    let denom = (sum_ll * sum_rr).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (sum_lr / denom).clamp(-1.0, 1.0)
    }
}

fn scan_phase_inversions(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
) -> Vec<PhaseInversionRegion> {
    let n = left.len();
    let win = ((f64::from(sample_rate_hz) * PHASE_WINDOW_SECS).round() as usize).max(16);
    let min_dur = ((f64::from(sample_rate_hz) * PHASE_MIN_DURATION_SECS).round() as usize).max(16);
    if n < min_dur {
        return Vec::new();
    }
    let eff_win = win.min(n);

    let mut pref_lr = vec![0.0_f64; n + 1];
    let mut pref_ll = vec![0.0_f64; n + 1];
    let mut pref_rr = vec![0.0_f64; n + 1];
    let mut pref_mono = vec![0.0_f64; n + 1];
    for i in 0..n {
        let l = if left[i].is_finite() { left[i] } else { 0.0 };
        let r = if right[i].is_finite() { right[i] } else { 0.0 };
        let m = 0.5 * (l + r);
        pref_lr[i + 1] = pref_lr[i] + l * r;
        pref_ll[i + 1] = pref_ll[i] + l * l;
        pref_rr[i + 1] = pref_rr[i] + r * r;
        pref_mono[i + 1] = pref_mono[i] + m * m;
    }

    let step = ((f64::from(sample_rate_hz) * 0.01).round() as usize).max(1);
    let mut regions = Vec::new();
    let mut in_region = false;
    let mut coarse_start = 0_usize;
    let mut coarse_end = 0_usize;
    let mut min_corr = 1.0_f64;

    let mut idx = 0_usize;
    while idx + eff_win <= n {
        let end = idx + eff_win;
        let slr = pref_lr[end] - pref_lr[idx];
        let sll = pref_ll[end] - pref_ll[idx];
        let srr = pref_rr[end] - pref_rr[idx];
        let denom = (sll * srr).sqrt();
        let corr = if denom > 1e-12 {
            (slr / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        };

        if corr < PHASE_INVERSION_THRESHOLD {
            if !in_region {
                in_region = true;
                coarse_start = idx;
                min_corr = corr;
            } else if corr < min_corr {
                min_corr = corr;
            }
            coarse_end = end;
        } else if in_region {
            push_refined_phase_region(
                left,
                right,
                &pref_ll,
                &pref_rr,
                &pref_mono,
                coarse_start,
                coarse_end,
                min_corr,
                min_dur,
                sample_rate_hz,
                &mut regions,
            );
            in_region = false;
            min_corr = 1.0;
        }
        idx += step;
    }

    if in_region {
        push_refined_phase_region(
            left,
            right,
            &pref_ll,
            &pref_rr,
            &pref_mono,
            coarse_start,
            coarse_end,
            min_corr,
            min_dur,
            sample_rate_hz,
            &mut regions,
        );
    }

    regions
}

#[allow(clippy::too_many_arguments)]
fn push_refined_phase_region(
    left: &[f64],
    right: &[f64],
    pref_ll: &[f64],
    pref_rr: &[f64],
    pref_mono: &[f64],
    coarse_start: usize,
    coarse_end: usize,
    min_corr: f64,
    min_dur: usize,
    sample_rate_hz: u32,
    regions: &mut Vec<PhaseInversionRegion>,
) {
    let n = left.len();
    let mut start = coarse_start;
    while start + PHASE_LOCAL_REFINE_WINDOW <= coarse_end
        && local_correlation(left, right, start, PHASE_LOCAL_REFINE_WINDOW)
            >= PHASE_INVERSION_THRESHOLD
    {
        start += 1;
    }
    let mut end = coarse_end.min(n);
    while end > start + PHASE_LOCAL_REFINE_WINDOW
        && local_correlation(
            left,
            right,
            end - PHASE_LOCAL_REFINE_WINDOW,
            PHASE_LOCAL_REFINE_WINDOW,
        ) >= PHASE_INVERSION_THRESHOLD
    {
        end -= 1;
    }

    if end.saturating_sub(start) < min_dur {
        return;
    }

    let len_f = (end - start) as f64;
    let rms_l = ((pref_ll[end] - pref_ll[start]) / len_f).max(0.0).sqrt();
    let rms_r = ((pref_rr[end] - pref_rr[start]) / len_f).max(0.0).sqrt();
    let rms_mono = ((pref_mono[end] - pref_mono[start]) / len_f)
        .max(0.0)
        .sqrt();
    let ref_rms = rms_l.max(rms_r);
    let mono_cancellation_db = if ref_rms > 1e-12 {
        let ratio = (rms_mono / ref_rms).max(1e-6);
        (20.0 * ratio.log10()).min(0.0)
    } else {
        0.0
    };

    regions.push(PhaseInversionRegion {
        start_frame: start as u64,
        end_frame: end as u64,
        start_timecode: MsfTimecode::from_sample_frame(start as u64, sample_rate_hz),
        min_correlation: min_corr,
        mono_cancellation_db,
    });
}

fn scan_edge_clicks(left: &[f64], right: &[f64], sample_rate_hz: u32) -> Vec<EdgeClickWarning> {
    let n = left.len();
    let edge_frames = ((f64::from(sample_rate_hz) * EDGE_CLICK_WINDOW_SECS).round() as usize)
        .max(1)
        .min(n);
    let mut warnings = Vec::new();

    let mut max_start = left[0].abs().max(right[0].abs());
    let mut start_frame = 0_usize;
    for i in 1..edge_frames {
        let step_l = (left[i] - left[i - 1]).abs();
        let step_r = (right[i] - right[i - 1]).abs();
        let step = step_l.max(step_r);
        if step > max_start {
            max_start = step;
            start_frame = i;
        }
    }
    if max_start > EDGE_CLICK_STEP_THRESHOLD {
        warnings.push(EdgeClickWarning {
            position: EdgeClickPosition::Start,
            sample_frame: start_frame as u64,
            max_step_amplitude: max_start,
        });
    }

    let tail_start = n.saturating_sub(edge_frames);
    let mut max_end = left[n - 1].abs().max(right[n - 1].abs());
    let mut end_frame = n - 1;
    for i in (tail_start + 1)..n {
        let step_l = (left[i] - left[i - 1]).abs();
        let step_r = (right[i] - right[i - 1]).abs();
        let step = step_l.max(step_r);
        if step > max_end {
            max_end = step;
            end_frame = i;
        }
    }
    if max_end > EDGE_CLICK_STEP_THRESHOLD {
        warnings.push(EdgeClickWarning {
            position: EdgeClickPosition::End,
            sample_frame: end_frame as u64,
            max_step_amplitude: max_end,
        });
    }

    warnings
}

pub fn scan_master_compliance(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
    seed: RenderSeed,
) -> Result<MasterQcScanResult, ComplianceDspError> {
    validate_stereo_input(left, right, sample_rate_hz)?;
    let loudness = measure_bs1770_4(left, right, sample_rate_hz)?;

    let mut platform_results = BTreeMap::new();
    for platform in all_delivery_platforms() {
        let spec = platform_target_spec(platform);
        let codec_prediction =
            predict_lossy_codec_clipping(left, right, sample_rate_hz, platform, seed)?;
        let loudness_delta_lu = loudness.integrated_lufs - spec.target_lufs;
        let status = if codec_prediction.post_norm_true_peak_dbtp > spec.true_peak_ceiling_dbtp
            || codec_prediction.risk_level == CodecClipRiskLevel::CodecClipRisk
            || (platform == DeliveryPlatform::EbuR128Broadcast
                && loudness_delta_lu.abs() > spec.tolerance_lu * 2.0)
        {
            PlatformComplianceStatus::Fail
        } else if codec_prediction.risk_level == CodecClipRiskLevel::HeadroomTight
            || (platform != DeliveryPlatform::ClubCd && loudness_delta_lu.abs() > spec.tolerance_lu)
        {
            PlatformComplianceStatus::Warn
        } else {
            PlatformComplianceStatus::Pass
        };

        platform_results.insert(
            platform,
            PlatformComplianceEval {
                platform,
                status,
                target_lufs: spec.target_lufs,
                measured_lufs: loudness.integrated_lufs,
                loudness_delta_lu,
                normalized_gain_db: codec_prediction.normalized_gain_db,
                post_norm_true_peak_dbtp: codec_prediction.post_norm_true_peak_dbtp,
                true_peak_ceiling_dbtp: spec.true_peak_ceiling_dbtp,
                codec_prediction,
            },
        );
    }

    let true_peak_violations = scan_true_peak_violations(left, right, sample_rate_hz);
    let (dc_offset_l, dc_offset_r, dc_offset_alert) = scan_dc_offset(left, right, sample_rate_hz);
    let phase_inversion_regions = scan_phase_inversions(left, right, sample_rate_hz);
    let edge_click_warnings = scan_edge_clicks(left, right, sample_rate_hz);

    Ok(MasterQcScanResult {
        loudness,
        platform_results,
        true_peak_violations,
        dc_offset_l,
        dc_offset_r,
        dc_offset_alert,
        phase_inversion_regions,
        edge_click_warnings,
    })
}
