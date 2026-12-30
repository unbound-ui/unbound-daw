use core::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::types::{
    ActiveSnapshotSlot, BypassMode, RouterConfig, RouterError, RouterTelemetry, SnapshotBank,
    sanitize_sample,
};

const RMS_SILENCE_FLOOR_SQ: f64 = 1e-9;

#[inline]
#[must_use]
pub fn crossfade_curve_raised_cosine(t: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    0.5 - 0.5 * (PI * clamped).cos()
}

#[inline]
#[must_use]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f64.powf(db / 20.0)
}

#[inline]
#[must_use]
pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-6 {
        return -120.0;
    }
    20.0 * linear.log10()
}

#[derive(Debug, Clone, Copy)]
struct LinearRamp {
    current: f64,
    start: f64,
    target: f64,
    step_index: usize,
    total_steps: usize,
}

impl LinearRamp {
    const fn new(initial: f64) -> Self {
        Self {
            current: initial,
            start: initial,
            target: initial,
            step_index: 0,
            total_steps: 0,
        }
    }

    fn set_target(&mut self, target: f64, frames: usize) {
        let clean = target.clamp(0.0, 1.0);
        if (clean - self.target).abs() <= 1e-12 && self.step_index >= self.total_steps {
            return;
        }
        self.start = self.current;
        self.target = clean;
        self.step_index = 0;
        self.total_steps = frames.max(1);
    }

    #[inline]
    fn next_sample(&mut self) -> f64 {
        if self.step_index < self.total_steps {
            self.step_index += 1;
            let progress = (self.step_index as f64) / (self.total_steps as f64);
            let shaped = crossfade_curve_raised_cosine(progress);
            self.current = self.start + (self.target - self.start) * shaped;
        } else {
            self.current = self.target;
        }
        self.current
    }

    #[inline]
    const fn value(&self) -> f64 {
        self.current
    }
}

#[derive(Debug, Clone)]
pub struct StudioChainRouterDsp {
    config: RouterConfig,
    active_slot: ActiveSnapshotSlot,
    bypass_mode: BypassMode,
    snapshots: SnapshotBank,
    wet_ramp: LinearRamp,
    slot_b_ramp: LinearRamp,
    rms_alpha: f64,
    gain_alpha: f64,
    dry_energy_sq: f64,
    wet_energy_sq: f64,
    applied_loudness_gain: f64,
    min_gain_linear: f64,
    max_gain_linear: f64,
    processed_frames: u64,
}

impl StudioChainRouterDsp {
    pub fn new(config: RouterConfig) -> Result<Self, RouterError> {
        config.validate()?;
        let tau_samples = (config.loudness_tau_ms * 0.001) * config.sample_rate_hz;
        let rms_alpha = 1.0 - (-1.0 / tau_samples.max(1.0)).exp();
        let gain_alpha = 1.0 - (-1.0 / (tau_samples * 0.5).max(1.0)).exp();
        Ok(Self {
            config,
            active_slot: ActiveSnapshotSlot::A,
            bypass_mode: BypassMode::Active,
            snapshots: SnapshotBank::default(),
            wet_ramp: LinearRamp::new(1.0),
            slot_b_ramp: LinearRamp::new(0.0),
            rms_alpha,
            gain_alpha,
            dry_energy_sq: 0.0,
            wet_energy_sq: 0.0,
            applied_loudness_gain: 1.0,
            min_gain_linear: db_to_linear(config.loudness_min_gain_db),
            max_gain_linear: db_to_linear(config.loudness_max_gain_db),
            processed_frames: 0,
        })
    }

    #[must_use]
    pub const fn config(&self) -> &RouterConfig {
        &self.config
    }

    #[must_use]
    pub const fn active_slot(&self) -> ActiveSnapshotSlot {
        self.active_slot
    }

    #[must_use]
    pub const fn bypass_mode(&self) -> BypassMode {
        self.bypass_mode
    }

    #[must_use]
    pub const fn snapshots(&self) -> &SnapshotBank {
        &self.snapshots
    }

    pub fn snapshots_mut(&mut self) -> &mut SnapshotBank {
        &mut self.snapshots
    }

    pub fn set_bypass(&mut self, mode: BypassMode) {
        self.bypass_mode = mode;
        let target = match mode {
            BypassMode::Active => 1.0,
            BypassMode::Bypassed => 0.0,
        };
        self.wet_ramp
            .set_target(target, self.config.crossfade_frames);
    }

    pub fn select_slot(&mut self, slot: ActiveSnapshotSlot) {
        self.active_slot = slot;
        let target = match slot {
            ActiveSnapshotSlot::A => 0.0,
            ActiveSnapshotSlot::B => 1.0,
        };
        self.slot_b_ramp
            .set_target(target, self.config.crossfade_frames);
    }

    pub fn set_loudness_match_enabled(&mut self, enabled: bool) {
        self.config.loudness_match_enabled = enabled;
    }

    pub fn reset(&mut self) {
        let wet_target = match self.bypass_mode {
            BypassMode::Active => 1.0,
            BypassMode::Bypassed => 0.0,
        };
        let slot_target = match self.active_slot {
            ActiveSnapshotSlot::A => 0.0,
            ActiveSnapshotSlot::B => 1.0,
        };
        self.wet_ramp = LinearRamp::new(wet_target);
        self.slot_b_ramp = LinearRamp::new(slot_target);
        self.dry_energy_sq = 0.0;
        self.wet_energy_sq = 0.0;
        self.applied_loudness_gain = 1.0;
        self.processed_frames = 0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_block(
        &mut self,
        dry_l: &[f32],
        dry_r: &[f32],
        wet_a_l: &[f32],
        wet_a_r: &[f32],
        wet_b_l: &[f32],
        wet_b_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> RouterTelemetry {
        let frames = dry_l
            .len()
            .min(dry_r.len())
            .min(wet_a_l.len())
            .min(wet_a_r.len())
            .min(wet_b_l.len())
            .min(wet_b_r.len())
            .min(out_l.len())
            .min(out_r.len());

        let trim_a = db_to_linear(f64::from(
            self.snapshots.slot_a.trim_gain_db.clamp(-24.0, 24.0),
        ));
        let trim_b = db_to_linear(f64::from(
            self.snapshots.slot_b.trim_gain_db.clamp(-24.0, 24.0),
        ));

        let mut peak_linear = 0.0_f32;

        for i in 0..frames {
            let dl = f64::from(sanitize_sample(dry_l[i]));
            let dr = f64::from(sanitize_sample(dry_r[i]));
            let wal = f64::from(sanitize_sample(wet_a_l[i])) * trim_a;
            let war = f64::from(sanitize_sample(wet_a_r[i])) * trim_a;
            let wbl = f64::from(sanitize_sample(wet_b_l[i])) * trim_b;
            let wbr = f64::from(sanitize_sample(wet_b_r[i])) * trim_b;

            let slot_b_mix = self.slot_b_ramp.next_sample();
            let slot_a_mix = 1.0 - slot_b_mix;
            let raw_wet_l = wal * slot_a_mix + wbl * slot_b_mix;
            let raw_wet_r = war * slot_a_mix + wbr * slot_b_mix;

            let dry_inst_sq = 0.5 * (dl * dl + dr * dr);
            let wet_inst_sq = 0.5 * (raw_wet_l * raw_wet_l + raw_wet_r * raw_wet_r);
            self.dry_energy_sq = flush_denormal(
                self.dry_energy_sq + self.rms_alpha * (dry_inst_sq - self.dry_energy_sq),
            );
            self.wet_energy_sq = flush_denormal(
                self.wet_energy_sq + self.rms_alpha * (wet_inst_sq - self.wet_energy_sq),
            );

            let target_gain = if self.config.loudness_match_enabled
                && self.dry_energy_sq > RMS_SILENCE_FLOOR_SQ
                && self.wet_energy_sq > RMS_SILENCE_FLOOR_SQ
            {
                (self.dry_energy_sq / self.wet_energy_sq)
                    .sqrt()
                    .clamp(self.min_gain_linear, self.max_gain_linear)
            } else {
                1.0
            };
            self.applied_loudness_gain = flush_denormal(
                self.applied_loudness_gain
                    + self.gain_alpha * (target_gain - self.applied_loudness_gain),
            );

            let matched_wet_l = raw_wet_l * self.applied_loudness_gain;
            let matched_wet_r = raw_wet_r * self.applied_loudness_gain;

            let wet_mix = self.wet_ramp.next_sample();
            let dry_mix = 1.0 - wet_mix;

            let y_l = flush_denormal(dl * dry_mix + matched_wet_l * wet_mix) as f32;
            let y_r = flush_denormal(dr * dry_mix + matched_wet_r * wet_mix) as f32;

            out_l[i] = y_l;
            out_r[i] = y_r;

            let abs_peak = y_l.abs().max(y_r.abs());
            if abs_peak > peak_linear {
                peak_linear = abs_peak;
            }
        }

        self.processed_frames = self.processed_frames.saturating_add(frames as u64);

        RouterTelemetry {
            active_slot: self.active_slot,
            bypass_mode: self.bypass_mode,
            wet_mix_current: self.wet_ramp.value() as f32,
            slot_b_mix_current: self.slot_b_ramp.value() as f32,
            loudness_gain_db: linear_to_db(self.applied_loudness_gain) as f32,
            dry_rms_dbfs: linear_to_db(self.dry_energy_sq.sqrt()) as f32,
            wet_rms_dbfs: linear_to_db(self.wet_energy_sq.sqrt()) as f32,
            output_peak_linear: peak_linear,
            processed_frames: self.processed_frames,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn offline_render_router_reference(
    config: RouterConfig,
    snapshots: SnapshotBank,
    bypass_events: &[(usize, BypassMode)],
    slot_events: &[(usize, ActiveSnapshotSlot)],
    dry_l: &[f32],
    dry_r: &[f32],
    wet_a_l: &[f32],
    wet_a_r: &[f32],
    wet_b_l: &[f32],
    wet_b_r: &[f32],
) -> Result<(Vec<f32>, Vec<f32>), RouterError> {
    let mut router = StudioChainRouterDsp::new(config)?;
    *router.snapshots_mut() = snapshots;
    let total = dry_l
        .len()
        .min(dry_r.len())
        .min(wet_a_l.len())
        .min(wet_a_r.len())
        .min(wet_b_l.len())
        .min(wet_b_r.len());
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];

    let mut b_idx = 0_usize;
    let mut s_idx = 0_usize;
    for i in 0..total {
        while b_idx < bypass_events.len() && bypass_events[b_idx].0 == i {
            router.set_bypass(bypass_events[b_idx].1);
            b_idx += 1;
        }
        while s_idx < slot_events.len() && slot_events[s_idx].0 == i {
            router.select_slot(slot_events[s_idx].1);
            s_idx += 1;
        }
        router.process_block(
            &dry_l[i..=i],
            &dry_r[i..=i],
            &wet_a_l[i..=i],
            &wet_a_r[i..=i],
            &wet_b_l[i..=i],
            &wet_b_r[i..=i],
            &mut out_l[i..=i],
            &mut out_r[i..=i],
        );
    }

    Ok((out_l, out_r))
}
