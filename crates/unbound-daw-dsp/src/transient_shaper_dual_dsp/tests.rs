use super::{
    BandShapeParams, DualBandMode, DualTransientShaper, StereoLinkMode, TransientShaperConfig,
    TransientShaperError, db_to_linear, linear_to_db,
};

fn build_shaper(config: TransientShaperConfig, fs: f64) -> DualTransientShaper {
    match DualTransientShaper::new(config, fs) {
        Ok(shaper) => shaper,
        Err(err) => {
            assert!(false, "创建瞬态塑形器失败: {err}");
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_inputs_in_zh() {
    let cfg = TransientShaperConfig::default();

    assert_eq!(
        DualTransientShaper::new(cfg, 0.0).err(),
        Some(TransientShaperError::InvalidSampleRate)
    );
    assert_eq!(
        DualTransientShaper::new(cfg, f64::NAN).err(),
        Some(TransientShaperError::InvalidSampleRate)
    );

    let mut bad_amount = cfg;
    bad_amount.high_band.attack_amount = 1.5;
    assert_eq!(
        DualTransientShaper::new(bad_amount, 48_000.0).err(),
        Some(TransientShaperError::InvalidBandAmount)
    );

    let mut bad_atk = cfg;
    bad_atk.low_band.fast_attack_ms = 15.0;
    bad_atk.low_band.slow_attack_ms = 12.0;
    assert_eq!(
        DualTransientShaper::new(bad_atk, 48_000.0).err(),
        Some(TransientShaperError::InvalidAttackTime)
    );

    let mut bad_rel = cfg;
    bad_rel.high_band.fast_release_ms = 100.0;
    bad_rel.high_band.slow_release_ms = 80.0;
    assert_eq!(
        DualTransientShaper::new(bad_rel, 48_000.0).err(),
        Some(TransientShaperError::InvalidReleaseTime)
    );

    let mut bad_xo = cfg;
    bad_xo.crossover_hz = 12_000.0;
    assert_eq!(
        DualTransientShaper::new(bad_xo, 48_000.0).err(),
        Some(TransientShaperError::InvalidCrossoverFrequency)
    );

    let mut bad_gain = cfg;
    bad_gain.output_gain_db = 30.0;
    assert_eq!(
        DualTransientShaper::new(bad_gain, 48_000.0).err(),
        Some(TransientShaperError::InvalidOutputGain)
    );

    let mut bad_mix = cfg;
    bad_mix.dry_wet = -0.1;
    assert_eq!(
        DualTransientShaper::new(bad_mix, 48_000.0).err(),
        Some(TransientShaperError::InvalidDryWet)
    );

    let mut bad_smooth = cfg;
    bad_smooth.smoothing_ms = 0.1;
    assert_eq!(
        DualTransientShaper::new(bad_smooth, 48_000.0).err(),
        Some(TransientShaperError::InvalidSmoothingTime)
    );
}

#[test]
fn neutral_config_is_transparent_and_zero_latency() {
    let cfg = TransientShaperConfig {
        soft_clip_protect: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg, 48_000.0);
    assert_eq!(shaper.latency_samples(), 0);

    for i in 0..512_u32 {
        let x = ((i as f64) * 0.037).fract() * 0.6 - 0.3;
        let (out_l, out_r) = shaper.process_sample_f64(x, -x * 0.7);
        assert!((out_l - x).abs() < 1.0e-12);
        assert!((out_r - (-x * 0.7)).abs() < 1.0e-12);
    }
    assert_eq!(shaper.telemetry().processed_frames, 512);
    assert_eq!(shaper.telemetry().clipped_samples, 0);
}

#[test]
fn attack_boost_amplifies_transient_peak() {
    let base_cfg = TransientShaperConfig {
        mode: DualBandMode::FullBand,
        link_mode: StereoLinkMode::Linked,
        high_band: BandShapeParams {
            attack_amount: 0.9,
            sustain_amount: 0.0,
            fast_attack_ms: 0.2,
            fast_release_ms: 20.0,
            slow_attack_ms: 40.0,
            slow_release_ms: 250.0,
        },
        soft_clip_protect: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(base_cfg, 48_000.0);

    let mut dry_peak = 0.0_f64;
    let mut wet_peak = 0.0_f64;
    for i in 0..480_u32 {
        let x: f64 = if (10..40).contains(&i) { 0.45 } else { 0.0 };
        dry_peak = if x.abs() > dry_peak {
            x.abs()
        } else {
            dry_peak
        };
        let (out_l, out_r) = shaper.process_sample_f64(x, x);
        assert!(out_l.is_finite() && out_r.is_finite());
        assert!((out_l - out_r).abs() < 1.0e-12);
        wet_peak = if out_l.abs() > wet_peak {
            out_l.abs()
        } else {
            wet_peak
        };
    }
    assert!(wet_peak > dry_peak * 1.15);
    assert!(shaper.telemetry().peak_attack_gain_db > 1.0);
}

#[test]
fn sustain_cut_reduces_tail_energy() {
    let cfg = TransientShaperConfig {
        mode: DualBandMode::FullBand,
        link_mode: StereoLinkMode::Linked,
        high_band: BandShapeParams {
            attack_amount: 0.0,
            sustain_amount: -0.95,
            fast_attack_ms: 0.5,
            fast_release_ms: 15.0,
            slow_attack_ms: 30.0,
            slow_release_ms: 350.0,
        },
        soft_clip_protect: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg, 48_000.0);

    let mut dry_tail_energy = 0.0_f64;
    let mut wet_tail_energy = 0.0_f64;
    for i in 0..4_800_u32 {
        let x = if i < 600 { 0.5 } else { 0.05 };
        let (out_l, _out_r) = shaper.process_sample_f64(x, x);
        if (700..2_200).contains(&i) {
            dry_tail_energy += x * x;
            wet_tail_energy += out_l * out_l;
        }
    }
    assert!(wet_tail_energy < dry_tail_energy * 0.75);
    assert!(shaper.telemetry().peak_sustain_gain_db < -1.0);
}

#[test]
fn dual_band_mode_processes_both_bands_independently() {
    let cfg = TransientShaperConfig {
        mode: DualBandMode::DualBand,
        link_mode: StereoLinkMode::Independent,
        crossover_hz: 800.0,
        low_band: BandShapeParams {
            attack_amount: 0.6,
            sustain_amount: -0.4,
            ..BandShapeParams::default()
        },
        high_band: BandShapeParams {
            attack_amount: 0.8,
            sustain_amount: 0.3,
            ..BandShapeParams::default()
        },
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg, 48_000.0);

    for i in 0..1_000_u32 {
        let l = if i % 200 < 20 { 0.5 } else { 0.08 };
        let r = if i % 2 == 0 { 0.25 } else { -0.25 };
        let (out_l, out_r) = shaper.process_sample_f64(l, r);
        assert!(out_l.is_finite() && out_r.is_finite());
    }
    let tel = shaper.telemetry();
    assert!(tel.low_band_peak > 0.0);
    assert!(tel.high_band_peak > 0.0);
}

#[test]
fn mid_side_mode_and_buffer_apis_work_and_validate() {
    let cfg = TransientShaperConfig {
        mode: DualBandMode::DualBand,
        link_mode: StereoLinkMode::MidSide,
        high_band: BandShapeParams {
            attack_amount: 0.5,
            sustain_amount: 0.2,
            ..BandShapeParams::default()
        },
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg, 48_000.0);

    let mut left = [0.2_f32; 8];
    let mut right = [0.1_f32; 7];
    assert_eq!(
        shaper.process_stereo_block(&mut left, &mut right).err(),
        Some(TransientShaperError::MismatchedChannelLength)
    );

    let mut odd = [0.0_f32; 5];
    assert_eq!(
        shaper.process_interleaved_stereo(&mut odd).err(),
        Some(TransientShaperError::OddInterleavedLength)
    );

    let mut right_ok = [0.1_f32; 8];
    assert!(
        shaper
            .process_stereo_block(&mut left, &mut right_ok)
            .is_ok()
    );

    let mut interleaved = [0.3_f32, -0.3, 0.5, -0.1, 0.0, 0.0];
    assert!(shaper.process_interleaved_stereo(&mut interleaved).is_ok());
    for s in interleaved {
        assert!(s.is_finite());
    }
}

#[test]
fn soft_clip_and_non_finite_sanitization_hold() {
    let cfg = TransientShaperConfig {
        output_gain_db: 18.0,
        soft_clip_protect: true,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg, 48_000.0);

    let (nan_l, nan_r) = shaper.process_sample_f64(f64::NAN, f64::INFINITY);
    assert_eq!(nan_l, 0.0);
    assert_eq!(nan_r, 0.0);

    let (hot_l, hot_r) = shaper.process_sample_f64(0.9, -0.9);
    assert!(hot_l.abs() <= 0.966);
    assert!(hot_r.abs() <= 0.966);
    assert!(shaper.telemetry().clipped_samples >= 1);
}

#[test]
fn db_and_linear_conversions_roundtrip() {
    for db in [-24.0_f64, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1.0e-5);
    }
    assert_eq!(linear_to_db(0.0), -240.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
}

#[test]
fn reset_clears_state_and_telemetry() {
    let mut shaper = build_shaper(TransientShaperConfig::default(), 48_000.0);
    let _ = shaper.process_sample_f64(0.8, -0.8);
    assert_eq!(shaper.telemetry().processed_frames, 1);
    shaper.reset();
    assert_eq!(shaper.telemetry().processed_frames, 0);
    assert_eq!(shaper.telemetry().max_output_abs, 0.0);
}
