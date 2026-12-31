use super::{DecorrelatorConfig, DecorrelatorError, DecorrelatorMode, SpatialDecorrelatorStereo};
use core::fmt::Write;

const TEST_BLOCK_LEN: usize = 2048;

struct StackText {
    buf: [u8; 256],
    len: usize,
}

impl StackText {
    const fn new() -> Self {
        Self {
            buf: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.buf[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for StackText {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.len);
        let take = bytes.len().min(avail);
        self.buf[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

fn fill_noise_block(out: &mut [f32]) {
    let mut state = 0x51A7_E93D_4C2B_1107_u64;
    for sample in out.iter_mut() {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let bits = ((state >> 32) as u32) as f32;
        *sample = (bits / (u32::MAX as f32)) * 2.0 - 1.0;
    }
}

#[test]
fn config_validation_rejects_invalid_values_with_chinese_messages() {
    let mut cfg = DecorrelatorConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = match SpatialDecorrelatorStereo::new(cfg) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err, DecorrelatorError::InvalidSampleRate(100.0));
    let mut text = StackText::new();
    let _ = write!(&mut text, "{err}");
    assert!(text.as_str().contains("采样率"));

    cfg = DecorrelatorConfig::default();
    cfg.width = 1.5;
    assert_eq!(cfg.validate(), Err(DecorrelatorError::InvalidWidth(1.5)));
    assert!(SpatialDecorrelatorStereo::new(cfg).is_err());

    cfg = DecorrelatorConfig::default();
    cfg.diffusion = f32::NAN;
    assert!(matches!(
        cfg.validate(),
        Err(DecorrelatorError::InvalidDiffusion(_))
    ));

    cfg = DecorrelatorConfig::default();
    cfg.mono_anchor_hz = 5.0;
    assert_eq!(
        cfg.validate(),
        Err(DecorrelatorError::InvalidMonoAnchorHz(5.0))
    );

    cfg = DecorrelatorConfig::default();
    cfg.meter_window_ms = 1.0;
    assert_eq!(
        cfg.validate(),
        Err(DecorrelatorError::InvalidMeterWindowMs(1.0))
    );

    cfg = DecorrelatorConfig::default();
    cfg.min_safe_correlation = 2.0;
    assert_eq!(
        cfg.validate(),
        Err(DecorrelatorError::InvalidMinSafeCorrelation(2.0))
    );

    cfg = DecorrelatorConfig::default();
    cfg.dry_wet_mix = -0.1;
    assert_eq!(cfg.validate(), Err(DecorrelatorError::InvalidMix(-0.1)));
}

#[test]
fn zero_width_produces_exact_mono_with_unity_correlation() -> Result<(), DecorrelatorError> {
    let cfg = DecorrelatorConfig {
        width: 0.0,
        ..DecorrelatorConfig::default()
    };
    let mut proc = SpatialDecorrelatorStereo::new(cfg)?;
    let mut input = [0.0_f32; TEST_BLOCK_LEN];
    let mut left = [0.0_f32; TEST_BLOCK_LEN];
    let mut right = [0.0_f32; TEST_BLOCK_LEN];
    fill_noise_block(&mut input);

    let tel = proc.process_block(&input, &mut left, &mut right)?;
    for i in 0..TEST_BLOCK_LEN {
        assert!((left[i] - right[i]).abs() < 1.0e-6);
        assert!((left[i] - input[i]).abs() < 1.0e-6);
    }
    assert!(tel.correlation > 0.999);
    assert!(tel.mono_fold_loss_db.abs() < 0.01);
    assert!(tel.mono_compatible);
    Ok(())
}

#[test]
fn mono_safe_ms_decorrelates_while_cancelling_side_in_mono_fold() -> Result<(), DecorrelatorError> {
    let cfg = DecorrelatorConfig {
        mode: DecorrelatorMode::MonoSafeMs,
        width: 1.0,
        diffusion: 0.9,
        mono_anchor_hz: 160.0,
        mono_guard_enabled: false,
        ..DecorrelatorConfig::default()
    };
    let mut proc = SpatialDecorrelatorStereo::new(cfg)?;
    let mut input = [0.0_f32; TEST_BLOCK_LEN];
    let mut left = [0.0_f32; TEST_BLOCK_LEN];
    let mut right = [0.0_f32; TEST_BLOCK_LEN];
    fill_noise_block(&mut input);

    let tel = proc.process_block(&input, &mut left, &mut right)?;
    assert!(tel.correlation < 0.75);
    assert!(tel.rms_side > 0.05);

    let mut folded_energy = 0.0_f64;
    let mut side_energy = 0.0_f64;
    for i in 256..TEST_BLOCK_LEN {
        let folded = SpatialDecorrelatorStereo::fold_to_mono(left[i], right[i]);
        let side = 0.5 * (left[i] - right[i]);
        folded_energy += (folded as f64) * (folded as f64);
        side_energy += (side as f64) * (side as f64);
    }
    assert!(folded_energy > 0.01);
    assert!(side_energy > 0.01);

    let mut ref_cfg = cfg;
    ref_cfg.width = 1.0;
    ref_cfg.diffusion = 0.0;
    let mut proc_zero_diff = SpatialDecorrelatorStereo::new(ref_cfg)?;
    let mut left_z = [0.0_f32; TEST_BLOCK_LEN];
    let mut right_z = [0.0_f32; TEST_BLOCK_LEN];
    let _ = proc_zero_diff.process_block(&input, &mut left_z, &mut right_z)?;
    for i in 0..TEST_BLOCK_LEN {
        let m1 = SpatialDecorrelatorStereo::fold_to_mono(left[i], right[i]);
        let m2 = SpatialDecorrelatorStereo::fold_to_mono(left_z[i], right_z[i]);
        assert!((m1 - m2).abs() < 1.0e-5);
    }
    Ok(())
}

#[test]
fn dual_allpass_mode_reduces_correlation_and_preserves_energy() -> Result<(), DecorrelatorError> {
    let cfg = DecorrelatorConfig {
        mode: DecorrelatorMode::DualAllpass,
        width: 1.0,
        diffusion: 0.9,
        mono_anchor_hz: 120.0,
        mono_guard_enabled: false,
        ..DecorrelatorConfig::default()
    };
    let mut proc = SpatialDecorrelatorStereo::new(cfg)?;
    let mut input = [0.0_f32; TEST_BLOCK_LEN];
    let mut left = [0.0_f32; TEST_BLOCK_LEN];
    let mut right = [0.0_f32; TEST_BLOCK_LEN];
    fill_noise_block(&mut input);

    let tel = proc.process_block(&input, &mut left, &mut right)?;
    let corr = SpatialDecorrelatorStereo::analyze_stereo_pair_correlation(&left, &right)?;
    assert!(corr < 0.7);
    assert!(tel.peak_left > 0.1);
    assert!(tel.peak_right > 0.1);
    Ok(())
}

#[test]
fn low_frequency_sine_stays_mono_compatible() -> Result<(), DecorrelatorError> {
    let cfg = DecorrelatorConfig {
        sample_rate_hz: 48_000.0,
        mode: DecorrelatorMode::MonoSafeMs,
        width: 1.0,
        diffusion: 0.9,
        mono_anchor_hz: 240.0,
        mono_guard_enabled: false,
        ..DecorrelatorConfig::default()
    };
    let mut proc = SpatialDecorrelatorStereo::new(cfg)?;
    let mut input = [0.0_f32; TEST_BLOCK_LEN];
    let mut left = [0.0_f32; TEST_BLOCK_LEN];
    let mut right = [0.0_f32; TEST_BLOCK_LEN];
    let freq_hz = 60.0_f64;
    let sr = 48_000.0_f64;
    for (i, sample) in input.iter_mut().enumerate() {
        let phase = core::f64::consts::TAU * freq_hz * (i as f64) / sr;
        let x = phase.rem_euclid(core::f64::consts::TAU) - core::f64::consts::PI;
        let t = if x > core::f64::consts::FRAC_PI_2 {
            core::f64::consts::PI - x
        } else if x < -core::f64::consts::FRAC_PI_2 {
            -core::f64::consts::PI - x
        } else {
            x
        };
        let t2 = t * t;
        *sample = (t * (1.0 - t2 / 6.0 + (t2 * t2) / 120.0 - (t2 * t2 * t2) / 5040.0)) as f32;
    }

    let tel = proc.process_block(&input, &mut left, &mut right)?;
    assert!(tel.correlation > 0.85);
    assert!(tel.mono_compatible);
    Ok(())
}

#[test]
fn buffer_mismatch_and_non_finite_inputs_return_errors() -> Result<(), DecorrelatorError> {
    let mut proc = SpatialDecorrelatorStereo::new(DecorrelatorConfig::default())?;
    let input = [0.0_f32; 8];
    let mut left = [0.0_f32; 8];
    let mut right_short = [0.0_f32; 4];
    assert_eq!(
        proc.process_block(&input, &mut left, &mut right_short),
        Err(DecorrelatorError::BufferLengthMismatch {
            input_len: 8,
            left_len: 8,
            right_len: 4,
        })
    );

    let bad_input = [0.1, 0.2, f32::INFINITY, 0.0];
    let mut l4 = [0.0_f32; 4];
    let mut r4 = [0.0_f32; 4];
    assert_eq!(
        proc.process_block(&bad_input, &mut l4, &mut r4),
        Err(DecorrelatorError::NonFiniteInput {
            index: 2,
            value: f32::INFINITY,
        })
    );
    Ok(())
}

#[test]
fn mono_guard_engages_when_correlation_drops_below_threshold() -> Result<(), DecorrelatorError> {
    let cfg = DecorrelatorConfig {
        mode: DecorrelatorMode::MonoSafeMs,
        width: 1.0,
        diffusion: 0.95,
        mono_anchor_hz: 40.0,
        meter_window_ms: 10.0,
        min_safe_correlation: 0.8,
        mono_guard_enabled: true,
        ..DecorrelatorConfig::default()
    };
    let mut proc = SpatialDecorrelatorStereo::new(cfg)?;
    let mut input = [0.0_f32; TEST_BLOCK_LEN];
    let mut left = [0.0_f32; TEST_BLOCK_LEN];
    let mut right = [0.0_f32; TEST_BLOCK_LEN];
    fill_noise_block(&mut input);

    let tel = proc.process_block(&input, &mut left, &mut right)?;
    assert!(tel.mono_guard_active);
    assert!(tel.effective_width_scale < 0.99);
    Ok(())
}

#[test]
fn reset_restores_deterministic_output() -> Result<(), DecorrelatorError> {
    let mut proc = SpatialDecorrelatorStereo::new(DecorrelatorConfig::default())?;
    let mut input = [0.0_f32; 256];
    let mut l1 = [0.0_f32; 256];
    let mut r1 = [0.0_f32; 256];
    let mut l2 = [0.0_f32; 256];
    let mut r2 = [0.0_f32; 256];
    fill_noise_block(&mut input);

    let _ = proc.process_block(&input, &mut l1, &mut r1)?;
    proc.reset();
    let _ = proc.process_block(&input, &mut l2, &mut r2)?;

    for i in 0..256 {
        assert_eq!(l1[i], l2[i]);
        assert_eq!(r1[i], r2[i]);
    }
    Ok(())
}
