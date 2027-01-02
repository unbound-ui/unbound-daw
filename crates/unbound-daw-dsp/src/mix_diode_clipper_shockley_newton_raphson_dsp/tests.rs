use core::fmt::Write;

use super::{
    DiodeBranchParams, DiodeClipperConfig, DiodeClipperError, DiodeMaterial, OversamplingFactor,
    ShockleyDiodeClipperDsp, abs_f64, cos_f64, db_to_linear, exp_f64, sin_f64,
};

struct FixedBuf<const N: usize> {
    data: [u8; N],
    len: usize,
}

impl<const N: usize> FixedBuf<N> {
    fn new() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.data[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> Write for FixedBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let take = bytes.len().min(avail);
        self.data[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

fn build_dsp(cfg: DiodeClipperConfig) -> ShockleyDiodeClipperDsp {
    match ShockleyDiodeClipperDsp::new(cfg) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "创建 DSP 失败: {err}");
            loop {}
        }
    }
}

fn sample_sine(freq_hz: f64, sample_rate_hz: f64, index: usize, amp: f64) -> f32 {
    let phase = core::f64::consts::TAU * freq_hz * (index as f64) / sample_rate_hz;
    (amp * sin_f64(phase)) as f32
}

#[test]
fn test_math_helpers_accuracy() {
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-11);
    assert!(abs_f64(exp_f64(-1.0) - (1.0 / core::f64::consts::E)) < 1.0e-11);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(core::f64::consts::FRAC_PI_2) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(core::f64::consts::PI) + 1.0) < 1.0e-10);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(20.0) - 10.0) < 1.0e-9);
    assert!(abs_f64(db_to_linear(-20.0) - 0.1) < 1.0e-10);
}

#[test]
fn test_default_config_and_thermal_voltage() {
    let cfg = DiodeClipperConfig::default();
    assert!(cfg.validate().is_ok());
    let dsp = build_dsp(cfg);
    let vt = dsp.thermal_voltage_v();
    assert!(abs_f64(vt - 0.025852) < 1.0e-4);
    assert!(dsp.effective_forward_thermal_v() > dsp.effective_reverse_thermal_v());
}

#[test]
fn test_error_messages_are_chinese() {
    let errors = [
        DiodeClipperError::InvalidSampleRate,
        DiodeClipperError::InvalidTemperature,
        DiodeClipperError::InvalidResistance,
        DiodeClipperError::InvalidCapacitance,
        DiodeClipperError::InvalidSaturationCurrent,
        DiodeClipperError::InvalidIdeality,
        DiodeClipperError::InvalidDiodeCount,
        DiodeClipperError::InvalidGain,
        DiodeClipperError::InvalidBias,
        DiodeClipperError::InvalidMix,
        DiodeClipperError::InvalidCutoff,
        DiodeClipperError::InvalidSolverParams,
    ];
    for err in errors {
        let mut buf = FixedBuf::<256>::new();
        let _ = write!(&mut buf, "{err}");
        let msg = buf.as_str();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| c >= '\u{4e00}' && c <= '\u{9fff}'));
    }

    let mut cfg = DiodeClipperConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(DiodeClipperError::InvalidSampleRate));

    cfg = DiodeClipperConfig::default();
    cfg.forward.series_count = 0;
    assert_eq!(cfg.validate(), Err(DiodeClipperError::InvalidDiodeCount));

    cfg = DiodeClipperConfig::default();
    cfg.drive_db = f64::NAN;
    assert_eq!(cfg.validate(), Err(DiodeClipperError::InvalidGain));

    cfg = DiodeClipperConfig::default();
    cfg.dry_wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(DiodeClipperError::InvalidMix));
}

#[test]
fn test_silence_produces_silence() {
    let cfg = DiodeClipperConfig::default();
    let mut dsp = build_dsp(cfg);
    let mut buf = [0.0f32; 128];
    dsp.process_block(&mut buf);
    for &s in &buf {
        assert!(s.is_finite());
        assert!(abs_f64(f64::from(s)) < 1.0e-12);
    }
    assert!(dsp.diagnostics_left().last_converged);
}

#[test]
fn test_asymmetric_clipping_and_convergence() {
    let mut cfg = DiodeClipperConfig::default_silicon_asymmetric(48_000.0);
    cfg.oversampling = OversamplingFactor::X1;
    cfg.parasitic_capacitance_f = 0.0;
    cfg.dc_block_enabled = false;
    cfg.drive_db = 18.0;
    let mut dsp = build_dsp(cfg);

    let mut max_pos = 0.0f32;
    let mut min_neg = 0.0f32;
    let mut i = 0;
    while i < 512 {
        let x = sample_sine(1_000.0, 48_000.0, i, 0.8);
        let y = dsp.process_sample(x);
        assert!(y.is_finite());
        if y > max_pos {
            max_pos = y;
        }
        if y < min_neg {
            min_neg = y;
        }
        i += 1;
    }
    assert!(max_pos > abs_f64(f64::from(min_neg)) as f32 * 1.3);
    let diag = dsp.diagnostics_left();
    assert!(diag.last_converged);
    assert!(diag.last_residual_a < 1.0e-8);
    assert_eq!(diag.total_fallback_count, 0);
}

#[test]
fn test_asymmetric_thermal_voltage_shifts_knee() {
    let mut cold_cfg = DiodeClipperConfig::default_silicon_asymmetric(48_000.0);
    cold_cfg.oversampling = OversamplingFactor::X1;
    cold_cfg.parasitic_capacitance_f = 0.0;
    cold_cfg.dc_block_enabled = false;
    cold_cfg.forward = DiodeBranchParams::from_material(DiodeMaterial::Silicon, 1, -30.0);
    cold_cfg.reverse = DiodeBranchParams::from_material(DiodeMaterial::Silicon, 1, -30.0);

    let mut hot_cfg = cold_cfg;
    hot_cfg.forward.temp_offset_c = 60.0;
    hot_cfg.reverse.temp_offset_c = 60.0;

    let mut cold_dsp = build_dsp(cold_cfg);
    let mut hot_dsp = build_dsp(hot_cfg);

    assert!(hot_dsp.effective_forward_thermal_v() > cold_dsp.effective_forward_thermal_v());
    let y_cold = cold_dsp.process_sample(1.0);
    let y_hot = hot_dsp.process_sample(1.0);
    assert!(y_cold.is_finite() && y_hot.is_finite());
    assert!(y_hot > y_cold);
}

#[test]
fn test_oversampling_modes_and_latency() {
    let modes = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
        OversamplingFactor::X8,
    ];
    for mode in modes {
        let mut cfg = DiodeClipperConfig::default_silicon_asymmetric(48_000.0);
        cfg.oversampling = mode;
        cfg.drive_db = 12.0;
        let mut dsp = build_dsp(cfg);
        if mode == OversamplingFactor::X1 {
            assert_eq!(dsp.latency_samples(), 0);
        } else {
            assert!(dsp.latency_samples() > 0);
        }
        let mut i = 0;
        while i < 256 {
            let x = sample_sine(1_200.0, 48_000.0, i, 0.7);
            let y = dsp.process_sample(x);
            assert!(y.is_finite());
            i += 1;
        }
    }
}

#[test]
fn test_extreme_drive_and_non_finite_input_sanitization() {
    let mut cfg = DiodeClipperConfig::default_silicon_asymmetric(48_000.0);
    cfg.drive_db = 48.0;
    cfg.oversampling = OversamplingFactor::X4;
    let mut dsp = build_dsp(cfg);
    let inputs = [
        0.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        10.0,
        -10.0,
        0.5,
        -0.5,
    ];
    for x in inputs {
        let y = dsp.process_sample(x);
        assert!(y.is_finite());
    }
}

#[test]
fn test_dc_blocker_reduces_asymmetric_offset() {
    let mut no_block = DiodeClipperConfig::default_silicon_asymmetric(48_000.0);
    no_block.oversampling = OversamplingFactor::X1;
    no_block.parasitic_capacitance_f = 0.0;
    no_block.dc_block_enabled = false;
    no_block.drive_db = 24.0;

    let mut with_block = no_block;
    with_block.dc_block_enabled = true;
    with_block.dc_block_cutoff_hz = 25.0;

    let mut dsp_raw = build_dsp(no_block);
    let mut dsp_blk = build_dsp(with_block);

    let mut sum_raw = 0.0f64;
    let mut sum_blk = 0.0f64;
    let total = 4_800usize;
    let skip = 2_400usize;
    let mut i = 0;
    while i < total {
        let x = sample_sine(440.0, 48_000.0, i, 0.9);
        let y1 = dsp_raw.process_sample(x);
        let y2 = dsp_blk.process_sample(x);
        if i >= skip {
            sum_raw += f64::from(y1);
            sum_blk += f64::from(y2);
        }
        i += 1;
    }
    let avg_raw = abs_f64(sum_raw / ((total - skip) as f64));
    let avg_blk = abs_f64(sum_blk / ((total - skip) as f64));
    assert!(avg_blk < avg_raw * 0.25);
}

#[test]
fn test_dry_bypass_matches_input() {
    let mut cfg = DiodeClipperConfig::default();
    cfg.oversampling = OversamplingFactor::X1;
    cfg.dry_wet_mix = 0.0;
    let mut dsp = build_dsp(cfg);
    let mut i = 0;
    while i < 64 {
        let x = sample_sine(500.0, 48_000.0, i, 0.6);
        let y = dsp.process_sample(x);
        assert!(abs_f64(f64::from(y - x)) < 1.0e-6);
        i += 1;
    }
}

#[test]
fn test_stereo_independence_and_reset_determinism() {
    let cfg = DiodeClipperConfig::default_silicon_asymmetric(48_000.0);
    let mut dsp = build_dsp(cfg);
    let mut l1 = [0.0f32; 64];
    let mut r1 = [0.0f32; 64];
    let mut i = 0;
    while i < 64 {
        l1[i] = sample_sine(800.0, 48_000.0, i, 0.5);
        r1[i] = -l1[i];
        i += 1;
    }
    let orig_l = l1;
    let orig_r = r1;
    dsp.process_stereo_block(&mut l1, &mut r1);

    dsp.reset();
    let mut l2 = orig_l;
    let mut r2 = orig_r;
    dsp.process_stereo_block(&mut l2, &mut r2);

    let mut j = 0;
    while j < 64 {
        assert_eq!(l1[j].to_bits(), l2[j].to_bits());
        assert_eq!(r1[j].to_bits(), r2[j].to_bits());
        j += 1;
    }
}

#[test]
fn test_all_diode_materials_validate_and_process() {
    let materials = [
        DiodeMaterial::Silicon,
        DiodeMaterial::Germanium,
        DiodeMaterial::Schottky,
        DiodeMaterial::LedRed,
        DiodeMaterial::Custom,
    ];
    for mat in materials {
        assert!(!mat.label_zh().is_empty());
        let mut cfg = DiodeClipperConfig::default_silicon_asymmetric(48_000.0);
        cfg.oversampling = OversamplingFactor::X1;
        cfg.forward = DiodeBranchParams::from_material(mat, 1, 0.0);
        cfg.reverse = DiodeBranchParams::from_material(mat, 1, 0.0);
        let mut dsp = build_dsp(cfg);
        let y_pos = dsp.process_sample(0.9);
        assert!(y_pos.is_finite());
        assert!(y_pos > 0.0);
    }
}
