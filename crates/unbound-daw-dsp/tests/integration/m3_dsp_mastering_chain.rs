use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::acoustic::CLEAN_MIX_MAX_TRUE_PEAK_DBTP;
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DynamicEq, DynamicEqBandConfig, DynamicEqBandKind, DynamicEqConfig,
    MACRO_SLOT_COUNT, MacroCurveKind, MacroMapping, MacroRouter, MacroSlot, MacroSlotSpec,
    MasteringChain, MasteringChainError, MasteringLimiterConfig, MasteringParamId,
    MasteringPresetKind, SidechainCompressor, SidechainCompressorConfig, SidechainSource,
    all_mastering_presets, build_mastering_preset, default_mastering_acoustic_policy,
    render_mastering_offline,
};

fn synth_sine_f64(sample_rate_hz: f64, frames: usize, freq_hz: f64, amplitude: f64) -> Vec<f64> {
    (0..frames)
        .map(|i| {
            let t = (i as f64) / sample_rate_hz;
            amplitude * (TAU * freq_hz * t).sin()
        })
        .collect()
}

fn synth_broadband_program_f32(sample_rate_hz: f64, frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / sample_rate_hz;
        let beat_phase = (t * 2.0).fract();
        let kick_env = (-beat_phase * 14.0).exp();
        let bass = 0.42 * (TAU * 75.0 * t).sin() * (0.4 + 0.6 * kick_env);
        let pad_l = 0.28 * (TAU * 330.0 * t).sin() + 0.18 * (TAU * 1_120.0 * t).sin();
        let pad_r = 0.28 * (TAU * 331.5 * t + 0.4).sin() + 0.18 * (TAU * 1_118.0 * t + 0.7).sin();
        let shimmer_l = 0.14 * (TAU * 4_400.0 * t).sin() + 0.08 * (TAU * 9_200.0 * t).sin();
        let shimmer_r =
            0.14 * (TAU * 4_412.0 * t + 0.2).sin() + 0.08 * (TAU * 9_180.0 * t + 0.5).sin();
        left.push((bass + pad_l + shimmer_l) as f32);
        right.push((bass + pad_r + shimmer_r) as f32);
    }
    (left, right)
}

fn rms_f64(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| s * s).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

#[test]
fn mastering_chain_realtime_block_and_macro_updates_zero_heap_alloc() {
    let sr = SampleRate::new(48_000).unwrap();
    let mut chain =
        MasteringChain::from_preset(MasteringPresetKind::StreamingBalanced, sr).unwrap();
    let in_l = [0.35_f64; BLOCK_FRAMES];
    let in_r = [-0.28_f64; BLOCK_FRAMES];
    let key_l = [0.6_f64; BLOCK_FRAMES];
    let key_r = [0.6_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    let slot0 = MacroSlot::new(0).unwrap();
    let slot1 = MacroSlot::new(1).unwrap();

    chain.set_sidechain_source(SidechainSource::External);

    assert_no_alloc(|| {
        for block in 0..8 {
            let v = (block as f64) / 7.0;
            chain.set_macro(slot0, v).unwrap();
            chain.set_macro(slot1, 1.0 - v).unwrap();
            chain
                .process_block(&in_l, &in_r, Some((&key_l, &key_r)), &mut out_l, &mut out_r)
                .unwrap();
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}

#[test]
fn external_sidechain_compressor_produces_measurable_ducking_and_fails_fast_when_key_missing() {
    let sr_hz = 48_000.0;
    let frames = 12_000;
    let config = SidechainCompressorConfig {
        enabled: true,
        sidechain_source: SidechainSource::External,
        threshold_db: -24.0,
        ratio: 8.0,
        attack_ms: 2.0,
        release_ms: 80.0,
        knee_db: 2.0,
        makeup_gain_db: 0.0,
        dry_wet: 1.0,
        sidechain_hpf_hz: 40.0,
        smoothing_tau_ms: 5.0,
    };

    let main_l = synth_sine_f64(sr_hz, frames, 440.0, 0.25);
    let main_r = main_l.clone();
    let silent_key = vec![0.0_f64; frames];
    let loud_key = synth_sine_f64(sr_hz, frames, 200.0, 0.9);

    let mut comp_missing = SidechainCompressor::new(config, sr_hz).unwrap();
    let mut tmp_l = vec![0.0_f64; 128];
    let mut tmp_r = vec![0.0_f64; 128];
    let err = comp_missing
        .process_block(&main_l[..128], &main_r[..128], None, &mut tmp_l, &mut tmp_r)
        .unwrap_err();
    assert!(matches!(
        err,
        MasteringChainError::MissingExternalSidechainKey
    ));

    let mut comp_unkeyed = SidechainCompressor::new(config, sr_hz).unwrap();
    let mut out_unkeyed_l = vec![0.0_f64; frames];
    let mut out_unkeyed_r = vec![0.0_f64; frames];
    comp_unkeyed
        .process_block(
            &main_l,
            &main_r,
            Some((&silent_key, &silent_key)),
            &mut out_unkeyed_l,
            &mut out_unkeyed_r,
        )
        .unwrap();

    let mut comp_keyed = SidechainCompressor::new(config, sr_hz).unwrap();
    let mut out_keyed_l = vec![0.0_f64; frames];
    let mut out_keyed_r = vec![0.0_f64; frames];
    comp_keyed
        .process_block(
            &main_l,
            &main_r,
            Some((&loud_key, &loud_key)),
            &mut out_keyed_l,
            &mut out_keyed_r,
        )
        .unwrap();

    let tail = frames / 2;
    let rms_unkeyed = rms_f64(&out_unkeyed_l[tail..]);
    let rms_keyed = rms_f64(&out_keyed_l[tail..]);
    let ducking_db = 20.0 * (rms_unkeyed / rms_keyed.max(1e-9)).log10();

    assert!(
        ducking_db >= 10.0,
        "expected >= 10 dB external sidechain ducking, got {ducking_db:.2} dB"
    );
    assert!(
        comp_keyed.peak_gain_reduction_db() >= 10.0,
        "expected peak gain reduction >= 10 dB, got {:.2} dB",
        comp_keyed.peak_gain_reduction_db()
    );
}

#[test]
fn dynamic_eq_attenuates_exceeding_band_smoothly_without_zipper_spikes() {
    let sr_hz = 48_000.0;
    let frames = 12_000;
    let config = DynamicEqConfig {
        enabled: true,
        bands: vec![DynamicEqBandConfig {
            enabled: true,
            kind: DynamicEqBandKind::Bell,
            freq_hz: 1_000.0,
            q: 2.0,
            static_gain_db: 0.0,
            dynamic_threshold_db: -24.0,
            max_dynamic_gain_db: -12.0,
            attack_ms: 4.0,
            release_ms: 60.0,
        }],
        output_gain_db: 0.0,
        dry_wet: 1.0,
        smoothing_tau_ms: 10.0,
    };

    let hot_1k = synth_sine_f64(sr_hz, frames, 1_000.0, 0.7);
    let mut eq = DynamicEq::new(&config, sr_hz).unwrap();
    let mut out_l = vec![0.0_f64; frames];
    let mut out_r = vec![0.0_f64; frames];
    eq.process_block(&hot_1k, &hot_1k, None, &mut out_l, &mut out_r)
        .unwrap();

    let in_rms = rms_f64(&hot_1k[frames / 2..]);
    let out_rms = rms_f64(&out_l[frames / 2..]);
    let cut_db = 20.0 * (in_rms / out_rms.max(1e-9)).log10();
    assert!(
        cut_db >= 6.0,
        "expected >= 6 dB dynamic EQ cut on hot 1 kHz tone, got {cut_db:.2} dB"
    );
    assert!(eq.peak_dynamic_deltas_db()[0] <= -6.0);

    let mut eq_sweep = DynamicEq::new(&config, sr_hz).unwrap();
    let mut sweep_out_l = vec![0.0_f64; BLOCK_FRAMES * 8];
    let mut sweep_out_r = vec![0.0_f64; BLOCK_FRAMES * 8];
    for b in 0..8 {
        let start = b * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        if b == 3 {
            eq_sweep.set_band_static_gain_db(0, 6.0).unwrap();
            eq_sweep.set_band_freq_hz(0, 2_400.0).unwrap();
        }
        eq_sweep
            .process_block(
                &hot_1k[start..end],
                &hot_1k[start..end],
                None,
                &mut sweep_out_l[start..end],
                &mut sweep_out_r[start..end],
            )
            .unwrap();
    }
    assert!(sweep_out_l.iter().all(|s| s.is_finite()));
    let max_step = sweep_out_l
        .windows(2)
        .fold(0.0_f64, |acc, w| acc.max((w[1] - w[0]).abs()));
    assert!(
        max_step < 0.35,
        "expected smooth parameter sweep without zipper discontinuity, got max_step={max_step:.4}"
    );
}

#[test]
fn macro_router_supports_all_eight_slots_multi_target_curves_and_fail_fast_validation() {
    let sr_hz = 48_000.0;
    let band_count = 4;

    let mut specs = Vec::with_capacity(MACRO_SLOT_COUNT);
    for idx in 0..MACRO_SLOT_COUNT {
        let slot = MacroSlot::new(idx).unwrap();
        let mappings = match idx {
            0 => vec![
                MacroMapping {
                    target: MasteringParamId::LimiterDriveDb,
                    min: 0.0,
                    max: 12.0,
                    curve: MacroCurveKind::Linear,
                },
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandFreqHz(1),
                    min: 100.0,
                    max: 10_000.0,
                    curve: MacroCurveKind::Logarithmic,
                },
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandStaticGainDb(0),
                    min: -6.0,
                    max: 6.0,
                    curve: MacroCurveKind::Bipolar,
                },
            ],
            _ => vec![MacroMapping {
                target: MasteringParamId::CompressorDryWet,
                min: 0.0,
                max: 1.0,
                curve: MacroCurveKind::Linear,
            }],
        };
        specs.push(MacroSlotSpec {
            slot,
            label: format!("Macro{idx}"),
            default_value: 0.5,
            mappings,
        });
    }

    let router = MacroRouter::new(&specs, sr_hz, band_count).unwrap();
    let slot0 = MacroSlot::new(0).unwrap();
    let mid_eval = router.evaluate_slot(slot0, 0.5).unwrap();
    assert_eq!(mid_eval.len(), 3);
    assert!((mid_eval[0].value - 6.0).abs() < 1e-9);
    assert!((mid_eval[1].value - 1_000.0).abs() < 1e-6);
    assert!(mid_eval[2].value.abs() < 1e-9);

    let q3_eval = router.evaluate_slot(slot0, 0.75).unwrap();
    assert!((q3_eval[0].value - 9.0).abs() < 1e-9);
    assert!(q3_eval[1].value > 1_000.0 && q3_eval[1].value < 10_000.0);
    assert!(q3_eval[2].value > 0.0 && q3_eval[2].value < 3.0);

    let deterministic_repeat = router.evaluate_slot(slot0, 0.75).unwrap();
    assert_eq!(q3_eval, deterministic_repeat);

    assert!(matches!(
        MacroSlot::new(8),
        Err(MasteringChainError::InvalidMacroSlot { index: 8 })
    ));

    let inverted_range = MacroMapping {
        target: MasteringParamId::LimiterDriveDb,
        min: 8.0,
        max: 2.0,
        curve: MacroCurveKind::Linear,
    };
    assert!(matches!(
        inverted_range.validate(sr_hz, band_count),
        Err(MasteringChainError::InvalidRange { .. })
    ));

    let non_finite = MacroMapping {
        target: MasteringParamId::LimiterDriveDb,
        min: f64::NAN,
        max: 6.0,
        curve: MacroCurveKind::Linear,
    };
    assert!(matches!(
        non_finite.validate(sr_hz, band_count),
        Err(MasteringChainError::NonFiniteParam { .. })
    ));

    let above_nyquist = MacroMapping {
        target: MasteringParamId::DynamicEqBandFreqHz(0),
        min: 1_000.0,
        max: 24_500.0,
        curve: MacroCurveKind::Logarithmic,
    };
    assert!(matches!(
        above_nyquist.validate(sr_hz, band_count),
        Err(MasteringChainError::FrequencyExceedsNyquist { .. })
    ));

    let ceiling_exceeded = MasteringLimiterConfig {
        enabled: true,
        drive_db: 2.0,
        ceiling_dbtp: -0.2,
        release_ms: 80.0,
        tape_warmth: 0.0,
        dc_block_enabled: true,
        smoothing_tau_ms: 8.0,
    };
    assert!(matches!(
        ceiling_exceeded.validate(),
        Err(MasteringChainError::TruePeakCeilingExceeded { .. })
    ));
}

#[test]
fn all_three_whitebox_presets_pass_acoustic_gate_and_true_peak_ceiling() {
    let sr = SampleRate::new(48_000).unwrap();
    let presets = all_mastering_presets(sr).unwrap();
    assert_eq!(presets.len(), 3);

    let (in_l, in_r) = synth_broadband_program_f32(48_000.0, 48_000);
    let default_policy = default_mastering_acoustic_policy();
    let ceiling_limit = CLEAN_MIX_MAX_TRUE_PEAK_DBTP.min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP);

    for preset in presets {
        let mut editable = preset.clone();
        editable.config.limiter.drive_db += 0.5;
        editable.config.validate().unwrap();
        assert_ne!(editable, preset);
        assert!(!preset.macro_specs.is_empty());

        let rendered = render_mastering_offline(
            &preset.config,
            &preset.macro_specs,
            &[],
            &in_l,
            &in_r,
            None,
            &preset.acoustic_policy,
        )
        .unwrap();

        assert_eq!(rendered.acoustic_report.core.nan_inf_count, 0);
        assert!(
            rendered.acoustic_report.true_peak_dbtp <= ceiling_limit,
            "preset {} exceeded true peak ceiling: {:.3} dBTP > {:.3} dBTP",
            preset.name,
            rendered.acoustic_report.true_peak_dbtp,
            ceiling_limit
        );
        assert!(
            rendered.acoustic_report.true_peak_dbtp <= preset.config.limiter.ceiling_dbtp,
            "preset {} exceeded configured ceiling {:.3} dBTP (actual {:.3} dBTP)",
            preset.name,
            preset.config.limiter.ceiling_dbtp,
            rendered.acoustic_report.true_peak_dbtp
        );
        assert!(
            rendered.acoustic_report.core.dc_offset_l.abs() < 0.01
                && rendered.acoustic_report.core.dc_offset_r.abs() < 0.01,
            "preset {} produced excessive DC offset",
            preset.name
        );
        assert!(
            rendered.gate_verdict.passed(),
            "preset {} failed acoustic gate: {:?}",
            preset.name,
            rendered.gate_verdict.findings
        );
        let default_verdict = default_policy.evaluate(&rendered.acoustic_report);
        assert!(
            default_verdict.passed(),
            "preset {} failed default mastering acoustic policy: {:?}",
            preset.name,
            default_verdict.findings
        );
    }
}

#[test]
fn offline_and_realtime_paths_match_sample_for_sample_within_1e6() {
    let sr = SampleRate::new(48_000).unwrap();
    let preset = build_mastering_preset(MasteringPresetKind::WarmTape, sr).unwrap();
    let (in_l, in_r) = synth_broadband_program_f32(48_000.0, 4_096);
    let slot0 = MacroSlot::new(0).unwrap();
    let slot1 = MacroSlot::new(1).unwrap();
    let overrides = [(slot0, 0.72), (slot1, 0.35)];

    let offline = render_mastering_offline(
        &preset.config,
        &preset.macro_specs,
        &overrides,
        &in_l,
        &in_r,
        None,
        &preset.acoustic_policy,
    )
    .unwrap();

    let mut realtime = MasteringChain::new(&preset.config, &preset.macro_specs).unwrap();
    for &(slot, val) in &overrides {
        realtime.set_macro(slot, val).unwrap();
    }
    let mut rt_l = vec![0.0_f32; in_l.len()];
    let mut rt_r = vec![0.0_f32; in_r.len()];
    let chunk_sizes = [BLOCK_FRAMES, 37, 91, BLOCK_FRAMES, 64, 193];
    let mut offset = 0usize;
    let mut chunk_idx = 0usize;
    while offset < in_l.len() {
        let len = chunk_sizes[chunk_idx % chunk_sizes.len()].min(in_l.len() - offset);
        let end = offset + len;
        realtime
            .process_block_f32(
                &in_l[offset..end],
                &in_r[offset..end],
                None,
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            )
            .unwrap();
        offset = end;
        chunk_idx += 1;
    }

    let mut max_abs_diff = 0.0_f64;
    for i in 0..in_l.len() {
        let diff_l = (f64::from(offline.left[i]) - f64::from(rt_l[i])).abs();
        let diff_r = (f64::from(offline.right[i]) - f64::from(rt_r[i])).abs();
        max_abs_diff = max_abs_diff.max(diff_l).max(diff_r);
    }
    assert!(
        max_abs_diff <= 1e-6,
        "offline/realtime mismatch: max_abs_diff={max_abs_diff}"
    );
}

#[test]
fn mastering_chain_sanitizes_non_finite_samples_without_producing_nan_or_inf() {
    let sr = SampleRate::new(48_000).unwrap();
    let mut chain =
        MasteringChain::from_preset(MasteringPresetKind::HighDynamicAcoustic, sr).unwrap();
    let mut in_l = [0.2_f64; BLOCK_FRAMES];
    let mut in_r = [-0.2_f64; BLOCK_FRAMES];
    in_l[10] = f64::NAN;
    in_r[20] = f64::INFINITY;
    in_l[30] = f64::NEG_INFINITY;

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    chain
        .process_block(&in_l, &in_r, None, &mut out_l, &mut out_r)
        .unwrap();

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}
