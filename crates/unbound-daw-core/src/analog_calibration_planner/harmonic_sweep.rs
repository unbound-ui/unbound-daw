use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::gain_staging::DEFAULT_VU_REFERENCE_DBFS;
use super::{canonicalize_f64, db_to_linear, linear_to_db, round_deterministic, sanitize_clamped};

pub const FREQUENCY_GRID_POINTS: usize = 64;
pub const MIN_SWEEP_FREQ_HZ: f64 = 20.0;
pub const MAX_SWEEP_FREQ_HZ: f64 = 20_000.0;
pub const FUNDAMENTAL_TEST_HZ: f64 = 1000.0;
const COHERENT_DFT_SAMPLES: usize = 1024;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CalibrationTapeFormula {
    #[default]
    Formula456,
    Formula900,
    FormulaGp9,
    Formula250,
}

impl CalibrationTapeFormula {
    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::Formula456 => 0,
            Self::Formula900 => 1,
            Self::FormulaGp9 => 2,
            Self::Formula250 => 3,
        }
    }

    pub fn saturation_knee_vu(self) -> f64 {
        match self {
            Self::Formula250 => 1.5,
            Self::Formula456 => 3.0,
            Self::Formula900 => 6.0,
            Self::FormulaGp9 => 9.0,
        }
    }

    pub fn saturation_softness(self) -> f64 {
        match self {
            Self::Formula250 => 1.35,
            Self::Formula456 => 1.05,
            Self::Formula900 => 0.85,
            Self::FormulaGp9 => 0.65,
        }
    }

    fn drive_sensitivity(self) -> f64 {
        match self {
            Self::Formula250 => 1.38,
            Self::Formula456 => 1.08,
            Self::Formula900 => 0.84,
            Self::FormulaGp9 => 0.68,
        }
    }

    fn head_bump_gain_db(self) -> f64 {
        match self {
            Self::Formula250 => 2.1,
            Self::Formula456 => 1.75,
            Self::Formula900 => 1.35,
            Self::FormulaGp9 => 1.05,
        }
    }

    fn high_freq_rolloff_hz(self) -> f64 {
        match self {
            Self::Formula250 => 14_200.0,
            Self::Formula456 => 17_500.0,
            Self::Formula900 => 19_500.0,
            Self::FormulaGp9 => 22_500.0,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CalibrationTapeSpeed {
    Ips7_5,
    #[default]
    Ips15,
    Ips30,
}

impl CalibrationTapeSpeed {
    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::Ips7_5 => 0,
            Self::Ips15 => 1,
            Self::Ips30 => 2,
        }
    }

    pub fn inches_per_second(self) -> f64 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    pub fn meters_per_second(self) -> f64 {
        self.inches_per_second() * 0.0254
    }

    pub fn head_bump_center_hz(self) -> f64 {
        match self {
            Self::Ips7_5 => 55.0,
            Self::Ips15 => 85.0,
            Self::Ips30 => 130.0,
        }
    }

    pub fn head_bump_q(self) -> f64 {
        match self {
            Self::Ips7_5 => 1.35,
            Self::Ips15 => 1.20,
            Self::Ips30 => 1.05,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CalibrationConsoleTopology {
    BritishVca,
    #[default]
    AmericanDiscrete,
    TubeBus,
}

impl CalibrationConsoleTopology {
    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::BritishVca => 0,
            Self::AmericanDiscrete => 1,
            Self::TubeBus => 2,
        }
    }

    fn even_asymmetry(self) -> f64 {
        match self {
            Self::BritishVca => 0.012,
            Self::AmericanDiscrete => 0.048,
            Self::TubeBus => 0.088,
        }
    }

    fn odd_drive(self) -> f64 {
        match self {
            Self::BritishVca => 0.58,
            Self::AmericanDiscrete => 0.44,
            Self::TubeBus => 0.52,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CalibrationEqStandard {
    #[default]
    Nab,
    Ccir,
    Aes,
}

impl CalibrationEqStandard {
    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::Nab => 0,
            Self::Ccir => 1,
            Self::Aes => 2,
        }
    }

    fn high_shelf_trim_db(self) -> f64 {
        match self {
            Self::Nab => 0.0,
            Self::Ccir => 0.45,
            Self::Aes => 0.80,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonicSweepConfig {
    pub formula: CalibrationTapeFormula,
    pub speed: CalibrationTapeSpeed,
    pub topology: CalibrationConsoleTopology,
    pub eq_standard: CalibrationEqStandard,
    pub drive_db: f64,
    pub bias_trim_db: f64,
    pub head_gap_um: f64,
    pub reference_dbfs: f64,
    pub sample_rate_hz: u32,
}

impl Default for HarmonicSweepConfig {
    fn default() -> Self {
        Self {
            formula: CalibrationTapeFormula::Formula456,
            speed: CalibrationTapeSpeed::Ips15,
            topology: CalibrationConsoleTopology::AmericanDiscrete,
            eq_standard: CalibrationEqStandard::Nab,
            drive_db: 0.0,
            bias_trim_db: 0.0,
            head_gap_um: 2.5,
            reference_dbfs: DEFAULT_VU_REFERENCE_DBFS,
            sample_rate_hz: 48_000,
        }
    }
}

impl HarmonicSweepConfig {
    pub fn sanitized(&self) -> Self {
        Self {
            formula: self.formula,
            speed: self.speed,
            topology: self.topology,
            eq_standard: self.eq_standard,
            drive_db: sanitize_clamped(self.drive_db, -12.0, 18.0, 0.0),
            bias_trim_db: sanitize_clamped(self.bias_trim_db, -3.0, 3.0, 0.0),
            head_gap_um: sanitize_clamped(self.head_gap_um, 1.5, 6.0, 2.5),
            reference_dbfs: sanitize_clamped(
                self.reference_dbfs,
                -24.0,
                -8.0,
                DEFAULT_VU_REFERENCE_DBFS,
            ),
            sample_rate_hz: self.sample_rate_hz.clamp(44_100, 192_000),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonicSpectrum {
    pub fundamental_hz: f64,
    pub h1_db: f64,
    pub h2_db: f64,
    pub h3_db: f64,
    pub h4_db: f64,
    pub h5_db: f64,
    pub h2_ratio: f64,
    pub h3_ratio: f64,
    pub h4_ratio: f64,
    pub h5_ratio: f64,
    pub thd_percent: f64,
    pub thd_db: f64,
    pub even_odd_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrequencyResponsePoint {
    pub freq_hz: f64,
    pub magnitude_db: f64,
    pub head_bump_db: f64,
    pub gap_loss_db: f64,
    pub topology_tilt_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonicSweepReport {
    pub config: HarmonicSweepConfig,
    pub harmonics: HarmonicSpectrum,
    pub frequency_response: Vec<FrequencyResponsePoint>,
    pub head_bump_peak_hz: f64,
    pub head_bump_peak_db: f64,
    pub high_freq_minus_3db_hz: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonicFeatureSummary {
    pub thd_percent: f64,
    pub thd_db: f64,
    pub h2_db: f64,
    pub h3_db: f64,
    pub even_odd_ratio: f64,
    pub head_bump_peak_hz: f64,
    pub head_bump_peak_db: f64,
    pub high_freq_minus_3db_hz: f64,
}

fn evaluate_analog_transfer(sample: f64, cfg: &HarmonicSweepConfig) -> f64 {
    let drive_gain = db_to_linear(cfg.drive_db) * cfg.formula.drive_sensitivity();
    let bias_linearization = 1.0 - 0.045 * cfg.bias_trim_db;
    let x = sample * drive_gain * bias_linearization;

    let tape_asym = 0.018 * cfg.formula.saturation_softness();
    let tape_core = (x + tape_asym * x * x).tanh() - tape_asym * (x * x) * 0.22;

    let topo_even = cfg.topology.even_asymmetry();
    let topo_odd = cfg.topology.odd_drive();
    let tx_in = tape_core * (1.0 + 0.35 * topo_odd);
    let tx_out = (tx_in + topo_even * tx_in * tx_in).tanh() / (1.0 + 0.35 * topo_odd);

    canonicalize_f64(tx_out)
}

fn compute_harmonic_spectrum(cfg: &HarmonicSweepConfig) -> HarmonicSpectrum {
    let n = COHERENT_DFT_SAMPLES;
    let mut processed = [0.0_f64; COHERENT_DFT_SAMPLES];
    let nominal_amp = 0.32;

    for (idx, slot) in processed.iter_mut().enumerate() {
        let phase = (2.0 * PI * (idx as f64)) / (n as f64);
        let input = nominal_amp * phase.sin();
        *slot = evaluate_analog_transfer(input, cfg);
    }

    let mut mags = [0.0_f64; 6];
    for (k, mag_slot) in mags.iter_mut().enumerate().skip(1) {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (idx, &y) in processed.iter().enumerate() {
            let angle = (2.0 * PI * (k as f64) * (idx as f64)) / (n as f64);
            re += y * angle.cos();
            im -= y * angle.sin();
        }
        *mag_slot = (2.0 / (n as f64)) * re.hypot(im);
    }

    let h1 = mags[1].max(1e-12);
    let h2_ratio = canonicalize_f64(mags[2] / h1);
    let h3_ratio = canonicalize_f64(mags[3] / h1);
    let h4_ratio = canonicalize_f64(mags[4] / h1);
    let h5_ratio = canonicalize_f64(mags[5] / h1);

    let thd_linear =
        (h2_ratio * h2_ratio + h3_ratio * h3_ratio + h4_ratio * h4_ratio + h5_ratio * h5_ratio)
            .sqrt();
    let thd_percent = round_deterministic(thd_linear * 100.0, 1_000_000.0);
    let thd_db = round_deterministic(linear_to_db(thd_linear), 1_000_000.0);

    let even_energy = (h2_ratio * h2_ratio + h4_ratio * h4_ratio).sqrt();
    let odd_energy = (h3_ratio * h3_ratio + h5_ratio * h5_ratio).sqrt();
    let even_odd_ratio = if odd_energy > 1e-12 {
        round_deterministic(even_energy / odd_energy, 1_000_000.0)
    } else {
        0.0
    };

    HarmonicSpectrum {
        fundamental_hz: FUNDAMENTAL_TEST_HZ,
        h1_db: 0.0,
        h2_db: round_deterministic(linear_to_db(h2_ratio), 1_000_000.0),
        h3_db: round_deterministic(linear_to_db(h3_ratio), 1_000_000.0),
        h4_db: round_deterministic(linear_to_db(h4_ratio), 1_000_000.0),
        h5_db: round_deterministic(linear_to_db(h5_ratio), 1_000_000.0),
        h2_ratio: round_deterministic(h2_ratio, 1_000_000.0),
        h3_ratio: round_deterministic(h3_ratio, 1_000_000.0),
        h4_ratio: round_deterministic(h4_ratio, 1_000_000.0),
        h5_ratio: round_deterministic(h5_ratio, 1_000_000.0),
        thd_percent,
        thd_db,
        even_odd_ratio,
    }
}

fn evaluate_head_bump_db(freq_hz: f64, cfg: &HarmonicSweepConfig) -> f64 {
    let f0 = cfg.speed.head_bump_center_hz();
    let q = cfg.speed.head_bump_q();
    let peak_gain = cfg.formula.head_bump_gain_db();
    let ratio = freq_hz / f0;
    let inv_ratio = f0 / freq_hz;
    let denom = 1.0 + q * q * (ratio - inv_ratio).powi(2);
    let bump = peak_gain / denom;

    let sub_rolloff_hz = f0 * 0.36;
    let sub_ratio = sub_rolloff_hz / freq_hz;
    let sub_loss = -10.0 * (1.0 + sub_ratio.powi(4)).log10();

    canonicalize_f64(bump + sub_loss)
}

fn evaluate_gap_and_bias_loss_db(freq_hz: f64, cfg: &HarmonicSweepConfig) -> f64 {
    let gap_m = cfg.head_gap_um * 1e-6;
    let velocity_mps = cfg.speed.meters_per_second();
    let arg = PI * gap_m * freq_hz / velocity_mps;
    let aperture = if arg < 1e-6 {
        1.0
    } else {
        (arg.sin() / arg).abs().max(1e-4)
    };
    let aperture_db = 20.0 * aperture.log10();

    let speed_factor = (cfg.speed.inches_per_second() / 15.0).powf(0.42);
    let bias_factor = 10.0_f64.powf(-cfg.bias_trim_db * 0.045);
    let fc =
        (cfg.formula.high_freq_rolloff_hz() * speed_factor * bias_factor).clamp(6_000.0, 40_000.0);
    let self_demag_db = -10.0 * (1.0 + (freq_hz / fc).powi(2)).log10();

    let shelf_weight = (freq_hz / (freq_hz + 3_500.0)).clamp(0.0, 1.0);
    let eq_trim_db = cfg.eq_standard.high_shelf_trim_db() * shelf_weight;

    canonicalize_f64(aperture_db + self_demag_db + eq_trim_db)
}

fn evaluate_topology_tilt_db(freq_hz: f64, topology: CalibrationConsoleTopology) -> f64 {
    match topology {
        CalibrationConsoleTopology::BritishVca => {
            let sub = -0.35 / (1.0 + (freq_hz / 45.0).powi(2));
            let air = 0.25 * (freq_hz / (freq_hz + 6_000.0));
            canonicalize_f64(sub + air)
        }
        CalibrationConsoleTopology::AmericanDiscrete => {
            let low_mid = 0.45 / (1.0 + ((freq_hz / 220.0) - (220.0 / freq_hz)).powi(2));
            let hf = -0.25 * (freq_hz / (freq_hz + 10_000.0));
            canonicalize_f64(low_mid + hf)
        }
        CalibrationConsoleTopology::TubeBus => {
            let warmth = 0.55 / (1.0 + (freq_hz / 180.0).powi(2));
            let silk = -0.85 * (freq_hz / (freq_hz + 9_000.0)).powi(2);
            canonicalize_f64(warmth + silk)
        }
    }
}

pub fn run_harmonic_sweep(config: &HarmonicSweepConfig) -> HarmonicSweepReport {
    let clean_cfg = config.sanitized();
    let harmonics = compute_harmonic_spectrum(&clean_cfg);

    let log_span = (MAX_SWEEP_FREQ_HZ / MIN_SWEEP_FREQ_HZ).ln();
    let mut frequency_response = Vec::with_capacity(FREQUENCY_GRID_POINTS);

    let mut head_bump_peak_hz = clean_cfg.speed.head_bump_center_hz();
    let mut head_bump_peak_db = f64::NEG_INFINITY;
    let mut high_freq_minus_3db_hz = MAX_SWEEP_FREQ_HZ;
    let mut found_hf_rolloff = false;

    for i in 0..FREQUENCY_GRID_POINTS {
        let t = (i as f64) / ((FREQUENCY_GRID_POINTS - 1) as f64);
        let freq_hz = round_deterministic(MIN_SWEEP_FREQ_HZ * (t * log_span).exp(), 10_000.0);
        let head_bump_db =
            round_deterministic(evaluate_head_bump_db(freq_hz, &clean_cfg), 1_000_000.0);
        let gap_loss_db = round_deterministic(
            evaluate_gap_and_bias_loss_db(freq_hz, &clean_cfg),
            1_000_000.0,
        );
        let topology_tilt_db = round_deterministic(
            evaluate_topology_tilt_db(freq_hz, clean_cfg.topology),
            1_000_000.0,
        );
        let magnitude_db =
            round_deterministic(head_bump_db + gap_loss_db + topology_tilt_db, 1_000_000.0);

        if freq_hz <= 350.0 && head_bump_db > head_bump_peak_db {
            head_bump_peak_db = head_bump_db;
            head_bump_peak_hz = freq_hz;
        }
        if !found_hf_rolloff && freq_hz >= 2_000.0 && magnitude_db <= -3.0 {
            high_freq_minus_3db_hz = freq_hz;
            found_hf_rolloff = true;
        }

        frequency_response.push(FrequencyResponsePoint {
            freq_hz,
            magnitude_db,
            head_bump_db,
            gap_loss_db,
            topology_tilt_db,
        });
    }

    if !head_bump_peak_db.is_finite() {
        head_bump_peak_db = 0.0;
    }

    HarmonicSweepReport {
        config: clean_cfg,
        harmonics,
        frequency_response,
        head_bump_peak_hz,
        head_bump_peak_db,
        high_freq_minus_3db_hz,
    }
}

pub fn summarize_harmonic_sweep(report: &HarmonicSweepReport) -> HarmonicFeatureSummary {
    HarmonicFeatureSummary {
        thd_percent: report.harmonics.thd_percent,
        thd_db: report.harmonics.thd_db,
        h2_db: report.harmonics.h2_db,
        h3_db: report.harmonics.h3_db,
        even_odd_ratio: report.harmonics.even_odd_ratio,
        head_bump_peak_hz: report.head_bump_peak_hz,
        head_bump_peak_db: report.head_bump_peak_db,
        high_freq_minus_3db_hz: report.high_freq_minus_3db_hz,
    }
}
