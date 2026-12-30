use super::pll::ClockDriftPll;
use super::types::{
    AoipJitterError, ClockPllConfig, ConcealmentMode, IngestOutcome, JitterBufferConfig,
    JitterTelemetrySnapshot, MAX_JITTER_SLOTS, MAX_PACKET_SAMPLES, PacketHeader, StreamLegId,
    flush_denormal, validate_jitter_config, validate_pll_config,
};

const SLOT_MASK: usize = MAX_JITTER_SLOTS - 1;
const RECOVERY_CROSSFADE_MAX_SAMPLES: usize = 16;

fn seq_delta(seq: u16, base: u16) -> i32 {
    seq.wrapping_sub(base) as i16 as i32
}

const fn leg_bit(leg: StreamLegId) -> u8 {
    match leg {
        StreamLegId::Primary => 0b01,
        StreamLegId::Secondary => 0b10,
    }
}

pub struct AdaptiveJitterBufferDsp {
    config: JitterBufferConfig,
    pll: ClockDriftPll,
    slots_seq: [u16; MAX_JITTER_SLOTS],
    slots_occupied: [bool; MAX_JITTER_SLOTS],
    slots_samples: [[f32; MAX_PACKET_SAMPLES]; MAX_JITTER_SLOTS],
    slots_len: [u16; MAX_JITTER_SLOTS],
    slots_leg_mask: [u8; MAX_JITTER_SLOTS],
    read_seq: u16,
    highest_seq: u16,
    initialized: bool,
    was_concealing: bool,
    buffered_count: usize,
    last_output_sample: f32,
    jitter_estimate_ms: f32,
    telemetry: JitterTelemetrySnapshot,
}

impl AdaptiveJitterBufferDsp {
    pub fn new(
        config: JitterBufferConfig,
        pll_config: ClockPllConfig,
    ) -> Result<Self, AoipJitterError> {
        validate_jitter_config(&config)?;
        validate_pll_config(&pll_config)?;
        Ok(Self {
            config,
            pll: ClockDriftPll::new(pll_config),
            slots_seq: [0; MAX_JITTER_SLOTS],
            slots_occupied: [false; MAX_JITTER_SLOTS],
            slots_samples: [[0.0; MAX_PACKET_SAMPLES]; MAX_JITTER_SLOTS],
            slots_len: [0; MAX_JITTER_SLOTS],
            slots_leg_mask: [0; MAX_JITTER_SLOTS],
            read_seq: 0,
            highest_seq: 0,
            initialized: false,
            was_concealing: false,
            buffered_count: 0,
            last_output_sample: 0.0,
            jitter_estimate_ms: 0.0,
            telemetry: JitterTelemetrySnapshot::initial(config.target_depth_packets),
        })
    }

    pub fn reset(&mut self) {
        self.slots_seq = [0; MAX_JITTER_SLOTS];
        self.slots_occupied = [false; MAX_JITTER_SLOTS];
        self.slots_len = [0; MAX_JITTER_SLOTS];
        self.slots_leg_mask = [0; MAX_JITTER_SLOTS];
        self.read_seq = 0;
        self.highest_seq = 0;
        self.initialized = false;
        self.was_concealing = false;
        self.buffered_count = 0;
        self.last_output_sample = 0.0;
        self.jitter_estimate_ms = 0.0;
        self.pll.reset();
        self.telemetry = JitterTelemetrySnapshot::initial(self.config.target_depth_packets);
    }

    pub fn ingest_packet(
        &mut self,
        header: PacketHeader,
        samples: &[f32],
        arrival_delta_ms: f32,
    ) -> IngestOutcome {
        let count = header.sample_count as usize;
        if count == 0 || count > MAX_PACKET_SAMPLES || samples.len() < count {
            return IngestOutcome::DroppedInvalidPacket;
        }
        self.update_jitter_estimate(arrival_delta_ms);
        if !self.initialized {
            self.initialized = true;
            self.read_seq = header.seq;
            self.highest_seq = header.seq;
        }
        let delta = seq_delta(header.seq, self.read_seq);
        if delta < 0 {
            return IngestOutcome::DroppedTooLate;
        }
        if delta >= MAX_JITTER_SLOTS as i32 {
            self.telemetry.overrun_events = self.telemetry.overrun_events.saturating_add(1);
            return IngestOutcome::DroppedBufferFull;
        }
        let slot = (header.seq as usize) & SLOT_MASK;
        if self.slots_occupied[slot] {
            if self.slots_seq[slot] == header.seq {
                let bit = leg_bit(header.leg);
                if (self.slots_leg_mask[slot] & bit) == 0 {
                    self.slots_leg_mask[slot] |= bit;
                }
                self.telemetry.duplicate_merged_st2022 =
                    self.telemetry.duplicate_merged_st2022.saturating_add(1);
                return IngestOutcome::AcceptedDuplicateMerged;
            }
            self.telemetry.overrun_events = self.telemetry.overrun_events.saturating_add(1);
            return IngestOutcome::DroppedBufferFull;
        }
        self.slots_seq[slot] = header.seq;
        self.slots_occupied[slot] = true;
        self.slots_len[slot] = header.sample_count;
        self.slots_leg_mask[slot] = leg_bit(header.leg);
        let dst = &mut self.slots_samples[slot];
        let mut i = 0usize;
        while i < count {
            let s = samples[i];
            dst[i] = if s.is_finite() { s } else { 0.0 };
            i += 1;
        }
        self.buffered_count = self.buffered_count.saturating_add(1);
        self.telemetry.packets_received = self.telemetry.packets_received.saturating_add(1);
        self.telemetry.current_depth_packets = self.buffered_count as u16;
        if seq_delta(header.seq, self.highest_seq) < 0 {
            self.telemetry.packets_reordered = self.telemetry.packets_reordered.saturating_add(1);
        } else {
            self.highest_seq = header.seq;
        }
        IngestOutcome::AcceptedNew
    }

    pub fn pop_next_frame(&mut self, out: &mut [f32]) -> Result<bool, AoipJitterError> {
        let frame_len = self.config.nominal_packet_samples;
        if out.len() < frame_len {
            return Err(AoipJitterError::OutputBufferTooSmall);
        }
        if !self.initialized {
            out[..frame_len].fill(0.0);
            self.last_output_sample = 0.0;
            self.telemetry.underrun_events = self.telemetry.underrun_events.saturating_add(1);
            return Ok(false);
        }
        let slot = (self.read_seq as usize) & SLOT_MASK;
        if self.slots_occupied[slot] && self.slots_seq[slot] == self.read_seq {
            let pkt_len = (self.slots_len[slot] as usize)
                .min(frame_len)
                .min(MAX_PACKET_SAMPLES);
            out[..pkt_len].copy_from_slice(&self.slots_samples[slot][..pkt_len]);
            if self.was_concealing
                && self.config.concealment == ConcealmentMode::LinearCrossfade
                && pkt_len > 0
            {
                let fade_len = pkt_len.min(RECOVERY_CROSSFADE_MAX_SAMPLES);
                let denom = fade_len as f32;
                let start = self.last_output_sample;
                let mut i = 0usize;
                while i < fade_len {
                    let t = (i + 1) as f32 / denom;
                    out[i] = flush_denormal(start * (1.0 - t) + out[i] * t);
                    i += 1;
                }
            }
            if pkt_len < frame_len {
                out[pkt_len..frame_len].fill(0.0);
            }
            self.last_output_sample = out[frame_len - 1];
            self.slots_occupied[slot] = false;
            self.slots_len[slot] = 0;
            self.slots_leg_mask[slot] = 0;
            self.buffered_count = self.buffered_count.saturating_sub(1);
            self.telemetry.current_depth_packets = self.buffered_count as u16;
            self.read_seq = self.read_seq.wrapping_add(1);
            self.was_concealing = false;
            return Ok(true);
        }
        self.telemetry.packets_lost_concealed =
            self.telemetry.packets_lost_concealed.saturating_add(1);
        self.telemetry.underrun_events = self.telemetry.underrun_events.saturating_add(1);
        match self.config.concealment {
            ConcealmentMode::ZeroFill => {
                out[..frame_len].fill(0.0);
            }
            ConcealmentMode::HoldLastSampleFade | ConcealmentMode::LinearCrossfade => {
                let start = self.last_output_sample;
                let denom = frame_len as f32;
                let mut i = 0usize;
                while i < frame_len {
                    let gain = 1.0 - ((i + 1) as f32 / denom);
                    out[i] = flush_denormal(start * gain);
                    i += 1;
                }
            }
        }
        self.last_output_sample = out[frame_len - 1];
        self.read_seq = self.read_seq.wrapping_add(1);
        self.was_concealing = true;
        Ok(false)
    }

    pub fn update_clock_pll(&mut self, depth_error_packets: f32, dt_ms: f32) -> f32 {
        let drift_ppm = self.pll.update(depth_error_packets, dt_ms);
        self.telemetry.pll_drift_ppm = drift_ppm;
        drift_ppm
    }

    pub fn telemetry(&self) -> JitterTelemetrySnapshot {
        self.telemetry
    }

    fn update_jitter_estimate(&mut self, arrival_delta_ms: f32) {
        if !arrival_delta_ms.is_finite() {
            return;
        }
        let nominal_ms =
            (self.config.nominal_packet_samples as f32 / self.config.sample_rate_hz) * 1000.0;
        let deviation = (arrival_delta_ms.abs() - nominal_ms).abs();
        self.jitter_estimate_ms =
            flush_denormal(self.jitter_estimate_ms + (deviation - self.jitter_estimate_ms) / 16.0);
        if self.jitter_estimate_ms < 0.0 {
            self.jitter_estimate_ms = 0.0;
        }
        self.telemetry.jitter_estimate_ms = self.jitter_estimate_ms;
        if self.config.adaptive_enabled && nominal_ms > 0.0 {
            let needed = ((self.jitter_estimate_ms * 2.0) / nominal_ms).ceil() as u16;
            self.telemetry.target_depth_packets =
                needed.clamp(self.config.min_depth_packets, self.config.max_depth_packets);
        }
    }
}
