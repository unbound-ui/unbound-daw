use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;

use super::config::{
    ConsoleCompMode, ConsoleEqTopology, ConsoleSignalOrder, ConsoleStripConfig,
    ConsoleTopologyKind, EqBandShape, FetRatioStep,
};
use super::crosstalk::ChannelToleranceProfile;
use super::engine::{ConsoleStripEngine, render_console_strip_offline};
use super::error::ConsoleStripError;
use super::filters_eq::evaluate_composite_magnitude_db;
use super::transformer::TRANSFORMER_OVERSAMPLE_LATENCY_SAMPLES;

const SR: f64 = 48_000.0;

fn goertzel_magnitude(samples: &[f64], target_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len() as f64;
    let omega = 2.0 * PI * target_hz / sample_rate_hz;
    let mut re = 0.0;
    let mut im = 0.0;
    for (idx, &sample) in samples.iter().enumerate() {
        let phase = omega * idx as f64;
        re += sample * phase.cos();
        im -= sample * phase.sin();
    }
    2.0 * (re * re + im * im).sqrt() / n
}

fn rms_db(samples: &[f64]) -> f64 {
    let energy: f64 = samples.iter().map(|&s| s * s).sum::<f64>() / samples.len().max(1) as f64;
    20.0 * energy.sqrt().max(1e-12).log10()
}

fn peak_db(samples: &[f64]) -> f64 {
    let peak = samples
        .iter()
        .fold(0.0_f64, |acc, &s| acc.max(s.abs()))
        .max(1e-12);
    20.0 * peak.log10()
}

#[test]
fn validation_rejects_invalid_sample_rate_and_parameters() {
    let cfg = ConsoleStripConfig::for_topology(ConsoleTopologyKind::British4000);
    assert!(matches!(
        ConsoleStripEngine::new(cfg, 0.0),
        Err(ConsoleStripError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        ConsoleStripEngine::new(cfg, f64::NAN),
        Err(ConsoleStripError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        ConsoleStripEngine::new(cfg, 1_000_000.0),
        Err(ConsoleStripError::InvalidSampleRate { .. })
    ));

    let mut bad_drive = cfg;
    bad_drive.transformer.drive_db = 40.0;
    assert!(matches!(
        ConsoleStripEngine::new(bad_drive, SR),
        Err(ConsoleStripError::OutOfRange { .. })
    ));

    let mut bad_nan = cfg;
    bad_nan.eq.low_mid.gain_db = f64::NAN;
    assert!(matches!(
        ConsoleStripEngine::new(bad_nan, SR),
        Err(ConsoleStripError::NonFiniteParameter { .. })
    ));

    let mut bad_crosstalk = cfg;
    bad_crosstalk.crosstalk.isolation_10khz_db = -10.0;
    assert!(matches!(
        ConsoleStripEngine::new(bad_crosstalk, SR),
        Err(ConsoleStripError::OutOfRange { .. })
    ));

    let mut engine = ConsoleStripEngine::new(cfg, SR).expect("valid config");
    let mut left = [0.0; 16];
    let mut right = [0.0; 8];
    assert!(matches!(
        engine.process_block(&mut left, &mut right),
        Err(ConsoleStripError::BufferLengthMismatch { .. })
    ));
}

#[test]
fn transformer_topology_differentiation_and_low_freq_flux_saturation() {
    let frames = 48_000;
    let mut composite_l = vec![0.0; frames];
    let mut composite_r = vec![0.0; frames];
    for i in 0..frames {
        let t = i as f64 / SR;
        let s = 0.45 * (2.0 * PI * 100.0 * t).sin() + 0.45 * (2.0 * PI * 1_000.0 * t).sin();
        composite_l[i] = s;
        composite_r[i] = s;
    }

    let make_tx_only_cfg = |topology: ConsoleTopologyKind| {
        let mut cfg = ConsoleStripConfig::for_topology(topology);
        cfg.transformer.enabled = true;
        cfg.transformer.drive_db = 6.0;
        cfg.filters.hpf_enabled = false;
        cfg.filters.lpf_enabled = false;
        cfg.eq.enabled = false;
        cfg.dynamics.enabled = false;
        cfg.dynamics.gate_enabled = false;
        cfg.crosstalk.enabled = false;
        cfg.crosstalk.tolerance_drift_enabled = false;
        cfg
    };

    let out_1073 = render_console_strip_offline(
        make_tx_only_cfg(ConsoleTopologyKind::Classic1073),
        SR,
        &composite_l,
        &composite_r,
    )
    .expect("render 1073");
    let out_4000 = render_console_strip_offline(
        make_tx_only_cfg(ConsoleTopologyKind::British4000),
        SR,
        &composite_l,
        &composite_r,
    )
    .expect("render 4000");

    let steady_1073 = &out_1073.left[9_600..];
    let steady_4000 = &out_4000.left[9_600..];

    let h2_1073 = goertzel_magnitude(steady_1073, 200.0, SR);
    let f1_1073 = goertzel_magnitude(steady_1073, 100.0, SR);
    let h2_4000 = goertzel_magnitude(steady_4000, 200.0, SR);
    let f1_4000 = goertzel_magnitude(steady_4000, 100.0, SR);

    let h2_ratio_1073_db = 20.0 * (h2_1073 / f1_1073.max(1e-12)).max(1e-12).log10();
    let h2_ratio_4000_db = 20.0 * (h2_4000 / f1_4000.max(1e-12)).max(1e-12).log10();
    assert!(
        h2_ratio_1073_db - h2_ratio_4000_db >= 6.0,
        "1073 2nd harmonic ({h2_ratio_1073_db:.2} dB) must exceed 4000 ({h2_ratio_4000_db:.2} dB) by >= 6 dB"
    );

    let f100_h2 = goertzel_magnitude(steady_1073, 200.0, SR);
    let f100_h3 = goertzel_magnitude(steady_1073, 300.0, SR);
    let dist_100 = (f100_h2 * f100_h2 + f100_h3 * f100_h3).sqrt() / f1_1073.max(1e-12);

    let f1k_fund = goertzel_magnitude(steady_1073, 1_000.0, SR);
    let f1k_h2 = goertzel_magnitude(steady_1073, 2_000.0, SR);
    let f1k_h3 = goertzel_magnitude(steady_1073, 3_000.0, SR);
    let dist_1k = (f1k_h2 * f1k_h2 + f1k_h3 * f1k_h3).sqrt() / f1k_fund.max(1e-12);

    assert!(
        dist_100 > dist_1k,
        "100 Hz flux distortion ({dist_100:.5}) must exceed 1 kHz distortion ({dist_1k:.5})"
    );

    let engine_enabled =
        ConsoleStripEngine::new(make_tx_only_cfg(ConsoleTopologyKind::AmericanApi), SR)
            .expect("api engine");
    assert_eq!(
        engine_enabled.latency_samples(),
        TRANSFORMER_OVERSAMPLE_LATENCY_SAMPLES
    );
    let mut cfg_disabled = make_tx_only_cfg(ConsoleTopologyKind::AmericanApi);
    cfg_disabled.transformer.enabled = false;
    let engine_disabled = ConsoleStripEngine::new(cfg_disabled, SR).expect("disabled tx engine");
    assert_eq!(engine_disabled.latency_samples(), 0);
}

#[test]
fn hpf_18db_and_lpf_12db_slopes_and_analytical_match() {
    let mut cfg = ConsoleStripConfig::for_topology(ConsoleTopologyKind::British4000);
    cfg.transformer.enabled = false;
    cfg.dynamics.enabled = false;
    cfg.crosstalk.enabled = false;
    cfg.crosstalk.tolerance_drift_enabled = false;
    cfg.eq.enabled = false;
    cfg.filters.hpf_enabled = true;
    cfg.filters.hpf_freq_hz = 200.0;
    cfg.filters.lpf_enabled = true;
    cfg.filters.lpf_freq_hz = 5_000.0;

    let hpf_100 =
        evaluate_composite_magnitude_db(&cfg.filters, &cfg.eq, 100.0, SR).expect("eval 100");
    let hpf_50 = evaluate_composite_magnitude_db(&cfg.filters, &cfg.eq, 50.0, SR).expect("eval 50");
    let hpf_slope = hpf_100 - hpf_50;
    assert!(
        (hpf_slope - 18.0).abs() <= 1.2,
        "HPF slope per octave should be ~18 dB, got {hpf_slope:.2} dB"
    );

    let lpf_5k =
        evaluate_composite_magnitude_db(&cfg.filters, &cfg.eq, 5_000.0, SR).expect("eval 5k");
    let lpf_10k =
        evaluate_composite_magnitude_db(&cfg.filters, &cfg.eq, 10_000.0, SR).expect("eval 10k");
    let lpf_drop = lpf_5k - lpf_10k;
    assert!(
        (lpf_drop - 9.5).abs() <= 2.5,
        "LPF drop from fc (-3 dB) to 2*fc (~-12 dB) should be ~9.5 dB, got {lpf_drop:.2} dB"
    );
    assert!(
        (lpf_10k - (-12.5)).abs() <= 2.0,
        "LPF attenuation at 2*fc should be ~-12 dB, got {lpf_10k:.2} dB"
    );

    let frames = 24_000;
    let test_freq = 1_000.0;
    let mut cfg_eq = cfg;
    cfg_eq.eq.enabled = true;
    cfg_eq.eq.low_mid.freq_hz = test_freq;
    cfg_eq.eq.low_mid.gain_db = 6.0;
    cfg_eq.eq.low_mid.q = 1.2;

    let analytical =
        evaluate_composite_magnitude_db(&cfg_eq.filters, &cfg_eq.eq, test_freq, SR).expect("eval");
    let input: Vec<f64> = (0..frames)
        .map(|i| 0.2 * (2.0 * PI * test_freq * i as f64 / SR).sin())
        .collect();
    let out = render_console_strip_offline(cfg_eq, SR, &input, &input).expect("render eq");
    let measured_gain_db = rms_db(&out.left[8_000..]) - rms_db(&input[8_000..]);
    assert!(
        (measured_gain_db - analytical).abs() <= 0.15,
        "measured {measured_gain_db:.3} dB vs analytical {analytical:.3} dB"
    );
}

#[test]
fn proportional_q_narrows_bandwidth_by_at_least_35_percent() {
    let mut cfg = ConsoleStripConfig::for_topology(ConsoleTopologyKind::AmericanApi);
    cfg.filters.hpf_enabled = false;
    cfg.filters.lpf_enabled = false;
    cfg.eq.enabled = true;
    cfg.eq.topology = ConsoleEqTopology::ProportionalQ;
    cfg.eq.low.enabled = false;
    cfg.eq.high_mid.enabled = false;
    cfg.eq.high.enabled = false;
    cfg.eq.low_mid.enabled = true;
    cfg.eq.low_mid.shape = EqBandShape::Bell;
    cfg.eq.low_mid.freq_hz = 1_000.0;
    cfg.eq.low_mid.q = 1.0;

    let measure_half_gain_bw = |gain_db: f64| -> f64 {
        let mut c = cfg;
        c.eq.low_mid.gain_db = gain_db;
        let peak =
            evaluate_composite_magnitude_db(&c.filters, &c.eq, 1_000.0, SR).expect("eval peak");
        let target = peak * 0.5;
        let mut f_low = 1_000.0;
        let mut f_high = 1_000.0;
        for step in 1..=2000 {
            let f = 1_000.0 * (0.5_f64).powf(step as f64 / 500.0);
            let mag = evaluate_composite_magnitude_db(&c.filters, &c.eq, f, SR).expect("eval low");
            if mag <= target {
                f_low = f;
                break;
            }
        }
        for step in 1..=2000 {
            let f = 1_000.0 * (2.0_f64).powf(step as f64 / 500.0);
            let mag = evaluate_composite_magnitude_db(&c.filters, &c.eq, f, SR).expect("eval high");
            if mag <= target {
                f_high = f;
                break;
            }
        }
        (f_high - f_low) / 1_000.0
    };

    let bw_3db = measure_half_gain_bw(3.0);
    let bw_12db = measure_half_gain_bw(12.0);
    let narrowing_pct = (1.0 - bw_12db / bw_3db) * 100.0;
    assert!(
        narrowing_pct >= 35.0,
        "ProportionalQ bandwidth narrowing from +3 dB ({bw_3db:.4}) to +12 dB ({bw_12db:.4}) was {narrowing_pct:.1}%, expected >= 35%"
    );
}

#[test]
fn dynamics_fet_attack_optical_dual_release_and_vca_ratio_accuracy() {
    let base_dyn_cfg = |mode: ConsoleCompMode| {
        let mut cfg = ConsoleStripConfig::for_topology(ConsoleTopologyKind::British4000);
        cfg.transformer.enabled = false;
        cfg.filters.hpf_enabled = false;
        cfg.filters.lpf_enabled = false;
        cfg.eq.enabled = false;
        cfg.crosstalk.enabled = false;
        cfg.crosstalk.tolerance_drift_enabled = false;
        cfg.dynamics.enabled = true;
        cfg.dynamics.mode = mode;
        cfg.dynamics.threshold_db = -20.0;
        cfg.dynamics.knee_db = 0.0;
        cfg.dynamics.mix = 1.0;
        cfg.dynamics.makeup_gain_db = 0.0;
        cfg
    };

    let mut fet_cfg = base_dyn_cfg(ConsoleCompMode::Fet);
    fet_cfg.dynamics.fet_ratio = FetRatioStep::Ratio8;
    fet_cfg.dynamics.attack_ms = 0.2;
    let mut fet_engine = ConsoleStripEngine::new(fet_cfg, SR).expect("fet engine");
    let mut gr_trace = Vec::with_capacity(480);
    for _ in 0..480 {
        let _ = fet_engine.process_frame(0.8, 0.8);
        gr_trace.push(fet_engine.telemetry().gain_reduction_db);
    }
    let steady_gr = gr_trace[479];
    assert!(steady_gr > 8.0);
    let target_63 = steady_gr * 0.63;
    let idx_63 = gr_trace
        .iter()
        .position(|&g| g >= target_63)
        .expect("FET reaches 63% GR");
    let attack_time_ms = (idx_63 as f64 / SR) * 1_000.0;
    assert!(
        attack_time_ms < 0.5,
        "FET 63% attack time was {attack_time_ms:.4} ms, expected < 0.5 ms"
    );

    let mut opt_cfg = base_dyn_cfg(ConsoleCompMode::Optical);
    opt_cfg.dynamics.ratio = 6.0;
    opt_cfg.dynamics.attack_ms = 10.0;
    opt_cfg.dynamics.release_ms = 1_200.0;
    let mut opt_engine = ConsoleStripEngine::new(opt_cfg, SR).expect("opt engine");
    for _ in 0..24_000 {
        let _ = opt_engine.process_frame(0.8, 0.8);
    }
    let gr_at_0 = opt_engine.telemetry().gain_reduction_db;
    assert!(gr_at_0 > 4.0);
    let mut rel_trace = Vec::with_capacity(76_800);
    for _ in 0..76_800 {
        let _ = opt_engine.process_frame(0.0, 0.0);
        rel_trace.push(opt_engine.telemetry().gain_reduction_db);
    }
    let gr_at_100ms = rel_trace[4_799];
    let gr_at_500ms = rel_trace[23_999];
    let gr_at_1500ms = rel_trace[71_999];
    let early_rate_db_per_s = (gr_at_0 - gr_at_100ms) / 0.1;
    let late_rate_db_per_s = (gr_at_500ms - gr_at_1500ms) / 1.0;
    assert!(
        early_rate_db_per_s > late_rate_db_per_s * 3.0,
        "Optical early release rate ({early_rate_db_per_s:.2} dB/s) must be strictly faster than 500-1500 ms ({late_rate_db_per_s:.2} dB/s)"
    );

    let mut vca_cfg = base_dyn_cfg(ConsoleCompMode::Vca);
    vca_cfg.dynamics.ratio = 4.0;
    vca_cfg.dynamics.attack_ms = 1.0;
    vca_cfg.dynamics.release_ms = 250.0;
    vca_cfg.dynamics.threshold_db = -24.0;

    let measure_vca_out_db = |in_db: f64| -> f64 {
        let amp = 10.0_f64.powf(in_db * 0.05);
        let frames = 24_000;
        let input: Vec<f64> = (0..frames)
            .map(|i| amp * (2.0 * PI * 1_000.0 * i as f64 / SR).sin())
            .collect();
        let out = render_console_strip_offline(vca_cfg, SR, &input, &input).expect("vca render");
        peak_db(&out.left[16_000..])
    };
    let out_minus12 = measure_vca_out_db(-12.0);
    let out_minus4 = measure_vca_out_db(-4.0);
    let expected_delta = (12.0 - 4.0) / 4.0;
    let actual_delta = out_minus4 - out_minus12;
    assert!(
        (actual_delta - expected_delta).abs() <= 0.25,
        "VCA 4:1 delta was {actual_delta:.3} dB, expected {expected_delta:.3} dB (±0.25 dB)"
    );

    let mut gate_cfg = base_dyn_cfg(ConsoleCompMode::Vca);
    gate_cfg.dynamics.enabled = false;
    gate_cfg.dynamics.gate_enabled = true;
    gate_cfg.dynamics.gate_threshold_db = -30.0;
    gate_cfg.dynamics.gate_range_db = -40.0;
    let quiet: Vec<f64> = (0..16_000)
        .map(|i| 0.005 * (2.0 * PI * 500.0 * i as f64 / SR).sin())
        .collect();
    let gate_out = render_console_strip_offline(gate_cfg, SR, &quiet, &quiet).expect("gate render");
    assert!(rms_db(&gate_out.left[10_000..]) < rms_db(&quiet[10_000..]) - 20.0);
}

#[test]
fn capacitive_bus_crosstalk_accuracy_and_frequency_slope() {
    let mut cfg = ConsoleStripConfig::for_topology(ConsoleTopologyKind::Classic1073);
    cfg.transformer.enabled = false;
    cfg.filters.hpf_enabled = false;
    cfg.filters.lpf_enabled = false;
    cfg.eq.enabled = false;
    cfg.dynamics.enabled = false;
    cfg.crosstalk.enabled = true;
    cfg.crosstalk.isolation_10khz_db = -54.0;
    cfg.crosstalk.tolerance_drift_enabled = false;

    let frames = 24_000;
    let zeros = vec![0.0; frames];

    let sine_10k: Vec<f64> = (0..frames)
        .map(|i| 0.5 * (2.0 * PI * 10_000.0 * i as f64 / SR).sin())
        .collect();
    let out_10k = render_console_strip_offline(cfg, SR, &sine_10k, &zeros).expect("10k crosstalk");
    let leak_10k_db = rms_db(&out_10k.right[4_000..]) - rms_db(&out_10k.left[4_000..]);
    assert!(
        (leak_10k_db - (-54.0)).abs() <= 1.5,
        "10 kHz crosstalk leakage was {leak_10k_db:.2} dB, expected -54.0 ± 1.5 dB"
    );

    let sine_100: Vec<f64> = (0..frames)
        .map(|i| 0.5 * (2.0 * PI * 100.0 * i as f64 / SR).sin())
        .collect();
    let out_100 =
        render_console_strip_offline(cfg, SR, &sine_100, &zeros).expect("100Hz crosstalk");
    let leak_100_db = rms_db(&out_100.right[4_000..]) - rms_db(&out_100.left[4_000..]);
    assert!(
        leak_10k_db - leak_100_db >= 12.0,
        "100 Hz crosstalk ({leak_100_db:.2} dB) must be at least 12 dB lower than 10 kHz ({leak_10k_db:.2} dB)"
    );

    let sym = ChannelToleranceProfile::derive(12345, false);
    assert_eq!(sym, ChannelToleranceProfile::symmetric());
    let d1 = ChannelToleranceProfile::derive(12345, true);
    let d2 = ChannelToleranceProfile::derive(12345, true);
    assert_eq!(d1, d2);
    assert_ne!(d1.gain_linear[0], d1.gain_linear[1]);
}

#[test]
fn order_switch_64_sample_crossfade_is_clickless() {
    let mut cfg = ConsoleStripConfig::for_topology(ConsoleTopologyKind::British4000);
    cfg.eq.low_mid.gain_db = 9.0;
    cfg.dynamics.threshold_db = -18.0;
    cfg.dynamics.ratio = 6.0;
    cfg.signal_order = ConsoleSignalOrder::PreFilterEqDyn;

    let mut engine = ConsoleStripEngine::new(cfg, SR).expect("engine");
    let mut prev_l = 0.0;
    let mut max_jump_during_fade = 0.0_f64;

    for i in 0..4_096 {
        let s = 0.35 * (2.0 * PI * 440.0 * i as f64 / SR).sin();
        if i == 2_000 {
            cfg.signal_order = ConsoleSignalOrder::PreFilterDynEq;
            engine.set_config(cfg).expect("switch order");
        }
        let (out_l, _out_r) = engine.process_frame(s, s);
        if (2_000..2_128).contains(&i) {
            max_jump_during_fade = max_jump_during_fade.max((out_l - prev_l).abs());
        }
        prev_l = out_l;
    }

    assert!(
        max_jump_during_fade < 0.08,
        "order switch produced excessive jump: {max_jump_during_fade:.5}"
    );
}

#[test]
fn rt_hot_path_zero_heap_allocations_and_nan_inf_denormal_immunity() {
    let mut cfg = ConsoleStripConfig::for_topology(ConsoleTopologyKind::Classic1073);
    cfg.filters.hpf_enabled = true;
    cfg.filters.lpf_enabled = true;
    cfg.eq.low.gain_db = 4.0;
    cfg.eq.high.gain_db = 3.0;
    cfg.dynamics.gate_enabled = true;

    let mut engine = ConsoleStripEngine::new(cfg, SR).expect("engine");
    let mut left = [0.25_f64; 128];
    let mut right = [-0.25_f64; 128];
    let mut left_f32 = [0.25_f32; 64];
    let mut right_f32 = [-0.25_f32; 64];

    assert_no_alloc(|| {
        let _ = engine.process_block(&mut left, &mut right);
        let _ = engine.process_block_f32(&mut left_f32, &mut right_f32);
        let mut next_cfg = cfg;
        next_cfg.signal_order = ConsoleSignalOrder::PreFilterDynEq;
        let _ = engine.set_config(next_cfg);
        let _ = engine.process_block(&mut left, &mut right);
        let _ = engine.telemetry();
    });

    let bad_samples = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e-308,
        -1e-308,
        0.0,
    ];
    for &bad in &bad_samples {
        let (out_l, out_r) = engine.process_frame(bad, bad);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
    }
    let tel = engine.telemetry();
    assert!(tel.input_peak_dbfs[0].is_finite());
    assert!(tel.output_peak_dbfs[0].is_finite());
    assert!(tel.gain_reduction_db.is_finite());
    assert!(tel.transformer_saturation.is_finite());
}

#[test]
fn rt_chunked_processing_matches_offline_within_1e_minus_6() {
    let total_frames = 4_096;
    let src_l: Vec<f64> = (0..total_frames)
        .map(|i| {
            let t = i as f64 / SR;
            0.4 * (2.0 * PI * 120.0 * t).sin() + 0.3 * (2.0 * PI * 2_400.0 * t).sin()
        })
        .collect();
    let src_r: Vec<f64> = (0..total_frames)
        .map(|i| {
            let t = i as f64 / SR;
            0.35 * (2.0 * PI * 180.0 * t).sin() + 0.25 * (2.0 * PI * 3_600.0 * t).sin()
        })
        .collect();

    for topology in [
        ConsoleTopologyKind::British4000,
        ConsoleTopologyKind::Classic1073,
        ConsoleTopologyKind::AmericanApi,
    ] {
        let mut cfg = ConsoleStripConfig::for_topology(topology);
        cfg.filters.hpf_enabled = true;
        cfg.filters.lpf_enabled = true;
        cfg.eq.low.gain_db = 3.0;
        cfg.eq.high_mid.gain_db = -2.5;
        cfg.dynamics.sidechain_hpf_enabled = true;

        let offline =
            render_console_strip_offline(cfg, SR, &src_l, &src_r).expect("offline render");

        for block_size in [64_usize, 128, 256, 512] {
            let mut engine = ConsoleStripEngine::new(cfg, SR).expect("rt engine");
            let mut rt_l = src_l.clone();
            let mut rt_r = src_r.clone();
            for offset in (0..total_frames).step_by(block_size) {
                let end = (offset + block_size).min(total_frames);
                engine
                    .process_block(&mut rt_l[offset..end], &mut rt_r[offset..end])
                    .expect("rt block");
            }

            let mut max_abs_diff = 0.0_f64;
            for i in 0..total_frames {
                max_abs_diff = max_abs_diff.max((rt_l[i] - offline.left[i]).abs());
                max_abs_diff = max_abs_diff.max((rt_r[i] - offline.right[i]).abs());
            }
            assert!(
                max_abs_diff <= 1e-6,
                "topology {topology:?} block {block_size} max_abs_diff={max_abs_diff:e} > 1e-6"
            );
        }
    }
}
