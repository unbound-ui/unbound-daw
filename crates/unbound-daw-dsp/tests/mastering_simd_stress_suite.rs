use std::error::Error;
use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::mastering_chain::{
    DynamicEq, DynamicEqBandConfig, DynamicEqBandKind, DynamicEqConfig, LIMITER_LOOKAHEAD_FRAMES,
    MAX_COMPRESSOR_ATTACK_MS, MAX_COMPRESSOR_KNEE_DB, MAX_COMPRESSOR_MAKEUP_GAIN_DB,
    MAX_COMPRESSOR_RATIO, MAX_COMPRESSOR_RELEASE_MS, MAX_LIMITER_DRIVE_DB, MAX_LIMITER_RELEASE_MS,
    MIN_COMPRESSOR_ATTACK_MS, MIN_COMPRESSOR_KNEE_DB, MIN_COMPRESSOR_MAKEUP_GAIN_DB,
    MIN_COMPRESSOR_RATIO, MIN_COMPRESSOR_RELEASE_MS, MIN_LIMITER_CEILING_DBTP,
    MIN_LIMITER_DRIVE_DB, MIN_LIMITER_RELEASE_MS, MacroSlot, MasteringChain, MasteringLimiter,
    MasteringLimiterConfig, MasteringPresetKind, SidechainCompressor, SidechainCompressorConfig,
    SidechainSource, render_mastering_offline,
};
use unbound_daw_dsp::simd_kernels::{
    FastMasteringLimiter, FastSidechainCompressor, MonotonicMaxWindow,
};

type TestResult = Result<(), Box<dyn Error>>;

const NON_MULT8_CHUNKS: [usize; 14] = [1, 2, 3, 5, 7, 9, 13, 15, 17, 23, 31, 37, 63, 127];

fn limiter_config(drive_db: f64, ceiling_dbtp: f64, tape_warmth: f64) -> MasteringLimiterConfig {
    MasteringLimiterConfig {
        enabled: true,
        drive_db,
        ceiling_dbtp,
        release_ms: 80.0,
        tape_warmth,
        dc_block_enabled: true,
        smoothing_tau_ms: 5.0,
    }
}

fn compressor_config(
    source: SidechainSource,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    makeup_gain_db: f64,
    dry_wet: f64,
) -> SidechainCompressorConfig {
    SidechainCompressorConfig {
        enabled: true,
        sidechain_source: source,
        threshold_db,
        ratio,
        attack_ms: 4.0,
        release_ms: 60.0,
        knee_db,
        makeup_gain_db,
        dry_wet,
        sidechain_hpf_hz: 80.0,
        smoothing_tau_ms: 5.0,
    }
}

fn build_extreme_dynamic_signal(frames: usize, sr_hz: f64) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let gains = [
        0.0_f64, -0.0_f64, 1e-308_f64, 1e-32_f64, 1e-12_f64, 1e-6_f64, 0.05_f64, 0.85_f64,
        12.0_f64, 1e3_f64, 1e6_f64,
    ];
    for i in 0..frames {
        let t = (i as f64) / sr_hz;
        let g = gains[(i / 19) % gains.len()];
        let sl = (TAU * 137.0 * t).sin() + 0.35 * (TAU * 1_913.0 * t).cos();
        let sr = (TAU * 223.0 * t).cos() + 0.35 * (TAU * 3_119.0 * t).sin();
        left.push(sl * g);
        right.push(sr * g);
    }
    (left, right)
}

fn build_non_finite_poison_signal(frames: usize, sr_hz: f64) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / sr_hz;
        let base_l = 0.45 * (TAU * 220.0 * t).sin();
        let base_r = -0.4 * (TAU * 330.0 * t).cos();
        let (vl, vr) = match i % 29 {
            0 => (f64::NAN, base_r),
            3 => (base_l, f64::NAN),
            7 => (f64::INFINITY, f64::NEG_INFINITY),
            11 => (f64::NEG_INFINITY, f64::INFINITY),
            13 => (f64::from_bits(0x7ff8_0000_0000_0001), -0.0_f64),
            17 => (f64::MIN_POSITIVE, -f64::MIN_POSITIVE),
            19 => (1e6_f64, -1e6_f64),
            _ => (base_l, base_r),
        };
        left.push(vl);
        right.push(vr);
    }
    (left, right)
}

#[test]
fn fast_limiter_extreme_dynamic_range_and_non_mult8_blocks_match_scalar() -> TestResult {
    let sr_hz = 48_000.0;
    let total = 2_049;
    let (in_l, in_r) = build_extreme_dynamic_signal(total, sr_hz);
    let cfg = limiter_config(MAX_LIMITER_DRIVE_DB, -1.0, 0.85);
    let ceiling_linear = 10.0_f64.powf((-1.0_f64 - 0.25_f64) / 20.0);

    let mut scalar = MasteringLimiter::new(cfg, sr_hz)?;
    let mut fast = FastMasteringLimiter::new(cfg, sr_hz)?;

    let mut s_l = vec![0.0_f64; total];
    let mut s_r = vec![0.0_f64; total];
    let mut v_l = vec![0.0_f64; total];
    let mut v_r = vec![0.0_f64; total];

    let mut offset = 0usize;
    let mut idx = 0usize;
    while offset < total {
        let len = NON_MULT8_CHUNKS[idx % NON_MULT8_CHUNKS.len()].min(total - offset);
        let end = offset + len;
        for i in offset..end {
            let (ol, or) = scalar.process_frame(in_l[i], in_r[i]);
            s_l[i] = ol;
            s_r[i] = or;
        }
        assert_no_alloc(|| {
            fast.process_block(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut v_l[offset..end],
                &mut v_r[offset..end],
            );
        });
        offset = end;
        idx += 1;
    }

    let mut max_diff = 0.0_f64;
    for i in 0..total {
        assert!(v_l[i].is_finite() && v_r[i].is_finite());
        assert!(v_l[i].abs() <= ceiling_linear + 1e-12);
        assert!(v_r[i].abs() <= ceiling_linear + 1e-12);
        max_diff = max_diff
            .max((s_l[i] - v_l[i]).abs())
            .max((s_r[i] - v_r[i]).abs());
    }
    assert!(max_diff <= 1e-6, "max_diff={max_diff}");
    assert!(fast.peak_gain_reduction_db() > 0.0);
    assert!(fast.max_output_true_peak_dbtp().is_finite());
    Ok(())
}

#[test]
fn fast_limiter_sanitizes_nan_inf_and_recovers_on_non_mult8_chunks() -> TestResult {
    let sr_hz = 48_000.0;
    let total = 1_537;
    let (mut in_l, mut in_r) = build_non_finite_poison_signal(total, sr_hz);
    let tail_start = 1_024;
    for i in tail_start..total {
        let t = (i as f64) / sr_hz;
        in_l[i] = 0.3 * (TAU * 440.0 * t).sin();
        in_r[i] = 0.3 * (TAU * 660.0 * t).sin();
    }

    let cfg = MasteringLimiterConfig {
        enabled: true,
        drive_db: MIN_LIMITER_DRIVE_DB + 6.0,
        ceiling_dbtp: MIN_LIMITER_CEILING_DBTP + 6.0,
        release_ms: MIN_LIMITER_RELEASE_MS,
        tape_warmth: 1.0,
        dc_block_enabled: true,
        smoothing_tau_ms: 1.0,
    };
    let mut fast = FastMasteringLimiter::new(cfg, sr_hz)?;
    let mut out_l = vec![0.0_f64; total];
    let mut out_r = vec![0.0_f64; total];

    let mut offset = 0usize;
    let mut idx = 0usize;
    while offset < total {
        let len = NON_MULT8_CHUNKS[idx % NON_MULT8_CHUNKS.len()].min(total - offset);
        let end = offset + len;
        assert_no_alloc(|| {
            fast.process_block(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut out_l[offset..end],
                &mut out_r[offset..end],
            );
        });
        offset = end;
        idx += 1;
    }

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    let recovery_energy: f64 = out_l[tail_start + 256..total]
        .iter()
        .map(|s| s * s)
        .sum::<f64>();
    assert!(recovery_energy > 1e-4);

    let disabled_cfg = MasteringLimiterConfig {
        enabled: false,
        drive_db: 0.0,
        ceiling_dbtp: -1.0,
        release_ms: MAX_LIMITER_RELEASE_MS,
        tape_warmth: 0.0,
        dc_block_enabled: false,
        smoothing_tau_ms: 1.0,
    };
    let mut disabled = FastMasteringLimiter::new(disabled_cfg, sr_hz)?;
    let mut d_l = [0.0_f64; 17];
    let mut d_r = [0.0_f64; 17];
    disabled.process_block(&in_l[..17], &in_r[..17], &mut d_l, &mut d_r);
    assert!(d_l.iter().all(|s| s.is_finite()));
    assert!(d_r.iter().all(|s| s.is_finite()));
    Ok(())
}

#[test]
fn fast_sidechain_compressor_extreme_dynamic_nan_inf_and_non_mult8_parity() -> TestResult {
    let sr_hz = 48_000.0;
    let total = 1_777;
    let (in_l, in_r) = build_non_finite_poison_signal(total, sr_hz);
    let (key_l, key_r) = build_extreme_dynamic_signal(total, sr_hz);

    let configs = [
        compressor_config(
            SidechainSource::Internal,
            -30.0,
            MIN_COMPRESSOR_RATIO,
            MIN_COMPRESSOR_KNEE_DB,
            MIN_COMPRESSOR_MAKEUP_GAIN_DB,
            1.0,
        ),
        compressor_config(
            SidechainSource::External,
            -18.0,
            MAX_COMPRESSOR_RATIO,
            MAX_COMPRESSOR_KNEE_DB,
            MAX_COMPRESSOR_MAKEUP_GAIN_DB,
            0.75,
        ),
        SidechainCompressorConfig {
            enabled: true,
            sidechain_source: SidechainSource::External,
            threshold_db: -60.0,
            ratio: 12.0,
            attack_ms: MIN_COMPRESSOR_ATTACK_MS,
            release_ms: MIN_COMPRESSOR_RELEASE_MS,
            knee_db: 0.0,
            makeup_gain_db: 0.0,
            dry_wet: 1.0,
            sidechain_hpf_hz: 120.0,
            smoothing_tau_ms: 0.5,
        },
        SidechainCompressorConfig {
            enabled: true,
            sidechain_source: SidechainSource::Internal,
            threshold_db: 0.0,
            ratio: 4.0,
            attack_ms: MAX_COMPRESSOR_ATTACK_MS,
            release_ms: MAX_COMPRESSOR_RELEASE_MS,
            knee_db: 12.0,
            makeup_gain_db: 6.0,
            dry_wet: 0.5,
            sidechain_hpf_hz: 20.0,
            smoothing_tau_ms: 10.0,
        },
    ];

    for cfg in configs {
        let mut scalar = SidechainCompressor::new(cfg, sr_hz)?;
        let mut fast = FastSidechainCompressor::new(cfg, sr_hz)?;

        let mut s_l = vec![0.0_f64; total];
        let mut s_r = vec![0.0_f64; total];
        let mut v_l = vec![0.0_f64; total];
        let mut v_r = vec![0.0_f64; total];

        let mut offset = 0usize;
        let mut idx = 0usize;
        while offset < total {
            let len = NON_MULT8_CHUNKS[idx % NON_MULT8_CHUNKS.len()].min(total - offset);
            let end = offset + len;
            let ext_opt = match cfg.sidechain_source {
                SidechainSource::Internal => None,
                SidechainSource::External => Some((&key_l[offset..end], &key_r[offset..end])),
            };
            scalar.process_block(
                &in_l[offset..end],
                &in_r[offset..end],
                ext_opt,
                &mut s_l[offset..end],
                &mut s_r[offset..end],
            )?;
            assert_no_alloc(|| {
                fast.process_block(
                    &in_l[offset..end],
                    &in_r[offset..end],
                    &key_l[offset..end],
                    &key_r[offset..end],
                    &mut v_l[offset..end],
                    &mut v_r[offset..end],
                );
            });
            offset = end;
            idx += 1;
        }

        let mut max_diff = 0.0_f64;
        for i in 0..total {
            assert!(v_l[i].is_finite() && v_r[i].is_finite());
            max_diff = max_diff
                .max((s_l[i] - v_l[i]).abs())
                .max((s_r[i] - v_r[i]).abs());
        }
        assert!(max_diff <= 1e-6, "max_diff={max_diff}");
        assert!(fast.peak_gain_reduction_db().is_finite());
    }
    Ok(())
}

#[test]
fn mastering_chain_all_presets_survive_poison_extreme_range_and_non_mult8_chunks() -> TestResult {
    let sr = SampleRate::new(48_000)?;
    let sr_hz = 48_000.0;
    let total = 1_539;
    let (poison_l, poison_r) = build_non_finite_poison_signal(total, sr_hz);
    let (ext_l, ext_r) = build_extreme_dynamic_signal(total, sr_hz);

    let presets = [
        MasteringPresetKind::StreamingBalanced,
        MasteringPresetKind::WarmTape,
        MasteringPresetKind::HighDynamicAcoustic,
    ];
    let slot0 = MacroSlot::new(0)?;
    let slot1 = MacroSlot::new(1)?;

    for kind in presets {
        let mut chain = MasteringChain::from_preset(kind, sr)?;
        chain.set_sidechain_source(SidechainSource::External);

        let mut out_l = vec![0.0_f64; total];
        let mut out_r = vec![0.0_f64; total];
        let mut offset = 0usize;
        let mut idx = 0usize;

        while offset < total {
            let len = NON_MULT8_CHUNKS[idx % NON_MULT8_CHUNKS.len()].min(total - offset);
            let end = offset + len;
            let mv = ((idx % 9) as f64) / 8.0;
            chain.set_macro(slot0, mv)?;
            chain.set_macro(slot1, 1.0 - mv)?;
            chain.process_block(
                &poison_l[offset..end],
                &poison_r[offset..end],
                Some((&ext_l[offset..end], &ext_r[offset..end])),
                &mut out_l[offset..end],
                &mut out_r[offset..end],
            )?;
            offset = end;
            idx += 1;
        }

        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));
        let t = chain.telemetry();
        assert!(t.compressor_peak_gain_reduction_db.is_finite());
        assert!(t.limiter_peak_gain_reduction_db.is_finite());
        assert!(t.max_output_true_peak_dbtp.is_finite());
        assert!(t.dynamic_eq_peak_delta_db.iter().all(|d| d.is_finite()));

        let in_f32_l: Vec<f32> = poison_l.iter().map(|&v| v as f32).collect();
        let in_f32_r: Vec<f32> = poison_r.iter().map(|&v| v as f32).collect();
        let ext_f32_l: Vec<f32> = ext_l.iter().map(|&v| v as f32).collect();
        let ext_f32_r: Vec<f32> = ext_r.iter().map(|&v| v as f32).collect();
        let mut out_f32_l = vec![0.0_f32; total];
        let mut out_f32_r = vec![0.0_f32; total];
        chain.process_block_f32(
            &in_f32_l,
            &in_f32_r,
            Some((&ext_f32_l, &ext_f32_r)),
            &mut out_f32_l,
            &mut out_f32_r,
        )?;
        assert!(out_f32_l.iter().all(|s| s.is_finite()));
        assert!(out_f32_r.iter().all(|s| s.is_finite()));

        let preset = unbound_daw_dsp::build_mastering_preset(kind, sr)?;
        let rendered = render_mastering_offline(
            &preset.config,
            &preset.macro_specs,
            &[(slot0, 0.9), (slot1, 0.1)],
            &in_f32_l,
            &in_f32_r,
            None,
            &preset.acoustic_policy,
        )?;
        assert_eq!(rendered.acoustic_report.core.nan_inf_count, 0);
        assert!(rendered.left.iter().all(|s| s.is_finite()));
        assert!(rendered.right.iter().all(|s| s.is_finite()));
    }
    Ok(())
}

#[test]
fn dynamic_eq_and_monotonic_window_extreme_stress() -> TestResult {
    let sr_hz = 48_000.0;
    let total = 1_031;
    let (poison_l, poison_r) = build_non_finite_poison_signal(total, sr_hz);
    let (ext_l, ext_r) = build_extreme_dynamic_signal(total, sr_hz);

    let eq_cfg = DynamicEqConfig {
        enabled: true,
        bands: vec![
            DynamicEqBandConfig {
                enabled: true,
                kind: DynamicEqBandKind::LowShelf,
                freq_hz: 80.0,
                q: 0.707,
                static_gain_db: 6.0,
                dynamic_threshold_db: -30.0,
                max_dynamic_gain_db: -18.0,
                attack_ms: 0.5,
                release_ms: 10.0,
            },
            DynamicEqBandConfig {
                enabled: true,
                kind: DynamicEqBandKind::Bell,
                freq_hz: 2_500.0,
                q: 16.0,
                static_gain_db: -6.0,
                dynamic_threshold_db: -24.0,
                max_dynamic_gain_db: 18.0,
                attack_ms: 1.0,
                release_ms: 50.0,
            },
            DynamicEqBandConfig {
                enabled: true,
                kind: DynamicEqBandKind::HighShelf,
                freq_hz: 12_000.0,
                q: 0.25,
                static_gain_db: 3.0,
                dynamic_threshold_db: -18.0,
                max_dynamic_gain_db: -12.0,
                attack_ms: 2.0,
                release_ms: 80.0,
            },
        ],
        output_gain_db: 12.0,
        dry_wet: 1.0,
        smoothing_tau_ms: 1.0,
    };

    let mut eq = DynamicEq::new(&eq_cfg, sr_hz)?;
    let mut out_l = vec![0.0_f64; total];
    let mut out_r = vec![0.0_f64; total];
    let mut offset = 0usize;
    let mut idx = 0usize;
    while offset < total {
        let len = NON_MULT8_CHUNKS[idx % NON_MULT8_CHUNKS.len()].min(total - offset);
        let end = offset + len;
        eq.process_block(
            &poison_l[offset..end],
            &poison_r[offset..end],
            Some((&ext_l[offset..end], &ext_r[offset..end])),
            &mut out_l[offset..end],
            &mut out_r[offset..end],
        )?;
        offset = end;
        idx += 1;
    }
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(eq.peak_dynamic_deltas_db().iter().all(|d| d.is_finite()));

    let mut win = MonotonicMaxWindow::<LIMITER_LOOKAHEAD_FRAMES>::new();
    let mut ring = [0.0_f64; LIMITER_LOOKAHEAD_FRAMES];
    let mut pos = 0usize;
    let mut seed = 0x517c_c1b7_2722_0a95_u64;
    let pattern = [0.0_f64, f64::MIN_POSITIVE, 1e-30, 1e-6, 0.5, 1.0, 1e6, 1e12];

    for step in 0..1_237_usize {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let val = if step % 7 == 0 {
            pattern[(step / 7) % pattern.len()]
        } else {
            ((seed >> 33) as f64) / ((1_u64 << 31) as f64)
        };
        ring[pos] = val;
        pos = (pos + 1) % LIMITER_LOOKAHEAD_FRAMES;
        let expected_max = ring.iter().copied().fold(0.0_f64, f64::max);
        let actual_max = win.push(val);
        assert_eq!(actual_max, expected_max);
        assert_eq!(win.current_max(), expected_max);
    }

    win.reset();
    assert_eq!(win.current_max(), 0.0);
    assert_eq!(win.push(42.0), 42.0);
    Ok(())
}
