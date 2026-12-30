use super::params::{
    DiversitySelection, MAX_RT_BLOCK_FRAMES, RfDspError, RfDspMeterSnapshot, RfFrameControl,
    RfSquelchDiversityConfig, validate_config,
};

const DENORMAL_FLOOR: f32 = 1e-20;
const SNAP_EPSILON: f32 = 1e-7;
const INVALID_RSSI_DBM: f32 = -160.0;
const SELECTION_EDGE_LOW: f32 = 0.01;
const SELECTION_EDGE_HIGH: f32 = 0.99;

pub struct RfSquelchDiversityProcessor {
    config: RfSquelchDiversityConfig,
    squelch_open: bool,
    squelch_gain: f32,
    branch_b_mix: f32,
    backup_mix: f32,
    prev_out_sample: f32,
    last_meter: RfDspMeterSnapshot,
}

impl RfSquelchDiversityProcessor {
    pub fn new(config: RfSquelchDiversityConfig) -> Result<Self, RfDspError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            squelch_open: false,
            squelch_gain: 0.0,
            branch_b_mix: 0.0,
            backup_mix: 0.0,
            prev_out_sample: 0.0,
            last_meter: RfDspMeterSnapshot::default(),
        })
    }

    pub fn update_config(&mut self, config: RfSquelchDiversityConfig) -> Result<(), RfDspError> {
        validate_config(&config)?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.squelch_open = false;
        self.squelch_gain = 0.0;
        self.branch_b_mix = 0.0;
        self.backup_mix = 0.0;
        self.prev_out_sample = 0.0;
        self.last_meter = RfDspMeterSnapshot::default();
    }

    pub fn process_block_rt(
        &mut self,
        antenna_a_in: &[f32],
        antenna_b_in: &[f32],
        backup_bus_in: &[f32],
        control: RfFrameControl,
        output: &mut [f32],
    ) -> Result<RfDspMeterSnapshot, RfDspError> {
        let len = output.len();
        if len > MAX_RT_BLOCK_FRAMES
            || antenna_a_in.len() != len
            || antenna_b_in.len() != len
            || backup_bus_in.len() != len
        {
            return Err(RfDspError::BufferLengthMismatch);
        }
        if len == 0 {
            return Ok(self.last_meter);
        }
        Ok(self.process_chunk_inner(antenna_a_in, antenna_b_in, backup_bus_in, control, output))
    }

    pub fn process_offline_buffer(
        &mut self,
        antenna_a_in: &[f32],
        antenna_b_in: &[f32],
        backup_bus_in: &[f32],
        control: RfFrameControl,
        output: &mut [f32],
    ) -> Result<RfDspMeterSnapshot, RfDspError> {
        let len = output.len();
        if antenna_a_in.len() != len || antenna_b_in.len() != len || backup_bus_in.len() != len {
            return Err(RfDspError::BufferLengthMismatch);
        }
        if len == 0 {
            return Ok(self.last_meter);
        }

        let mut offset = 0;
        let mut total_clamped: u32 = 0;
        while offset < len {
            let end = (offset + MAX_RT_BLOCK_FRAMES).min(len);
            let snapshot = self.process_chunk_inner(
                &antenna_a_in[offset..end],
                &antenna_b_in[offset..end],
                &backup_bus_in[offset..end],
                control,
                &mut output[offset..end],
            );
            total_clamped = total_clamped.saturating_add(snapshot.despike_clamped_samples);
            offset = end;
        }
        self.last_meter.despike_clamped_samples = total_clamped;
        Ok(self.last_meter)
    }

    pub fn meter_snapshot(&self) -> RfDspMeterSnapshot {
        self.last_meter
    }

    fn process_chunk_inner(
        &mut self,
        antenna_a_in: &[f32],
        antenna_b_in: &[f32],
        backup_bus_in: &[f32],
        control: RfFrameControl,
        output: &mut [f32],
    ) -> RfDspMeterSnapshot {
        let rssi_a = sanitize_rssi(control.rssi_a_dbm);
        let rssi_b = sanitize_rssi(control.rssi_b_dbm);
        let a_valid = !self.config.require_pilot_tone || control.pilot_locked_a;
        let b_valid = !self.config.require_pilot_tone || control.pilot_locked_b;
        let eff_rssi_a = if a_valid { rssi_a } else { f32::NEG_INFINITY };
        let eff_rssi_b = if b_valid { rssi_b } else { f32::NEG_INFINITY };
        let best_rssi = eff_rssi_a.max(eff_rssi_b);

        let target_branch_b_mix =
            select_branch_target(a_valid, b_valid, rssi_a, rssi_b, self.branch_b_mix);
        let (target_squelch_gain, target_backup_mix, dropout_muted) = if control.force_backup_bus {
            (1.0, 1.0, false)
        } else {
            if !(a_valid || b_valid) {
                self.squelch_open = false;
            } else if self.squelch_open {
                if best_rssi <= self.config.squelch_close_dbm {
                    self.squelch_open = false;
                }
            } else if best_rssi >= self.config.squelch_open_dbm {
                self.squelch_open = true;
            }
            let gain_target = if self.squelch_open { 1.0 } else { 0.0 };
            (gain_target, 0.0, !self.squelch_open)
        };

        let sample_rate = self.config.sample_rate_hz;
        let attack_coeff = time_constant_coeff(self.config.attack_ms, sample_rate);
        let release_coeff = time_constant_coeff(self.config.release_ms, sample_rate);
        let crossfade_coeff = time_constant_coeff(self.config.diversity_crossfade_ms, sample_rate);
        let slew_limit = self.config.despike_slew_limit;

        let mut clamped_count: u32 = 0;
        let len = output.len();
        let mut idx = 0;
        while idx < len {
            let sample_a = sanitize_sample(antenna_a_in[idx]);
            let sample_b = sanitize_sample(antenna_b_in[idx]);
            let sample_backup = sanitize_sample(backup_bus_in[idx]);

            self.branch_b_mix =
                smooth_toward(self.branch_b_mix, target_branch_b_mix, crossfade_coeff);
            self.backup_mix = smooth_toward(self.backup_mix, target_backup_mix, crossfade_coeff);
            let gain_coeff = if target_squelch_gain > self.squelch_gain {
                attack_coeff
            } else {
                release_coeff
            };
            self.squelch_gain = smooth_toward(self.squelch_gain, target_squelch_gain, gain_coeff);

            let diversity_mix = sample_a * (1.0 - self.branch_b_mix) + sample_b * self.branch_b_mix;
            let gated_rf = diversity_mix * self.squelch_gain;
            let candidate = gated_rf * (1.0 - self.backup_mix) + sample_backup * self.backup_mix;

            let delta = candidate - self.prev_out_sample;
            let limited = if delta > slew_limit {
                clamped_count = clamped_count.saturating_add(1);
                self.prev_out_sample + slew_limit
            } else if delta < -slew_limit {
                clamped_count = clamped_count.saturating_add(1);
                self.prev_out_sample - slew_limit
            } else {
                candidate
            };

            let out_sample = sanitize_sample(limited.clamp(-1.0, 1.0));
            self.prev_out_sample = out_sample;
            output[idx] = out_sample;
            idx += 1;
        }

        let active_selection =
            classify_selection(control.force_backup_bus, self.backup_mix, self.branch_b_mix);
        let snapshot = RfDspMeterSnapshot {
            squelch_gain: self.squelch_gain,
            branch_b_mix: self.branch_b_mix,
            backup_mix: self.backup_mix,
            active_selection,
            despike_clamped_samples: clamped_count,
            dropout_muted,
        };
        self.last_meter = snapshot;
        snapshot
    }
}

fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn sanitize_rssi(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        INVALID_RSSI_DBM
    }
}

fn time_constant_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(0.0, 1.0)
}

fn smooth_toward(current: f32, target: f32, coeff: f32) -> f32 {
    let next = current + (target - current) * coeff;
    let cleaned = sanitize_sample(next);
    if (target - cleaned).abs() < SNAP_EPSILON {
        target
    } else {
        cleaned.clamp(0.0, 1.0)
    }
}

fn select_branch_target(
    a_valid: bool,
    b_valid: bool,
    rssi_a: f32,
    rssi_b: f32,
    current_b_mix: f32,
) -> f32 {
    if a_valid && !b_valid {
        0.0
    } else if b_valid && !a_valid {
        1.0
    } else if a_valid && b_valid {
        if rssi_b > rssi_a {
            1.0
        } else if rssi_a > rssi_b {
            0.0
        } else if current_b_mix >= 0.5 {
            1.0
        } else {
            0.0
        }
    } else if current_b_mix >= 0.5 {
        1.0
    } else {
        0.0
    }
}

fn classify_selection(
    force_backup: bool,
    backup_mix: f32,
    branch_b_mix: f32,
) -> DiversitySelection {
    if force_backup || backup_mix >= SELECTION_EDGE_HIGH {
        DiversitySelection::FailSafeBackup
    } else if backup_mix > SELECTION_EDGE_LOW {
        DiversitySelection::Crossfading
    } else if branch_b_mix <= SELECTION_EDGE_LOW {
        DiversitySelection::BranchA
    } else if branch_b_mix >= SELECTION_EDGE_HIGH {
        DiversitySelection::BranchB
    } else {
        DiversitySelection::Crossfading
    }
}
