use core::f32::consts::PI;

use super::{
    BusGlueCompressor, BusGlueConfig, BusGlueError, KneeMode, MakeupGainMode, ReleaseMode,
    compute_auto_makeup_db, compute_gain_reduction_db,
};

fn db_to_lin(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

fn lin_to_db(lin: f32) -> f32 {
    20.0 * lin.max(1.0e-12).log10()
}

fn generate_sine(freq_hz: f32, sample_rate_hz: f32, amp: f32, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * PI * freq_hz * (i as f32) / sample_rate_hz;
            amp * phase.sin()
        })
        .collect()
}

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = buf.iter().map(|s| s * s).sum();
    (sum_sq / (buf.len() as f32)).sqrt()
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn validates_config_and_returns_chinese_errors() {
    let invalid_cases = [
        BusGlueConfig {
            sample_rate_hz: 1_000.0,
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            threshold_db: 5.0,
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            ratio: 0.5,
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            attack_ms: 0.01,
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            release_mode: ReleaseMode::FixedMs(5.0),
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            knee_mode: KneeMode::Soft { width_db: 0.1 },
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            makeup_mode: MakeupGainMode::ManualDb(40.0),
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            sidechain_hpf_hz: 10.0,
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            dry_wet: 1.5,
            ..BusGlueConfig::default()
        },
        BusGlueConfig {
            stereo_link: -0.1,
            ..BusGlueConfig::default()
        },
    ];

    for cfg in invalid_cases {
        let err = match BusGlueCompressor::new(cfg) {
            Ok(_) => panic!("expected invalid config error"),
            Err(e) => e,
        };
        assert!(contains_cjk(&err.to_string()));
    }

    let mismatch_msg = BusGlueError::ChannelLengthMismatch.to_string();
    let odd_msg = BusGlueError::OddInterleavedLength.to_string();
    assert!(contains_cjk(&mismatch_msg));
    assert!(contains_cjk(&odd_msg));
}

#[test]
fn hard_and_soft_knee_transfer_curve_behavior() {
    let thr = -12.0;
    let ratio = 4.0;
    let width = 6.0;

    let hard_below = compute_gain_reduction_db(-13.0, thr, ratio, KneeMode::Hard);
    let hard_at = compute_gain_reduction_db(-12.0, thr, ratio, KneeMode::Hard);
    let hard_above = compute_gain_reduction_db(-4.0, thr, ratio, KneeMode::Hard);

    assert_eq!(hard_below, 0.0);
    assert_eq!(hard_at, 0.0);
    assert!((hard_above - (-6.0)).abs() < 1.0e-4);

    let soft_below =
        compute_gain_reduction_db(-16.0, thr, ratio, KneeMode::Soft { width_db: width });
    let soft_at = compute_gain_reduction_db(-12.0, thr, ratio, KneeMode::Soft { width_db: width });
    let soft_above =
        compute_gain_reduction_db(-4.0, thr, ratio, KneeMode::Soft { width_db: width });

    assert_eq!(soft_below, 0.0);
    assert!(soft_at < 0.0);
    assert!(soft_at > hard_above);
    assert!((soft_above - hard_above).abs() < 1.0e-4);
}

#[test]
fn sidechain_hpf_reduces_sub_bass_pumping() {
    let sr = 48_000.0;
    let frames = 4_800;
    let sub_l = generate_sine(40.0, sr, db_to_lin(-3.0), frames);
    let sub_r = sub_l.clone();

    let mut cfg_no_hpf = BusGlueConfig {
        sample_rate_hz: sr,
        threshold_db: -18.0,
        ratio: 4.0,
        attack_ms: 1.0,
        release_mode: ReleaseMode::FixedMs(100.0),
        knee_mode: KneeMode::Hard,
        makeup_mode: MakeupGainMode::ManualDb(0.0),
        sidechain_hpf_enabled: false,
        sidechain_hpf_hz: 150.0,
        dry_wet: 1.0,
        stereo_link: 1.0,
        bypass: false,
    };
    let mut comp_no_hpf = match BusGlueCompressor::new(cfg_no_hpf) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let mut l1 = sub_l.clone();
    let mut r1 = sub_r.clone();
    let m1 = match comp_no_hpf.process_stereo_slice(&mut l1, &mut r1) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };

    cfg_no_hpf.sidechain_hpf_enabled = true;
    let mut comp_hpf = match BusGlueCompressor::new(cfg_no_hpf) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let mut l2 = sub_l;
    let mut r2 = sub_r;
    let m2 = match comp_hpf.process_stereo_slice(&mut l2, &mut r2) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };

    assert!(m1.max_gain_reduction_db < -6.0);
    assert!(m2.max_gain_reduction_db > m1.max_gain_reduction_db + 3.0);
}

#[test]
fn adaptive_auto_release_switches_longer_under_sustained_load() {
    let sr = 48_000.0;
    let cfg = BusGlueConfig {
        sample_rate_hz: sr,
        threshold_db: -24.0,
        ratio: 10.0,
        attack_ms: 0.5,
        release_mode: ReleaseMode::Auto,
        knee_mode: KneeMode::Hard,
        makeup_mode: MakeupGainMode::ManualDb(0.0),
        sidechain_hpf_enabled: false,
        dry_wet: 1.0,
        stereo_link: 1.0,
        ..BusGlueConfig::default()
    };

    let mut comp = match BusGlueCompressor::new(cfg) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };

    let mut short_l = generate_sine(1_000.0, sr, db_to_lin(-1.0), 48);
    let mut short_r = short_l.clone();
    let short_metrics = match comp.process_stereo_slice(&mut short_l, &mut short_r) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };

    let mut long_l = generate_sine(1_000.0, sr, db_to_lin(-1.0), 48_000);
    let mut long_r = long_l.clone();
    let long_metrics = match comp.process_stereo_slice(&mut long_l, &mut long_r) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };

    assert!(long_metrics.effective_release_ms > short_metrics.effective_release_ms + 200.0);
}

#[test]
fn auto_makeup_gain_boosts_compressed_signal() {
    let sr = 48_000.0;
    let auto_db = compute_auto_makeup_db(-16.0, 4.0, KneeMode::Soft { width_db: 6.0 });
    assert!(auto_db > 0.5 && auto_db <= 24.0);

    let cfg = BusGlueConfig {
        sample_rate_hz: sr,
        threshold_db: -16.0,
        ratio: 4.0,
        attack_ms: 2.0,
        release_mode: ReleaseMode::Auto,
        knee_mode: KneeMode::Soft { width_db: 6.0 },
        makeup_mode: MakeupGainMode::Auto,
        sidechain_hpf_enabled: false,
        dry_wet: 1.0,
        stereo_link: 1.0,
        ..BusGlueConfig::default()
    };
    let mut comp = match BusGlueCompressor::new(cfg) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    assert!((comp.applied_makeup_db() - auto_db).abs() < 1.0e-5);

    let mut l = generate_sine(1_000.0, sr, db_to_lin(-6.0), 4_800);
    let mut r = l.clone();
    let in_rms_db = lin_to_db(rms(&l));
    let metrics = match comp.process_stereo_slice(&mut l, &mut r) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    let out_rms_db = lin_to_db(rms(&l[2_400..]));
    assert!(metrics.max_gain_reduction_db < -2.0);
    assert!(out_rms_db > in_rms_db - 4.0);
}

#[test]
fn dry_wet_mix_interpolates_linearly_and_bypass_is_transparent() {
    let sr = 48_000.0;
    let base_cfg = BusGlueConfig {
        sample_rate_hz: sr,
        threshold_db: -20.0,
        ratio: 10.0,
        attack_ms: 0.5,
        release_mode: ReleaseMode::FixedMs(100.0),
        knee_mode: KneeMode::Hard,
        makeup_mode: MakeupGainMode::ManualDb(0.0),
        sidechain_hpf_enabled: false,
        dry_wet: 0.0,
        stereo_link: 1.0,
        bypass: false,
        ..BusGlueConfig::default()
    };

    let src = generate_sine(1_000.0, sr, 0.8, 1_024);
    let mut l_dry = src.clone();
    let mut r_dry = src.clone();
    let mut comp_dry = match BusGlueCompressor::new(base_cfg) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    if let Err(e) = comp_dry.process_stereo_slice(&mut l_dry, &mut r_dry) {
        panic!("{e}");
    }
    for (a, b) in l_dry.iter().zip(src.iter()) {
        assert!((a - b).abs() < 1.0e-6);
    }

    let mut cfg_wet = base_cfg;
    cfg_wet.dry_wet = 1.0;
    let mut l_wet = src.clone();
    let mut r_wet = src.clone();
    let mut comp_wet = match BusGlueCompressor::new(cfg_wet) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    if let Err(e) = comp_wet.process_stereo_slice(&mut l_wet, &mut r_wet) {
        panic!("{e}");
    }

    let mut cfg_half = base_cfg;
    cfg_half.dry_wet = 0.5;
    let mut l_half = src.clone();
    let mut r_half = src.clone();
    let mut comp_half = match BusGlueCompressor::new(cfg_half) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    if let Err(e) = comp_half.process_stereo_slice(&mut l_half, &mut r_half) {
        panic!("{e}");
    }

    for i in 0..src.len() {
        let expected = 0.5 * l_dry[i] + 0.5 * l_wet[i];
        assert!((l_half[i] - expected).abs() < 1.0e-5);
    }

    let mut cfg_bypass = cfg_wet;
    cfg_bypass.bypass = true;
    let mut comp_bypass = match BusGlueCompressor::new(cfg_bypass) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let mut lb = src.clone();
    let mut rb = src.clone();
    if let Err(e) = comp_bypass.process_stereo_slice(&mut lb, &mut rb) {
        panic!("{e}");
    }
    assert_eq!(lb, src);
    assert_eq!(rb, src);
}

#[test]
fn stereo_link_preserves_image_and_dual_mono_decouples() {
    let sr = 48_000.0;
    let frames = 2_400;
    let mut loud_l = generate_sine(1_000.0, sr, 0.9, frames);
    let mut quiet_r = generate_sine(1_000.0, sr, 0.05, frames);

    let cfg_linked = BusGlueConfig {
        sample_rate_hz: sr,
        threshold_db: -20.0,
        ratio: 10.0,
        attack_ms: 0.5,
        release_mode: ReleaseMode::FixedMs(100.0),
        knee_mode: KneeMode::Hard,
        makeup_mode: MakeupGainMode::ManualDb(0.0),
        sidechain_hpf_enabled: false,
        dry_wet: 1.0,
        stereo_link: 1.0,
        ..BusGlueConfig::default()
    };
    let mut comp_linked = match BusGlueCompressor::new(cfg_linked) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    if let Err(e) = comp_linked.process_stereo_slice(&mut loud_l, &mut quiet_r) {
        panic!("{e}");
    }
    let linked_right_rms = rms(&quiet_r[1_200..]);

    let mut loud_l2 = generate_sine(1_000.0, sr, 0.9, frames);
    let mut quiet_r2 = generate_sine(1_000.0, sr, 0.05, frames);
    let mut cfg_unlinked = cfg_linked;
    cfg_unlinked.stereo_link = 0.0;
    let mut comp_unlinked = match BusGlueCompressor::new(cfg_unlinked) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    if let Err(e) = comp_unlinked.process_stereo_slice(&mut loud_l2, &mut quiet_r2) {
        panic!("{e}");
    }
    let unlinked_right_rms = rms(&quiet_r2[1_200..]);

    assert!(linked_right_rms < unlinked_right_rms * 0.5);
}

#[test]
fn protects_against_nan_inf_and_denormals() {
    let mut comp = match BusGlueCompressor::new(BusGlueConfig::default()) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let mut left = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-35,
        0.25,
        -0.25,
    ];
    let mut right = [f32::NEG_INFINITY, f32::NAN, 1.0e-40, 0.0, 0.25, -0.25];
    let metrics = match comp.process_stereo_slice(&mut left, &mut right) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };

    assert!(metrics.sanitized_sample_count >= 4);
    for sample in left.iter().chain(right.iter()) {
        assert!(sample.is_finite());
        assert!(*sample == 0.0 || sample.abs() >= 1.0e-20);
    }
    assert!(comp.current_gain_reduction_db().is_finite());
    assert!(comp.effective_release_ms().is_finite());
}

#[test]
fn external_sidechain_and_interleaved_guards() {
    let mut comp = match BusGlueCompressor::new(BusGlueConfig::default()) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };

    let mut odd = [0.0_f32; 3];
    assert_eq!(
        comp.process_interleaved(&mut odd),
        Err(BusGlueError::OddInterleavedLength)
    );

    let mut l = [0.2_f32; 4];
    let mut r = [0.2_f32; 3];
    assert_eq!(
        comp.process_stereo_slice(&mut l, &mut r),
        Err(BusGlueError::ChannelLengthMismatch)
    );

    let mut ml = [0.2_f32; 64];
    let mut mr = [0.2_f32; 64];
    let sc_l = [0.9_f32; 64];
    let sc_r = [0.9_f32; 64];
    let ext_metrics = match comp.process_with_external_sidechain(&mut ml, &mut mr, &sc_l, &sc_r) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(ext_metrics.frames_processed, 64);

    let mut interleaved = [0.3_f32; 128];
    let ilv_metrics = match comp.process_interleaved(&mut interleaved) {
        Ok(m) => m,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(ilv_metrics.frames_processed, 64);
    assert!(ilv_metrics.output_peak_lin.is_finite());
}
