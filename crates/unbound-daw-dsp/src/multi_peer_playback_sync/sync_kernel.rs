use super::lagrange_resampler::read_ring_lagrange4;
use super::pll_clock::{estimate_ntp_clock_offset, update_pi_pll};
use super::types::{
    MIN_RING_FRAMES, MultiPeerSyncConfig, MultiPeerSyncError, PeerClockSample, PeerSyncLockState,
    SyncTelemetrySnapshot, flush_denormal,
};

const INITIAL_READ_OFFSET_FRAMES: usize = 4;

pub struct MultiPeerPlaybackSyncKernel {
    config: MultiPeerSyncConfig,
    lock_state: PeerSyncLockState,
    offset_ms: f32,
    rtt_ms: f32,
    integrator_ppm: f32,
    drift_ppm: f32,
    frac_phase: f64,
    ring_l: Vec<f32>,
    ring_r: Vec<f32>,
    write_pos: usize,
    read_pos: usize,
    fade_remaining: usize,
    fade_total: usize,
    fade_start_l: f32,
    fade_start_r: f32,
    last_out_l: f32,
    last_out_r: f32,
    last_local_rx_us: Option<u64>,
    last_offset_us: Option<f64>,
    total_hard_resyncs: u64,
}

impl MultiPeerPlaybackSyncKernel {
    pub fn new(
        config: MultiPeerSyncConfig,
        max_ring_frames: usize,
    ) -> Result<Self, MultiPeerSyncError> {
        config.validate()?;
        if max_ring_frames < MIN_RING_FRAMES {
            return Err(MultiPeerSyncError::InvalidConfigParameter(
                "max_ring_frames",
            ));
        }
        let initial_read = max_ring_frames - INITIAL_READ_OFFSET_FRAMES;
        Ok(Self {
            config,
            lock_state: PeerSyncLockState::FreeRunning,
            offset_ms: 0.0,
            rtt_ms: 0.0,
            integrator_ppm: 0.0,
            drift_ppm: 0.0,
            frac_phase: 0.0,
            ring_l: vec![0.0; max_ring_frames],
            ring_r: vec![0.0; max_ring_frames],
            write_pos: 0,
            read_pos: initial_read,
            fade_remaining: 0,
            fade_total: config.catchup_crossfade_frames,
            fade_start_l: 0.0,
            fade_start_r: 0.0,
            last_out_l: 0.0,
            last_out_r: 0.0,
            last_local_rx_us: None,
            last_offset_us: None,
            total_hard_resyncs: 0,
        })
    }

    pub fn reset(&mut self) {
        let cap = self.ring_l.len();
        self.lock_state = PeerSyncLockState::FreeRunning;
        self.offset_ms = 0.0;
        self.rtt_ms = 0.0;
        self.integrator_ppm = 0.0;
        self.drift_ppm = 0.0;
        self.frac_phase = 0.0;
        self.ring_l.fill(0.0);
        self.ring_r.fill(0.0);
        self.write_pos = 0;
        self.read_pos = cap.saturating_sub(INITIAL_READ_OFFSET_FRAMES);
        self.fade_remaining = 0;
        self.fade_total = self.config.catchup_crossfade_frames;
        self.fade_start_l = 0.0;
        self.fade_start_r = 0.0;
        self.last_out_l = 0.0;
        self.last_out_r = 0.0;
        self.last_local_rx_us = None;
        self.last_offset_us = None;
        self.total_hard_resyncs = 0;
    }

    pub fn ingest_clock_sample(
        &mut self,
        sample: PeerClockSample,
        local_playhead_frame: u64,
    ) -> Result<SyncTelemetrySnapshot, MultiPeerSyncError> {
        let _ = local_playhead_frame;
        let (estimate, offset_us) =
            estimate_ntp_clock_offset(sample, self.last_local_rx_us, self.last_offset_us)?;

        self.last_local_rx_us = Some(sample.local_rx_us);
        self.last_offset_us = Some(offset_us);
        self.offset_ms = estimate.offset_ms;
        self.rtt_ms = estimate.rtt_ms;

        let outcome = update_pi_pll(
            &self.config,
            estimate.offset_ms,
            self.integrator_ppm,
            self.lock_state,
            estimate.skew_ppm,
        );

        self.integrator_ppm = outcome.integrator_ppm;
        self.drift_ppm = outcome.drift_ppm;
        self.lock_state = outcome.next_state;

        if outcome.triggered_hard_resync {
            self.total_hard_resyncs = self.total_hard_resyncs.saturating_add(1);
            self.fade_total = self.config.catchup_crossfade_frames.max(1);
            self.fade_remaining = self.fade_total;
            self.fade_start_l = self.last_out_l;
            self.fade_start_r = self.last_out_r;
            let cap = self.ring_l.len();
            self.read_pos = (self.write_pos + cap - INITIAL_READ_OFFSET_FRAMES) % cap;
            self.frac_phase = 0.0;
        }

        Ok(self.telemetry())
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<SyncTelemetrySnapshot, MultiPeerSyncError> {
        let frames = in_l.len();
        if in_r.len() != frames || out_l.len() != frames || out_r.len() != frames {
            return Err(MultiPeerSyncError::ChannelLengthMismatch);
        }

        let cap = self.ring_l.len();
        let ratio = (1.0 + (self.drift_ppm as f64) * 1.0e-6).clamp(0.5, 2.0);

        for i in 0..frames {
            self.ring_l[self.write_pos] = flush_denormal(in_l[i]);
            self.ring_r[self.write_pos] = flush_denormal(in_r[i]);
            self.write_pos += 1;
            if self.write_pos >= cap {
                self.write_pos = 0;
            }

            let raw_l = read_ring_lagrange4(&self.ring_l, self.read_pos, self.frac_phase);
            let raw_r = read_ring_lagrange4(&self.ring_r, self.read_pos, self.frac_phase);

            let (y_l, y_r) = if self.fade_remaining > 0 {
                let total = self.fade_total.max(1) as f32;
                let done = (self.fade_total.saturating_sub(self.fade_remaining) + 1) as f32;
                let alpha = (done / total).clamp(0.0, 1.0);
                let inv = 1.0 - alpha;
                self.fade_remaining -= 1;
                if self.fade_remaining == 0 && self.lock_state == PeerSyncLockState::HardCatchupFade
                {
                    self.lock_state = if self.offset_ms.abs() <= self.config.lock_threshold_ms {
                        PeerSyncLockState::Locked
                    } else {
                        PeerSyncLockState::Acquiring
                    };
                }
                (
                    flush_denormal(self.fade_start_l * inv + raw_l * alpha),
                    flush_denormal(self.fade_start_r * inv + raw_r * alpha),
                )
            } else {
                (raw_l, raw_r)
            };

            out_l[i] = y_l;
            out_r[i] = y_r;
            self.last_out_l = y_l;
            self.last_out_r = y_r;

            self.frac_phase += ratio;
            while self.frac_phase >= 1.0 {
                self.frac_phase -= 1.0;
                self.read_pos += 1;
                if self.read_pos >= cap {
                    self.read_pos = 0;
                }
            }
        }

        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> SyncTelemetrySnapshot {
        let ratio = (1.0 + (self.drift_ppm as f64) * 1.0e-6).clamp(0.5, 2.0);
        SyncTelemetrySnapshot {
            lock_state: self.lock_state,
            estimated_offset_ms: self.offset_ms,
            rtt_ms: self.rtt_ms,
            drift_correction_ppm: self.drift_ppm,
            resample_ratio: ratio,
            total_hard_resyncs: self.total_hard_resyncs,
        }
    }
}
