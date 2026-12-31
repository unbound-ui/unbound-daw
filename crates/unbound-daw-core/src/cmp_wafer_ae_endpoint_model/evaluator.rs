use crate::cmp_wafer_ae_endpoint_model::codec::compute_assessment_fingerprint;
use crate::cmp_wafer_ae_endpoint_model::types::{
    CmpAeFeatureFrame, CmpEndpointAssessment, CmpLayerKind, CmpModelError, EndpointState,
};

struct LayerProfile {
    step_threshold: f32,
    approaching_ratio: f32,
    centroid_scale_khz: f32,
    min_steady_rpm: f32,
    wear_factor: f32,
}

const fn layer_profile(layer: CmpLayerKind) -> LayerProfile {
    match layer {
        CmpLayerKind::CopperBulk => LayerProfile {
            step_threshold: 0.35,
            approaching_ratio: 0.60,
            centroid_scale_khz: 18.0,
            min_steady_rpm: 30.0,
            wear_factor: 1.00,
        },
        CmpLayerKind::BarrierTaN => LayerProfile {
            step_threshold: 0.32,
            approaching_ratio: 0.60,
            centroid_scale_khz: 20.0,
            min_steady_rpm: 32.0,
            wear_factor: 1.15,
        },
        CmpLayerKind::ShallowTrenchOxide => LayerProfile {
            step_threshold: 0.30,
            approaching_ratio: 0.58,
            centroid_scale_khz: 15.0,
            min_steady_rpm: 35.0,
            wear_factor: 0.90,
        },
        CmpLayerKind::InterLayerDielectric => LayerProfile {
            step_threshold: 0.31,
            approaching_ratio: 0.60,
            centroid_scale_khz: 16.0,
            min_steady_rpm: 32.0,
            wear_factor: 0.95,
        },
        CmpLayerKind::TungstenPlug => LayerProfile {
            step_threshold: 0.34,
            approaching_ratio: 0.60,
            centroid_scale_khz: 19.0,
            min_steady_rpm: 30.0,
            wear_factor: 1.20,
        },
    }
}

fn validate_frames(frames: &[CmpAeFeatureFrame]) -> Result<(), CmpModelError> {
    if frames.is_empty() {
        return Err(CmpModelError::EmptyFrames);
    }

    let mut prev_ts: Option<u64> = None;
    for (index, frame) in frames.iter().enumerate() {
        if !frame.platen_rpm.is_finite() || frame.platen_rpm < 0.0 {
            return Err(CmpModelError::InvalidPlatenRpm { index });
        }
        if !frame.downforce_psi.is_finite() || frame.downforce_psi <= 0.0 {
            return Err(CmpModelError::InvalidDownforce { index });
        }
        if !frame.ae_rms_norm.is_finite() || frame.ae_rms_norm < 0.0 {
            return Err(CmpModelError::InvalidAeRms { index });
        }
        if !frame.hf_lf_band_ratio.is_finite() || frame.hf_lf_band_ratio < 0.0 {
            return Err(CmpModelError::InvalidBandRatio { index });
        }
        if !frame.spectral_centroid_khz.is_finite() || frame.spectral_centroid_khz < 0.0 {
            return Err(CmpModelError::InvalidSpectralCentroid { index });
        }
        if !frame.kurtosis.is_finite() || frame.kurtosis < 0.0 {
            return Err(CmpModelError::InvalidKurtosis { index });
        }
        if let Some(last) = prev_ts
            && frame.timestamp_ms < last
        {
            return Err(CmpModelError::NonMonotonicTimestamp { index });
        }
        prev_ts = Some(frame.timestamp_ms);
    }

    Ok(())
}

fn composite_step_score(
    frame: &CmpAeFeatureFrame,
    base_rms: f32,
    base_hf: f32,
    base_centroid: f32,
    centroid_scale_khz: f32,
) -> f32 {
    let rms_delta = (frame.ae_rms_norm - base_rms).abs() / base_rms.max(0.05);
    let hf_delta = (frame.hf_lf_band_ratio - base_hf).abs() / base_hf.max(0.10);
    let centroid_delta =
        (frame.spectral_centroid_khz - base_centroid).abs() / centroid_scale_khz.max(1.0);
    0.45 * rms_delta + 0.35 * hf_delta + 0.20 * centroid_delta
}

pub fn evaluate_cmp_endpoint(
    layer: CmpLayerKind,
    frames: &[CmpAeFeatureFrame],
    overpolish_limit_ms: u64,
) -> Result<CmpEndpointAssessment, CmpModelError> {
    if overpolish_limit_ms == 0 {
        return Err(CmpModelError::InvalidOverpolishLimit);
    }
    validate_frames(frames)?;

    let profile = layer_profile(layer);
    let mut steady_indices_count = 0usize;
    let mut base_rms_sum = 0.0_f32;
    let mut base_hf_sum = 0.0_f32;
    let mut base_centroid_sum = 0.0_f32;

    let mut total_bursts = 0_u64;
    let mut max_kurtosis = 0.0_f32;
    let mut pressure_rpm_sum = 0.0_f32;
    let mut severe_abort = false;

    for frame in frames {
        total_bursts = total_bursts.saturating_add(u64::from(frame.scratch_burst_count));
        if frame.kurtosis > max_kurtosis {
            max_kurtosis = frame.kurtosis;
        }
        pressure_rpm_sum += frame.downforce_psi * frame.platen_rpm;

        if frame.scratch_burst_count >= 50
            || (frame.kurtosis >= 25.0 && frame.scratch_burst_count >= 10)
        {
            severe_abort = true;
        }

        if frame.platen_rpm >= profile.min_steady_rpm && steady_indices_count < 3 {
            base_rms_sum += frame.ae_rms_norm;
            base_hf_sum += frame.hf_lf_band_ratio;
            base_centroid_sum += frame.spectral_centroid_khz;
            steady_indices_count += 1;
        }
    }

    let first_ts = frames.first().map_or(0, |f| f.timestamp_ms);
    let last_ts = frames.last().map_or(0, |f| f.timestamp_ms);
    let duration_s = (last_ts.saturating_sub(first_ts) as f32) / 1000.0;
    let avg_pressure_rpm = pressure_rpm_sum / (frames.len() as f32);
    let pad_wear_index =
        ((avg_pressure_rpm * 0.08 + duration_s * 0.45) * profile.wear_factor).clamp(0.0, 100.0);

    if severe_abort {
        let mut assessment = CmpEndpointAssessment {
            layer,
            state: EndpointState::Aborted,
            endpoint_confidence_pct: 0.0,
            overpolish_elapsed_ms: 0,
            scratch_risk_score: 100.0,
            pad_wear_index,
            fingerprint_fnv1a64: 0,
        };
        assessment.fingerprint_fnv1a64 = compute_assessment_fingerprint(&assessment);
        return Ok(assessment);
    }

    if steady_indices_count == 0 {
        let scratch_risk_score =
            ((total_bursts as f32) * 3.0 + (max_kurtosis - 3.0).max(0.0) * 4.0).clamp(0.0, 100.0);
        let mut assessment = CmpEndpointAssessment {
            layer,
            state: EndpointState::RampUp,
            endpoint_confidence_pct: 10.0,
            overpolish_elapsed_ms: 0,
            scratch_risk_score,
            pad_wear_index,
            fingerprint_fnv1a64: 0,
        };
        assessment.fingerprint_fnv1a64 = compute_assessment_fingerprint(&assessment);
        return Ok(assessment);
    }

    let denom = steady_indices_count as f32;
    let base_rms = base_rms_sum / denom;
    let base_hf = base_hf_sum / denom;
    let base_centroid = base_centroid_sum / denom;

    let mut max_step_score = 0.0_f32;
    let mut endpoint_ts: Option<u64> = None;

    for frame in frames {
        if frame.platen_rpm < profile.min_steady_rpm {
            continue;
        }
        let step_score = composite_step_score(
            frame,
            base_rms,
            base_hf,
            base_centroid,
            profile.centroid_scale_khz,
        );
        if step_score > max_step_score {
            max_step_score = step_score;
        }
        if endpoint_ts.is_none() && step_score >= profile.step_threshold {
            endpoint_ts = Some(frame.timestamp_ms);
        }
    }

    let (state, overpolish_elapsed_ms) = match endpoint_ts {
        Some(ts) => {
            let elapsed = last_ts.saturating_sub(ts);
            if elapsed > overpolish_limit_ms {
                (EndpointState::OverpolishWindow, elapsed)
            } else {
                (EndpointState::EndpointReached, elapsed)
            }
        }
        None if max_step_score >= profile.step_threshold * profile.approaching_ratio => {
            (EndpointState::TransitionApproaching, 0)
        }
        None => (EndpointState::SteadyPolish, 0),
    };

    let ratio = max_step_score / profile.step_threshold.max(0.01);
    let endpoint_confidence_pct = match state {
        EndpointState::EndpointReached | EndpointState::OverpolishWindow => {
            (72.0 + (ratio - 1.0).max(0.0) * 18.0).clamp(72.0, 99.5)
        }
        EndpointState::TransitionApproaching => (40.0 + ratio * 30.0).clamp(40.0, 71.0),
        EndpointState::SteadyPolish => (ratio * 35.0).clamp(5.0, 39.0),
        EndpointState::RampUp => 10.0,
        EndpointState::Aborted => 0.0,
    };

    let overpolish_penalty = if overpolish_elapsed_ms > overpolish_limit_ms {
        ((overpolish_elapsed_ms - overpolish_limit_ms) as f32 / (overpolish_limit_ms as f32)) * 25.0
    } else {
        0.0
    };
    let scratch_risk_score =
        ((total_bursts as f32) * 3.0 + (max_kurtosis - 3.0).max(0.0) * 4.0 + overpolish_penalty)
            .clamp(0.0, 100.0);

    let mut assessment = CmpEndpointAssessment {
        layer,
        state,
        endpoint_confidence_pct,
        overpolish_elapsed_ms,
        scratch_risk_score,
        pad_wear_index,
        fingerprint_fnv1a64: 0,
    };
    assessment.fingerprint_fnv1a64 = compute_assessment_fingerprint(&assessment);
    Ok(assessment)
}

pub const fn is_overpolish_exceeded(
    assessment: &CmpEndpointAssessment,
    overpolish_limit_ms: u64,
) -> bool {
    matches!(assessment.state, EndpointState::OverpolishWindow)
        && assessment.overpolish_elapsed_ms > overpolish_limit_ms
}
