use crate::freeze::FreezeAssetMeta;

use super::{BounceDeterminismProof, BounceQueueError};

pub const MAX_RT_OFFLINE_ABS_DIFF: f32 = 1e-6;

pub fn verify_bounce_determinism_proof(
    expected_job_id: u64,
    proof: &BounceDeterminismProof,
) -> Result<(), BounceQueueError> {
    if proof.job_id != expected_job_id {
        return Err(BounceQueueError::ProofJobIdMismatch {
            expected_job_id,
            proof_job_id: proof.job_id,
        });
    }
    if !proof.control_room_bypass_verified {
        return Err(BounceQueueError::ControlRoomBypassNotVerified);
    }
    if !FreezeAssetMeta::is_valid_sha256_hex(&proof.output_sha256_hex) {
        return Err(BounceQueueError::InvalidSha256Hex);
    }
    if !proof.rt_offline_max_abs_diff.is_finite() || proof.rt_offline_max_abs_diff < 0.0 {
        return Err(BounceQueueError::NonFiniteParityValue);
    }
    if proof.rt_offline_max_abs_diff > MAX_RT_OFFLINE_ABS_DIFF {
        return Err(BounceQueueError::DeterminismParityExceeded {
            max_abs_diff: proof.rt_offline_max_abs_diff,
            limit: MAX_RT_OFFLINE_ABS_DIFF,
        });
    }
    Ok(())
}

pub fn compute_rt_offline_max_abs_diff(
    rt_samples: &[f32],
    offline_samples: &[f32],
) -> Result<f32, BounceQueueError> {
    if rt_samples.len() != offline_samples.len() {
        return Err(BounceQueueError::InvalidSpec(format!(
            "sample buffer length mismatch: rt={} offline={}",
            rt_samples.len(),
            offline_samples.len()
        )));
    }
    let mut max_diff = 0.0_f32;
    for (&rt, &off) in rt_samples.iter().zip(offline_samples.iter()) {
        if !rt.is_finite() || !off.is_finite() {
            return Err(BounceQueueError::NonFiniteParityValue);
        }
        let diff = (rt - off).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    Ok(max_diff)
}
