use super::types::{
    MultiPeerSyncConfig, MultiPeerSyncError, PeerClockSample, PeerSyncLockState, flush_denormal,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockEstimate {
    pub offset_ms: f32,
    pub rtt_ms: f32,
    pub skew_ppm: Option<f32>,
    pub dt_sec: Option<f32>,
}

pub fn estimate_ntp_clock_offset(
    sample: PeerClockSample,
    prev_local_rx_us: Option<u64>,
    prev_offset_us: Option<f64>,
) -> Result<(ClockEstimate, f64), MultiPeerSyncError> {
    if sample.local_rx_us < sample.local_tx_us || sample.remote_tx_us < sample.remote_rx_us {
        return Err(MultiPeerSyncError::NonMonotonicTimestamp);
    }
    if let Some(prev_rx) = prev_local_rx_us
        && sample.local_rx_us < prev_rx
    {
        return Err(MultiPeerSyncError::NonMonotonicTimestamp);
    }

    let t1 = sample.local_tx_us as i128;
    let t2 = sample.remote_rx_us as i128;
    let t3 = sample.remote_tx_us as i128;
    let t4 = sample.local_rx_us as i128;

    let rtt_us = (t4 - t1) - (t3 - t2);
    if rtt_us < 0 {
        return Err(MultiPeerSyncError::NonMonotonicTimestamp);
    }

    let offset_us = ((t2 - t1) + (t3 - t4)) as f64 * 0.5;
    let rtt_ms = flush_denormal((rtt_us as f64 * 0.001) as f32);
    let offset_ms = flush_denormal((offset_us * 0.001) as f32);

    let (skew_ppm, dt_sec) = match (prev_local_rx_us, prev_offset_us) {
        (Some(prev_rx), Some(prev_off)) if sample.local_rx_us > prev_rx => {
            let dt_us = (sample.local_rx_us - prev_rx) as f64;
            let raw_skew = ((offset_us - prev_off) / dt_us) * 1_000_000.0;
            let dt = (dt_us * 1.0e-6) as f32;
            (Some(flush_denormal(raw_skew as f32)), Some(dt))
        }
        _ => (None, None),
    };

    Ok((
        ClockEstimate {
            offset_ms,
            rtt_ms,
            skew_ppm,
            dt_sec,
        },
        offset_us,
    ))
}

#[derive(Debug, Clone, Copy)]
pub struct PllUpdateOutcome {
    pub integrator_ppm: f32,
    pub drift_ppm: f32,
    pub resample_ratio: f64,
    pub next_state: PeerSyncLockState,
    pub triggered_hard_resync: bool,
}

pub fn update_pi_pll(
    config: &MultiPeerSyncConfig,
    offset_ms: f32,
    prev_integrator_ppm: f32,
    current_state: PeerSyncLockState,
    skew_ppm_hint: Option<f32>,
) -> PllUpdateOutcome {
    let safe_offset = flush_denormal(offset_ms);
    let max_ppm = config.max_drift_ppm;

    if safe_offset.abs() >= config.hard_resync_threshold_ms {
        let ratio =
            (1.0 + (prev_integrator_ppm.clamp(-max_ppm, max_ppm) as f64) * 1.0e-6).clamp(0.5, 2.0);
        return PllUpdateOutcome {
            integrator_ppm: flush_denormal(prev_integrator_ppm.clamp(-max_ppm, max_ppm)),
            drift_ppm: flush_denormal(prev_integrator_ppm.clamp(-max_ppm, max_ppm)),
            resample_ratio: ratio,
            next_state: PeerSyncLockState::HardCatchupFade,
            triggered_hard_resync: true,
        };
    }

    let mut integrator = prev_integrator_ppm + config.integral_gain * safe_offset;
    if let Some(skew) = skew_ppm_hint
        && skew.is_finite()
        && skew.abs() <= max_ppm * 2.0
    {
        integrator += 0.25_f32 * skew;
    }
    integrator = flush_denormal(integrator.clamp(-max_ppm, max_ppm));

    let raw_drift = config.proportional_gain * safe_offset + integrator;
    let drift_ppm = flush_denormal(raw_drift.clamp(-max_ppm, max_ppm));
    let resample_ratio = (1.0 + (drift_ppm as f64) * 1.0e-6).clamp(0.5, 2.0);

    let next_state = if current_state == PeerSyncLockState::HardCatchupFade {
        PeerSyncLockState::HardCatchupFade
    } else if safe_offset.abs() <= config.lock_threshold_ms {
        PeerSyncLockState::Locked
    } else {
        PeerSyncLockState::Acquiring
    };

    PllUpdateOutcome {
        integrator_ppm: integrator,
        drift_ppm,
        resample_ratio,
        next_state,
        triggered_hard_resync: false,
    }
}
