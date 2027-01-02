use super::*;

fn make_sine_sample(sample_rate_hz: f32, freq_hz: f32, frame: usize) -> f32 {
    let phase =
        core::f64::consts::TAU * (freq_hz as f64) * (frame as f64) / (sample_rate_hz as f64);
    sin_f64(phase) as f32
}

fn new_widener(config: HaasCombSafeConfig) -> StereoHaasCombSafeWidener {
    match StereoHaasCombSafeWidener::new(config) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            loop {}
        }
    }
}

#[test]
fn test_default_config_is_valid_and_initializes() {
    let cfg = HaasCombSafeConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    let w = new_widener(cfg);
    assert_eq!(w.config(), cfg);
    assert_eq!(w.telemetry().processed_frames, 0);
}

#[test]
fn test_validation_rejects_invalid_ranges() {
    let base = HaasCombSafeConfig::default();

    let mut c = base;
    c.sample_rate_hz = 10_000.0;
    assert_eq!(c.validate(), Err(HaasError::InvalidSampleRate));

    let mut c = base;
    c.delay_ms = 0.1;
    assert_eq!(c.validate(), Err(HaasError::InvalidDelayMs));

    let mut c = base;
    c.delay_ms = 50.0;
    assert_eq!(c.validate(), Err(HaasError::InvalidDelayMs));

    let mut c = base;
    c.mono_crossover_hz = 20.0;
    assert_eq!(c.validate(), Err(HaasError::InvalidCrossoverHz));

    let mut c = base;
    c.width = 2.5;
    assert_eq!(c.validate(), Err(HaasError::InvalidWidth));

    let mut c = base;
    c.mix = -0.1;
    assert_eq!(c.validate(), Err(HaasError::InvalidMix));

    let mut c = base;
    c.damping_hz = 800.0;
    assert_eq!(c.validate(), Err(HaasError::InvalidDampingHz));

    let mut c = base;
    c.pan_compensation_db = 9.0;
    assert_eq!(c.validate(), Err(HaasError::InvalidPanCompDb));

    let mut c = base;
    c.correlation_floor = 0.99;
    assert_eq!(c.validate(), Err(HaasError::InvalidCorrelationFloor));

    let mut c = base;
    c.mono_guard_strength = 1.2;
    assert_eq!(c.validate(), Err(HaasError::InvalidMonoGuard));

    let mut c = base;
    c.smoothing_ms = 0.0;
    assert_eq!(c.validate(), Err(HaasError::InvalidSmoothingMs));
}

#[test]
fn test_error_display_is_simplified_chinese() {
    let errors = [
        HaasError::InvalidSampleRate,
        HaasError::InvalidDelayMs,
        HaasError::InvalidCrossoverHz,
        HaasError::InvalidWidth,
        HaasError::InvalidMix,
        HaasError::InvalidDampingHz,
        HaasError::InvalidPanCompDb,
        HaasError::InvalidCorrelationFloor,
        HaasError::InvalidMonoGuard,
        HaasError::InvalidSmoothingMs,
        HaasError::NonFiniteParameter,
        HaasError::BufferLengthMismatch,
        HaasError::InterleavedLengthOdd,
    ];
    for err in errors {
        let mut buf = [0u8; 192];
        let mut len = 0usize;
        struct SliceWriter<'a> {
            buf: &'a mut [u8],
            len: &'a mut usize,
        }
        impl fmt::Write for SliceWriter<'_> {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                let bytes = s.as_bytes();
                if *self.len + bytes.len() > self.buf.len() {
                    return Err(fmt::Error);
                }
                self.buf[*self.len..*self.len + bytes.len()].copy_from_slice(bytes);
                *self.len += bytes.len();
                Ok(())
            }
        }
        let mut writer = SliceWriter {
            buf: &mut buf,
            len: &mut len,
        };
        let res = fmt::Write::write_fmt(&mut writer, format_args!("{err}"));
        assert!(res.is_ok());
        assert!(len > 6);
        let text = match core::str::from_utf8(&buf[..len]) {
            Ok(s) => s,
            Err(_) => {
                assert!(false);
                ""
            }
        };
        let has_cjk = text
            .chars()
            .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch));
        assert!(has_cjk);
    }
}

#[test]
fn test_math_helpers_accuracy() {
    let s = sin_f64(core::f64::consts::FRAC_PI_6);
    assert!((s - 0.5).abs() < 1.0e-6);

    let c = cos_f64(core::f64::consts::FRAC_PI_3);
    assert!((c - 0.5).abs() < 1.0e-6);

    let sq = sqrt_f64(2.0);
    assert!((sq - core::f64::consts::SQRT_2).abs() < 1.0e-10);

    let db_lin = db_to_linear_f64(-6.020_599_913_279_624);
    assert!((db_lin - 0.5).abs() < 1.0e-4);

    let back_db = linear_to_db_f64(0.5);
    assert!((back_db + 6.020_599_913_279_624).abs() < 1.0e-3);
}

#[test]
fn test_mono_safe_side_mode_cancels_comb_in_mono_sum() {
    let cfg = HaasCombSafeConfig {
        sample_rate_hz: 48_000.0,
        delay_ms: 10.0,
        mono_crossover_hz: 180.0,
        width: 1.4,
        mix: 1.0,
        damping_hz: 9_000.0,
        mode: CombSafeMode::MonoSafeSide,
        mono_guard_enabled: false,
        ..HaasCombSafeConfig::default()
    };
    let mut w_zero = new_widener(HaasCombSafeConfig { width: 0.0, ..cfg });
    let mut w_wide = new_widener(cfg);

    let mut max_mono_diff = 0.0f32;
    let mut max_side_energy = 0.0f32;
    let sr = cfg.sample_rate_hz;
    for i in 0..4_096 {
        let x = 0.5 * make_sine_sample(sr, 450.0, i) + 0.3 * make_sine_sample(sr, 1_100.0, i);
        let (l0, r0) = w_zero.process_sample(x, x);
        let (lw, rw) = w_wide.process_sample(x, x);
        let m0 = 0.5 * (l0 + r0);
        let mw = 0.5 * (lw + rw);
        let diff = (mw - m0).abs();
        if diff > max_mono_diff {
            max_mono_diff = diff;
        }
        let side = 0.5 * (lw - rw).abs();
        if side > max_side_energy {
            max_side_energy = side;
        }
    }
    assert!(
        max_mono_diff < 1.0e-5,
        "单声道折叠误差过大: {max_mono_diff}"
    );
    assert!(max_side_energy > 0.05, "未产生预期立体声展宽能量");
    assert_eq!(w_wide.telemetry().comb_risk_db, 0.0);
}

#[test]
fn test_low_frequency_stays_mono() {
    let cfg = HaasCombSafeConfig {
        sample_rate_hz: 48_000.0,
        delay_ms: 15.0,
        mono_crossover_hz: 240.0,
        width: 1.5,
        mix: 1.0,
        mode: CombSafeMode::MonoSafeSide,
        mono_guard_enabled: false,
        ..HaasCombSafeConfig::default()
    };
    let mut w = new_widener(cfg);
    let mut side_rms_acc = 0.0f64;
    let mut mid_rms_acc = 0.0f64;
    for i in 0..6_000 {
        let x = 0.6 * make_sine_sample(cfg.sample_rate_hz, 55.0, i);
        let (l, r) = w.process_sample(x, x);
        if i >= 2_000 {
            let m = 0.5 * ((l as f64) + (r as f64));
            let s = 0.5 * ((l as f64) - (r as f64));
            mid_rms_acc += m * m;
            side_rms_acc += s * s;
        }
    }
    let ratio = sqrt_f64(side_rms_acc / mid_rms_acc.max(1.0e-12));
    assert!(ratio < 0.08, "超低频泄漏到侧声道比例过高: {ratio}");
}

#[test]
fn test_balanced_allpass_and_classic_damped_modes_run_cleanly() {
    for mode in [CombSafeMode::BalancedAllPass, CombSafeMode::ClassicDamped] {
        for lead in [HaasLeadChannel::Left, HaasLeadChannel::Right] {
            let cfg = HaasCombSafeConfig {
                mode,
                lead_channel: lead,
                mix: 0.8,
                width: 1.1,
                delay_ms: 9.0,
                ..HaasCombSafeConfig::default()
            };
            let mut w = new_widener(cfg);
            for i in 0..2_048 {
                let l = 0.4 * make_sine_sample(cfg.sample_rate_hz, 620.0, i);
                let r = 0.4 * make_sine_sample(cfg.sample_rate_hz, 625.0, i);
                let (ol, or) = w.process_sample(l, r);
                assert!(ol.is_finite());
                assert!(or.is_finite());
            }
            let score = w.estimate_comb_safe_score();
            assert!((0.0..=1.0).contains(&score));
        }
    }
}

#[test]
fn test_non_finite_input_is_sanitized() {
    let mut w = new_widener(HaasCombSafeConfig::default());
    let (l, r) = w.process_sample(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(w.telemetry().non_finite_clamped, 2);

    let (l2, r2) = w.process_sample(0.25, -0.25);
    assert!(l2.is_finite());
    assert!(r2.is_finite());
}

#[test]
fn test_block_and_interleaved_processing_and_errors() {
    let mut w = new_widener(HaasCombSafeConfig::default());
    let mut l = [0.2f32; 8];
    let mut r = [0.2f32; 7];
    assert_eq!(
        w.process_block_in_place(&mut l, &mut r),
        Err(HaasError::BufferLengthMismatch)
    );

    let mut odd = [0.1f32; 5];
    assert_eq!(
        w.process_interleaved_in_place(&mut odd),
        Err(HaasError::InterleavedLengthOdd)
    );

    let mut blk_l = [0.3f32; 64];
    let mut blk_r = [0.3f32; 64];
    let mut ilv = [0.3f32; 128];
    let mut w_ilv = new_widener(HaasCombSafeConfig::default());
    assert_eq!(w.process_block_in_place(&mut blk_l, &mut blk_r), Ok(()));
    assert_eq!(w_ilv.process_interleaved_in_place(&mut ilv), Ok(()));
    for i in 0..64 {
        assert!((blk_l[i] - ilv[2 * i]).abs() < 1.0e-6);
        assert!((blk_r[i] - ilv[2 * i + 1]).abs() < 1.0e-6);
    }
}

#[test]
fn test_runtime_setters_update_config_and_reset() {
    let mut w = new_widener(HaasCombSafeConfig::default());
    assert_eq!(w.set_delay_ms(20.0), Ok(()));
    assert_eq!(w.set_width(1.6), Ok(()));
    assert_eq!(w.set_mix(0.5), Ok(()));
    w.set_mode(CombSafeMode::BalancedAllPass);
    w.set_lead_channel(HaasLeadChannel::Right);

    assert_eq!(w.set_delay_ms(0.0), Err(HaasError::InvalidDelayMs));
    assert_eq!(w.set_width(-0.5), Err(HaasError::InvalidWidth));
    assert_eq!(w.set_mix(1.5), Err(HaasError::InvalidMix));

    assert!((w.estimate_first_comb_notch_hz() - 25.0).abs() < 1.0e-3);
    w.reset();
    assert_eq!(w.telemetry().processed_frames, 0);
    assert!((w.telemetry().effective_delay_ms - 20.0).abs() < 1.0e-2);
}

#[test]
fn test_update_config_changes_sample_rate_cleanly() {
    let mut w = new_widener(HaasCombSafeConfig::default());
    let updated = HaasCombSafeConfig {
        sample_rate_hz: 96_000.0,
        delay_ms: 8.0,
        mono_crossover_hz: 200.0,
        damping_hz: 12_000.0,
        ..HaasCombSafeConfig::default()
    };
    assert_eq!(w.update_config(updated), Ok(()));
    assert_eq!(w.config().sample_rate_hz, 96_000.0);
    for i in 0..512 {
        let s = make_sine_sample(96_000.0, 1_000.0, i);
        let (l, r) = w.process_sample(s, s);
        assert!(l.is_finite());
        assert!(r.is_finite());
    }
}
