use super::biquad::{
    BiquadSection, design_bandpass, design_butterworth_hpf, design_riaa_coeffs, one_pole_alpha,
    one_pole_lpf_coeff, validate_crossover_hz, validate_sample_rate,
};
use super::types::{BiquadCoeffs, RiaaFilterMode, VinylDspConfig, VinylDspError, VinylDspTelemetry};

const SIBILANCE_CENTER_HZ: f64 = 6_500.0;
const SIBILANCE_Q: f64 = 1.2;
const SIBILANCE_THRESHOLD: f64 = 0.12;
const SIBILANCE_ATTACK_MS: f64 = 0.5;
const SIBILANCE_RELEASE_MS: f64 = 35.0;
const SUB_BASS_CORR_DECAY_MS: f64 = 80.0;
const EPS_ENERGY: f64 = 1.0e-18;

pub struct VinylRiaaEllipticalProcessor {
    config: VinylDspConfig,
    riaa_left: [BiquadSection; 2],
    riaa_right: [BiquadSection; 2],
    side_hpf: [BiquadSection; 2],
    sibilance_bp_l: BiquadSection,
    sibilance_bp_r: BiquadSection,
    sibilance_env: f64,
    sibilance_attack: f64,
    sibilance_release: f64,
    sub_lpf_coeff: f64,
    sub_l_state: f64,
    sub_r_state: f64,
    corr_decay: f64,
    corr_lr: f64,
    corr_ll: f64,
    corr_rr: f64,
    prev_l: f64,
    prev_r: f64,
    last_telemetry: VinylDspTelemetry,
}

impl VinylRiaaEllipticalProcessor {
    pub fn new(config: VinylDspConfig) -> Result<Self, VinylDspError> {
        validate_sample_rate(config.sample_rate_hz)?;
        validate_crossover_hz(config.sample_rate_hz, config.elliptical_hpf_hz)?;
        let riaa_coeffs = design_riaa_coeffs(config.sample_rate_hz, config.riaa_mode)?;
        let hpf_coeffs =
            design_butterworth_hpf(config.sample_rate_hz, f64::from(config.elliptical_hpf_hz));
        let sib_coeffs = design_bandpass(config.sample_rate_hz, SIBILANCE_CENTER_HZ, SIBILANCE_Q);
        let sub_cutoff = f64::from(config.elliptical_hpf_hz).clamp(60.0, 200.0);
        Ok(Self {
            config,
            riaa_left: [
                BiquadSection::new(riaa_coeffs[0].clone()),
                BiquadSection::new(riaa_coeffs[1].clone()),
            ],
            riaa_right: [
                BiquadSection::new(riaa_coeffs[0].clone()),
                BiquadSection::new(riaa_coeffs[1].clone()),
            ],
            side_hpf: [
                BiquadSection::new(hpf_coeffs.clone()),
                BiquadSection::new(hpf_coeffs),
            ],
            sibilance_bp_l: BiquadSection::new(sib_coeffs.clone()),
            sibilance_bp_r: BiquadSection::new(sib_coeffs),
            sibilance_env: 0.0,
            sibilance_attack: one_pole_alpha(config.sample_rate_hz, SIBILANCE_ATTACK_MS),
            sibilance_release: one_pole_alpha(config.sample_rate_hz, SIBILANCE_RELEASE_MS),
            sub_lpf_coeff: one_pole_lpf_coeff(config.sample_rate_hz, sub_cutoff),
            sub_l_state: 0.0,
            sub_r_state: 0.0,
            corr_decay: one_pole_alpha(config.sample_rate_hz, SUB_BASS_CORR_DECAY_MS),
            corr_lr: 0.0,
            corr_ll: 0.0,
            corr_rr: 0.0,
            prev_l: 0.0,
            prev_r: 0.0,
            last_telemetry: VinylDspTelemetry::default(),
        })
    }

    pub fn update_config(&mut self, config: VinylDspConfig) -> Result<(), VinylDspError> {
        validate_sample_rate(config.sample_rate_hz)?;
        validate_crossover_hz(config.sample_rate_hz, config.elliptical_hpf_hz)?;
        let riaa_coeffs = design_riaa_coeffs(config.sample_rate_hz, config.riaa_mode)?;
        let hpf_coeffs =
            design_butterworth_hpf(config.sample_rate_hz, f64::from(config.elliptical_hpf_hz));
        let sib_coeffs = design_bandpass(config.sample_rate_hz, SIBILANCE_CENTER_HZ, SIBILANCE_Q);
        let sub_cutoff = f64::from(config.elliptical_hpf_hz).clamp(60.0, 200.0);

        self.riaa_left[0].set_coeffs(riaa_coeffs[0].clone());
        self.riaa_left[1].set_coeffs(riaa_coeffs[1].clone());
        self.riaa_right[0].set_coeffs(riaa_coeffs[0].clone());
        self.riaa_right[1].set_coeffs(riaa_coeffs[1].clone());
        self.side_hpf[0].set_coeffs(hpf_coeffs.clone());
        self.side_hpf[1].set_coeffs(hpf_coeffs);
        self.sibilance_bp_l.set_coeffs(sib_coeffs.clone());
        self.sibilance_bp_r.set_coeffs(sib_coeffs);
        self.sibilance_attack = one_pole_alpha(config.sample_rate_hz, SIBILANCE_ATTACK_MS);
        self.sibilance_release = one_pole_alpha(config.sample_rate_hz, SIBILANCE_RELEASE_MS);
        self.sub_lpf_coeff = one_pole_lpf_coeff(config.sample_rate_hz, sub_cutoff);
        self.corr_decay = one_pole_alpha(config.sample_rate_hz, SUB_BASS_CORR_DECAY_MS);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.riaa_left[0].reset();
        self.riaa_left[1].reset();
        self.riaa_right[0].reset();
        self.riaa_right[1].reset();
        self.side_hpf[0].reset();
        self.side_hpf[1].reset();
        self.sibilance_bp_l.reset();
        self.sibilance_bp_r.reset();
        self.sibilance_env = 0.0;
        self.sub_l_state = 0.0;
        self.sub_r_state = 0.0;
        self.corr_lr = 0.0;
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
        self.prev_l = 0.0;
        self.prev_r = 0.0;
        self.last_telemetry = VinylDspTelemetry::default();
    }

    pub fn design_riaa_coeffs(
        sample_rate_hz: f64,
        mode: RiaaFilterMode,
    ) -> Result<[BiquadCoeffs; 2], VinylDspError> {
        design_riaa_coeffs(sample_rate_hz, mode)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<VinylDspTelemetry, VinylDspError> {
        if left.len() != right.len() {
            return Err(VinylDspError::BufferLengthMismatch);
        }

        let riaa_active = self.config.riaa_mode != RiaaFilterMode::Bypass;
        let elliptical_enabled = self.config.elliptical_enabled;
        let vel_ceiling = f64::from(self.config.velocity_ceiling_norm);
        let accel_ceiling = f64::from(self.config.accel_ceiling_norm);
        let max_deess_db = f64::from(self.config.sibilance_deess_db.max(0.0));
        let deess_enabled = max_deess_db > 0.0;
        let sub_one_minus = 1.0 - self.sub_lpf_coeff;
        let corr_one_minus = 1.0 - self.corr_decay;

        let mut peak_vel = 0.0_f64;
        let mut peak_accel = 0.0_f64;
        let mut max_deess_gr_db = 0.0_f64;
        let mut limiter_active = false;

        for (l_sample, r_sample) in left.iter_mut().zip(right.iter_mut()) {
            let mut l = if l_sample.is_finite() {
                f64::from(*l_sample)
            } else {
                0.0
            };
            let mut r = if r_sample.is_finite() {
                f64::from(*r_sample)
            } else {
                0.0
            };

            if riaa_active {
                l = self.riaa_left[0].process_sample(l);
                l = self.riaa_left[1].process_sample(l);
                r = self.riaa_right[0].process_sample(r);
                r = self.riaa_right[1].process_sample(r);
            }

            if elliptical_enabled {
                let mid = 0.5 * (l + r);
                let raw_side = 0.5 * (l - r);
                let side_stage0 = self.side_hpf[0].process_sample(raw_side);
                let side = self.side_hpf[1].process_sample(side_stage0);
                l = mid + side;
                r = mid - side;
            }

            if deess_enabled {
                let band_l = self.sibilance_bp_l.process_sample(l);
                let band_r = self.sibilance_bp_r.process_sample(r);
                let det = band_l.abs().max(band_r.abs());
                let coeff = if det > self.sibilance_env {
                    self.sibilance_attack
                } else {
                    self.sibilance_release
                };
                self.sibilance_env = coeff * self.sibilance_env + (1.0 - coeff) * det;
                if self.sibilance_env > SIBILANCE_THRESHOLD {
                    let over_ratio =
                        ((self.sibilance_env - SIBILANCE_THRESHOLD) / SIBILANCE_THRESHOLD).min(1.0);
                    let gr_db = over_ratio * max_deess_db;
                    if gr_db > max_deess_gr_db {
                        max_deess_gr_db = gr_db;
                    }
                    let gain = 10.0_f64.powf(-gr_db / 20.0);
                    let cut = 1.0 - gain;
                    l -= band_l * cut;
                    r -= band_r * cut;
                }
            }

            if accel_ceiling > 0.0 {
                let dl = l - self.prev_l;
                if dl.abs() > accel_ceiling {
                    l = self.prev_l + dl.clamp(-accel_ceiling, accel_ceiling);
                    limiter_active = true;
                }
                let dr = r - self.prev_r;
                if dr.abs() > accel_ceiling {
                    r = self.prev_r + dr.clamp(-accel_ceiling, accel_ceiling);
                    limiter_active = true;
                }
            }

            if vel_ceiling > 0.0 {
                if l.abs() > vel_ceiling {
                    l = l.clamp(-vel_ceiling, vel_ceiling);
                    limiter_active = true;
                }
                if r.abs() > vel_ceiling {
                    r = r.clamp(-vel_ceiling, vel_ceiling);
                    limiter_active = true;
                }
            }

            let cur_accel = (l - self.prev_l).abs().max((r - self.prev_r).abs());
            if cur_accel > peak_accel {
                peak_accel = cur_accel;
            }
            let cur_vel = l.abs().max(r.abs());
            if cur_vel > peak_vel {
                peak_vel = cur_vel;
            }

            self.prev_l = l;
            self.prev_r = r;

            self.sub_l_state = self.sub_lpf_coeff * self.sub_l_state + sub_one_minus * l;
            self.sub_r_state = self.sub_lpf_coeff * self.sub_r_state + sub_one_minus * r;
            self.corr_lr =
                self.corr_decay * self.corr_lr + corr_one_minus * (self.sub_l_state * self.sub_r_state);
            self.corr_ll =
                self.corr_decay * self.corr_ll + corr_one_minus * (self.sub_l_state * self.sub_l_state);
            self.corr_rr =
                self.corr_decay * self.corr_rr + corr_one_minus * (self.sub_r_state * self.sub_r_state);

            *l_sample = if l.is_finite() { l as f32 } else { 0.0 };
            *r_sample = if r.is_finite() { r as f32 } else { 0.0 };
        }

        let denom = (self.corr_ll * self.corr_rr).sqrt();
        let sub_bass_correlation = if denom > EPS_ENERGY {
            (self.corr_lr / denom).clamp(-1.0, 1.0) as f32
        } else {
            1.0
        };

        let telemetry = VinylDspTelemetry {
            peak_velocity_norm: peak_vel as f32,
            peak_acceleration_norm: peak_accel as f32,
            sub_bass_correlation,
            deess_gain_reduction_db: max_deess_gr_db as f32,
            limiter_active,
        };
        self.last_telemetry = telemetry;
        Ok(telemetry)
    }

    pub fn last_telemetry(&self) -> VinylDspTelemetry {
        self.last_telemetry
    }
}
