use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::nodes::fm_synth::{
    FM4_MAX_VOICES, FM4_OPERATOR_COUNT, FmAlgorithm, FmFreqMode, FmNoteEvent, FmNoteEventKind,
    FmOperatorParams, FmParamChangeEvent, FmPresetKind, HASH_ALGORITHM, HASH_FEEDBACK, HASH_GAIN,
    HASH_MASTER_MOD_DEPTH, HASH_OP_ATTACK_MS, HASH_OP_DECAY_MS, HASH_OP_FIXED_HZ,
    HASH_OP_FIXED_MODE, HASH_OP_KEY_FOLLOW, HASH_OP_LEVEL, HASH_OP_RATIO, HASH_OP_RELEASE_MS,
    HASH_OP_SUSTAIN, HASH_OP_VEL_SENS, NODE_KIND_SYNTH_FM4, SynthFm4, SynthFm4Params,
    all_fm_algorithms, all_fm_presets, build_fm_preset, build_synth_fm4_descriptor,
    fm_algorithm_topology, render_fm4_offline, render_fm4_with_block_size,
};
use unbound_daw_dsp::{BLOCK_FRAMES, NodeCategory, NoteSource, RenderSeed, analyze_stereo_slices};

fn goertzel_magnitude(samples: &[f32], sample_rate_hz: f64, target_hz: f64) -> f64 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let omega = TAU * target_hz / sample_rate_hz;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0_f64;
    let mut s_prev2 = 0.0_f64;
    for (idx, &sample) in samples.iter().enumerate() {
        let win = 0.5 - 0.5 * (TAU * (idx as f64) / (n as f64)).cos();
        let s = f64::from(sample) * win + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    let power = (s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2).max(0.0);
    power.sqrt() / (n as f64)
}

fn high_harmonic_ratio(samples: &[f32], sample_rate_hz: f64, fundamental_hz: f64) -> f64 {
    let f1 = goertzel_magnitude(samples, sample_rate_hz, fundamental_hz);
    let mut upper = 0.0_f64;
    for mult in 2..=20 {
        let freq = fundamental_hz * f64::from(mult);
        if freq < sample_rate_hz * 0.45 {
            upper += goertzel_magnitude(samples, sample_rate_hz, freq);
        }
    }
    upper / (f1 + 1e-12)
}

fn mean_dc_offset(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| f64::from(s)).sum();
    (sum / (samples.len() as f64)).abs()
}

#[test]
fn m7_fm4_whitebox_descriptor_and_topology_contract() {
    let desc = build_synth_fm4_descriptor().expect("fm4 descriptor should build");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_FM4);
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert_eq!(desc.ports.len(), 2);
    assert_eq!(desc.params.len(), 5 + FM4_OPERATOR_COUNT * 11);

    let required_keys = [
        "algorithm",
        "feedback",
        "master_mod_depth",
        "stereo_spread",
        "gain",
        "op1_fixed_mode",
        "op1_ratio",
        "op1_fixed_hz",
        "op1_detune_cents",
        "op1_level",
        "op1_attack_ms",
        "op1_decay_ms",
        "op1_sustain",
        "op1_release_ms",
        "op1_vel_sens",
        "op1_key_follow",
        "op4_vel_sens",
        "op4_key_follow",
    ];
    for key in required_keys {
        let meta = desc
            .param(key)
            .unwrap_or_else(|| panic!("missing param {key}"));
        assert!(!meta.display_name.is_empty());
        assert!(!meta.group.is_empty());
    }

    let algorithms = all_fm_algorithms();
    assert_eq!(algorithms.len(), 8);
    let expected_carriers = [1usize, 1, 1, 1, 2, 3, 3, 4];
    for (idx, &alg) in algorithms.iter().enumerate() {
        let topo = fm_algorithm_topology(alg);
        assert_eq!(alg.as_index(), idx);
        assert_eq!(FmAlgorithm::from_index(idx), Some(alg));
        assert_eq!(FmAlgorithm::from_id(topo.id), Some(alg));
        assert_eq!(FmAlgorithm::from_float(idx as f64), alg);
        assert_eq!(alg.carrier_count(), expected_carriers[idx]);
        assert_eq!(topo.feedback_op, 4);
    }
}

#[test]
fn m7_fm4_realtime_zero_alloc_16_voices_and_live_param_switches() {
    let sr_hz = 48_000.0;
    let mut synth = SynthFm4::from_preset(FmPresetKind::ElectricPiano, sr_hz);
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    let (peak, active_peak) = assert_no_alloc(|| {
        let mut max_peak = 0.0_f64;
        let mut max_active = 0usize;

        for voice_idx in 0..(FM4_MAX_VOICES + 4) {
            let pitch = 40 + (voice_idx as u8) * 2;
            synth.note_on(pitch, 108, NoteSource::Sequence);
            max_active = max_active.max(synth.active_voice_count());
        }

        for blk in 0..48 {
            let alg_idx = blk % 8;
            let _ = synth.set_float_param_by_hash(HASH_ALGORITHM, alg_idx as f64);
            let _ = synth.set_float_param_by_hash(HASH_FEEDBACK, (blk as f64) / 48.0);
            let _ =
                synth.set_float_param_by_hash(HASH_MASTER_MOD_DEPTH, 0.6 + (blk % 5) as f64 * 0.2);
            let _ = synth.set_float_param_by_hash(HASH_GAIN, 0.9);
            let op = blk % FM4_OPERATOR_COUNT;
            let _ = synth.set_float_param_by_hash(HASH_OP_LEVEL[op], 0.4 + (op as f64) * 0.15);
            let _ = synth.set_float_param_by_hash(HASH_OP_RATIO[op], 1.0 + (op as f64) * 0.5);
            let _ =
                synth.set_float_param_by_hash(HASH_OP_FIXED_HZ[op], 440.0 + (blk as f64) * 15.0);
            let _ = synth.set_float_param_by_hash(
                HASH_OP_FIXED_MODE[op],
                if blk % 4 == 0 { 1.0 } else { 0.0 },
            );
            let _ = synth.set_float_param_by_hash(HASH_OP_ATTACK_MS[op], 2.0 + (op as f64));
            let _ = synth.set_float_param_by_hash(HASH_OP_DECAY_MS[op], 180.0 + (blk as f64) * 5.0);
            let _ = synth.set_float_param_by_hash(HASH_OP_SUSTAIN[op], 0.25);
            let _ = synth.set_float_param_by_hash(HASH_OP_RELEASE_MS[op], 90.0);
            let _ = synth.set_float_param_by_hash(HASH_OP_VEL_SENS[op], 0.8);
            let _ = synth.set_float_param_by_hash(HASH_OP_KEY_FOLLOW[op], 0.35);

            synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            for i in 0..BLOCK_FRAMES {
                let l = out_l[i];
                let r = out_r[i];
                if !l.is_finite() || !r.is_finite() {
                    max_peak = f64::NAN;
                } else {
                    max_peak = max_peak.max(l.abs()).max(r.abs());
                }
            }

            if blk == 20 {
                synth.note_off(40, NoteSource::Sequence);
            }
            if blk == 28 {
                synth.release_sequence_notes();
            }
            if blk == 36 {
                synth.note_on(60, 115, NoteSource::Live);
                synth.all_notes_off();
            }
            if blk == 42 {
                synth.hard_fade(64);
            }
        }

        (max_peak, max_active)
    });

    assert_eq!(active_peak, FM4_MAX_VOICES);
    assert!(peak.is_finite(), "audio output contained NaN/Inf");
    assert!(peak > 0.01, "expected non-silent audio, got peak={peak}");
    assert!(peak <= 1.0, "expected no clipping, got peak={peak}");
}

#[test]
fn m7_fm4_offline_vs_realtime_determinism_zero_diff() {
    let sr_hz = 48_000.0;
    let total_frames = 24_000;
    let seed = RenderSeed::new(0x004D_3746_4D34);
    let params = build_fm_preset(FmPresetKind::ElectricPiano).params;

    let note_events = [
        FmNoteEvent {
            frame: 0,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::NoteOn {
                pitch: 60,
                velocity: 108,
            },
        },
        FmNoteEvent {
            frame: 317,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::NoteOn {
                pitch: 64,
                velocity: 96,
            },
        },
        FmNoteEvent {
            frame: 1_531,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::NoteOn {
                pitch: 67,
                velocity: 112,
            },
        },
        FmNoteEvent {
            frame: 9_803,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::NoteOff { pitch: 60 },
        },
        FmNoteEvent {
            frame: 14_219,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::AllNotesOff,
        },
    ];
    let param_events = [
        FmParamChangeEvent {
            frame: 500,
            param_hash: HASH_FEEDBACK,
            value: 0.62,
        },
        FmParamChangeEvent {
            frame: 4_099,
            param_hash: HASH_ALGORITHM,
            value: FmAlgorithm::BranchMerge.as_index() as f64,
        },
        FmParamChangeEvent {
            frame: 7_777,
            param_hash: HASH_MASTER_MOD_DEPTH,
            value: 1.45,
        },
    ];

    let offline = render_fm4_offline(
        params,
        sr_hz,
        seed,
        total_frames,
        &note_events,
        &param_events,
    );
    for chunk_size in [17usize, 37, 64, 128] {
        let realtime = render_fm4_with_block_size(
            params,
            sr_hz,
            seed,
            total_frames,
            chunk_size,
            &note_events,
            &param_events,
        );
        assert_eq!(offline.left.len(), realtime.left.len());
        assert_eq!(offline.right.len(), realtime.right.len());

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            max_abs_diff = max_abs_diff
                .max((offline.left[i] - realtime.left[i]).abs())
                .max((offline.right[i] - realtime.right[i]).abs());
        }
        assert_eq!(
            max_abs_diff, 0.0,
            "chunk_size={chunk_size} diverged from offline by {max_abs_diff}"
        );
    }
}

#[test]
fn m7_fm4_algorithms_and_mod_depth_sideband_spectral_signatures() {
    let sr_hz = 48_000.0;
    let sr = SampleRate::new(48_000).unwrap();
    let total_frames = 16_384;
    let seed = RenderSeed::new(0x1007);
    let pitch = 69_u8;
    let fundamental_hz = 440.0;
    let notes = [FmNoteEvent {
        frame: 0,
        source: NoteSource::Live,
        kind: FmNoteEventKind::NoteOn {
            pitch,
            velocity: 118,
        },
    }];

    let base_ops = [
        FmOperatorParams {
            ratio: 1.0,
            level: 0.9,
            attack_ms: 2.0,
            decay_ms: 2_000.0,
            sustain: 0.85,
            release_ms: 200.0,
            vel_sens: 0.5,
            key_follow: 0.0,
            ..FmOperatorParams::carrier_default()
        },
        FmOperatorParams {
            ratio: 2.0,
            level: 0.72,
            attack_ms: 2.0,
            decay_ms: 2_000.0,
            sustain: 0.8,
            release_ms: 200.0,
            vel_sens: 0.5,
            key_follow: 0.0,
            ..FmOperatorParams::carrier_default()
        },
        FmOperatorParams {
            ratio: 3.0,
            level: 0.65,
            attack_ms: 2.0,
            decay_ms: 2_000.0,
            sustain: 0.75,
            release_ms: 200.0,
            vel_sens: 0.5,
            key_follow: 0.0,
            ..FmOperatorParams::carrier_default()
        },
        FmOperatorParams {
            ratio: 5.0,
            level: 0.58,
            attack_ms: 2.0,
            decay_ms: 2_000.0,
            sustain: 0.7,
            release_ms: 200.0,
            vel_sens: 0.5,
            key_follow: 0.0,
            ..FmOperatorParams::carrier_default()
        },
    ];

    let mut alg_ratios = Vec::new();
    let mut alg_buffers = Vec::new();
    for &alg in all_fm_algorithms() {
        let params = SynthFm4Params {
            algorithm: alg,
            feedback: 0.15,
            master_mod_depth: 1.0,
            stereo_spread: 0.0,
            gain: 0.9,
            operators: base_ops,
        };
        let rendered = render_fm4_offline(params, sr_hz, seed, total_frames, &notes, &[]);
        let report = analyze_stereo_slices(&rendered.left, &rendered.right, sr);
        assert_eq!(report.nan_inf_count, 0);
        assert_eq!(report.clip_sample_count, 0);
        assert!(report.rms_dbfs > -36.0, "alg {:?} too quiet", alg);
        assert!(mean_dc_offset(&rendered.left) < 0.01);

        let steady = &rendered.left[2048..10_240];
        let ratio = high_harmonic_ratio(steady, sr_hz, fundamental_hz);
        alg_ratios.push((alg, ratio));
        alg_buffers.push(steady.to_vec());
    }

    for i in 0..alg_buffers.len() {
        for j in (i + 1)..alg_buffers.len() {
            let mut rms_diff = 0.0_f64;
            for k in 0..alg_buffers[i].len() {
                let d = f64::from(alg_buffers[i][k] - alg_buffers[j][k]);
                rms_diff += d * d;
            }
            rms_diff = (rms_diff / (alg_buffers[i].len() as f64)).sqrt();
            assert!(
                rms_diff > 1e-3,
                "algorithms {:?} and {:?} produced nearly identical waveforms (rms_diff={rms_diff})",
                alg_ratios[i].0,
                alg_ratios[j].0
            );
        }
    }

    let mut depth_ratios = Vec::new();
    for depth in [0.0, 0.12, 0.24] {
        let params = SynthFm4Params {
            algorithm: FmAlgorithm::SerialChain,
            feedback: 0.0,
            master_mod_depth: depth,
            stereo_spread: 0.0,
            gain: 0.9,
            operators: base_ops,
        };
        let rendered = render_fm4_offline(params, sr_hz, seed, total_frames, &notes, &[]);
        let steady = &rendered.left[2048..10_240];
        depth_ratios.push(high_harmonic_ratio(steady, sr_hz, fundamental_hz));
    }
    assert!(
        depth_ratios[0] < 0.05,
        "zero mod depth should be nearly pure sine, got ratio={}",
        depth_ratios[0]
    );
    assert!(
        depth_ratios[1] > depth_ratios[0] * 5.0,
        "mod depth 0.7 should produce clear sidebands: {:?}",
        depth_ratios
    );
    assert!(
        depth_ratios[2] > depth_ratios[1],
        "higher mod depth should enrich sidebands: {:?}",
        depth_ratios
    );
}

#[test]
fn m7_fm4_high_feedback_long_duration_stability() {
    let sr_hz = 48_000.0;
    let sr = SampleRate::new(48_000).unwrap();
    let total_frames = 192_000;
    let seed = RenderSeed::new(0xFB44);
    let notes = [FmNoteEvent {
        frame: 0,
        source: NoteSource::Live,
        kind: FmNoteEventKind::NoteOn {
            pitch: 57,
            velocity: 120,
        },
    }];

    for alg in [FmAlgorithm::SerialChain, FmAlgorithm::AllParallel] {
        let mut low_fb_params = build_fm_preset(FmPresetKind::SolidBass).params;
        low_fb_params.algorithm = alg;
        low_fb_params.feedback = 0.0;
        low_fb_params.stereo_spread = 0.0;
        low_fb_params.operators[3].sustain = 0.85;
        low_fb_params.operators[0].sustain = 0.85;

        let mut high_fb_params = low_fb_params;
        high_fb_params.feedback = 1.0;

        let low_fb = render_fm4_offline(low_fb_params, sr_hz, seed, total_frames, &notes, &[]);
        let high_fb = render_fm4_offline(high_fb_params, sr_hz, seed, total_frames, &notes, &[]);

        let rep = analyze_stereo_slices(&high_fb.left, &high_fb.right, sr);
        assert_eq!(rep.nan_inf_count, 0);
        assert_eq!(rep.clip_sample_count, 0);
        assert!(rep.rms_dbfs > -36.0);
        assert!(mean_dc_offset(&high_fb.left) < 0.01);
        assert!(mean_dc_offset(&high_fb.right) < 0.01);

        let low_harm = high_harmonic_ratio(&low_fb.left[48_000..56_192], sr_hz, 220.0);
        let high_harm = high_harmonic_ratio(&high_fb.left[48_000..56_192], sr_hz, 220.0);
        assert!(
            high_harm > low_harm,
            "alg {:?} high feedback should enrich harmonics: low={low_harm} high={high_harm}",
            alg
        );
    }
}

#[test]
fn m7_fm4_fixed_vs_ratio_mode_and_velocity_dynamics() {
    let sr_hz = 48_000.0;
    let total_frames = 12_000;
    let seed = RenderSeed::new(0x7001);

    let mut fixed_params = SynthFm4Params {
        algorithm: FmAlgorithm::AllParallel,
        feedback: 0.0,
        master_mod_depth: 0.0,
        stereo_spread: 0.0,
        gain: 1.0,
        operators: [FmOperatorParams::carrier_default(); FM4_OPERATOR_COUNT],
    };
    fixed_params.operators[0].freq_mode = FmFreqMode::FixedHz;
    fixed_params.operators[0].fixed_hz = 1_000.0;
    fixed_params.operators[0].sustain = 1.0;
    for op in fixed_params.operators.iter_mut().skip(1) {
        op.level = 0.0;
    }

    let low_note = render_fm4_offline(
        fixed_params,
        sr_hz,
        seed,
        total_frames,
        &[FmNoteEvent {
            frame: 0,
            source: NoteSource::Live,
            kind: FmNoteEventKind::NoteOn {
                pitch: 48,
                velocity: 110,
            },
        }],
        &[],
    );
    let high_note = render_fm4_offline(
        fixed_params,
        sr_hz,
        seed,
        total_frames,
        &[FmNoteEvent {
            frame: 0,
            source: NoteSource::Live,
            kind: FmNoteEventKind::NoteOn {
                pitch: 84,
                velocity: 110,
            },
        }],
        &[],
    );
    let low_1k = goertzel_magnitude(&low_note.left[2048..10_240], sr_hz, 1_000.0);
    let high_1k = goertzel_magnitude(&high_note.left[2048..10_240], sr_hz, 1_000.0);
    assert!(low_1k > 0.01 && high_1k > 0.01);
    assert!(
        (low_1k - high_1k).abs() / low_1k < 0.05,
        "fixed Hz operator should hold 1 kHz across pitches: low={low_1k} high={high_1k}"
    );

    let ep_params = build_fm_preset(FmPresetKind::ElectricPiano).params;
    let soft = render_fm4_offline(
        ep_params,
        sr_hz,
        seed,
        total_frames,
        &[FmNoteEvent {
            frame: 0,
            source: NoteSource::Live,
            kind: FmNoteEventKind::NoteOn {
                pitch: 69,
                velocity: 32,
            },
        }],
        &[],
    );
    let loud = render_fm4_offline(
        ep_params,
        sr_hz,
        seed,
        total_frames,
        &[FmNoteEvent {
            frame: 0,
            source: NoteSource::Live,
            kind: FmNoteEventKind::NoteOn {
                pitch: 69,
                velocity: 127,
            },
        }],
        &[],
    );
    let sr = SampleRate::new(48_000).unwrap();
    let soft_rep = analyze_stereo_slices(&soft.left, &soft.right, sr);
    let loud_rep = analyze_stereo_slices(&loud.left, &loud.right, sr);
    assert!(
        loud_rep.rms_dbfs > soft_rep.rms_dbfs + 6.0,
        "velocity should drive clear loudness dynamics: soft={} loud={}",
        soft_rep.rms_dbfs,
        loud_rep.rms_dbfs
    );
    let soft_bright = high_harmonic_ratio(&soft.left[512..4608], sr_hz, 440.0);
    let loud_bright = high_harmonic_ratio(&loud.left[512..4608], sr_hz, 440.0);
    assert!(
        loud_bright > soft_bright * 1.4,
        "velocity sensitivity should brighten FM spectrum: soft={soft_bright} loud={loud_bright}"
    );
}

#[test]
fn m7_fm4_factory_presets_acoustic_acceptance() {
    let sr_hz = 48_000.0;
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0x9001);
    let presets = all_fm_presets();
    assert!(presets.len() >= 7);

    let events = [
        FmNoteEvent {
            frame: 0,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::NoteOn {
                pitch: 60,
                velocity: 112,
            },
        },
        FmNoteEvent {
            frame: 0,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::NoteOn {
                pitch: 67,
                velocity: 104,
            },
        },
        FmNoteEvent {
            frame: 24_000,
            source: NoteSource::Sequence,
            kind: FmNoteEventKind::AllNotesOff,
        },
    ];

    for preset in presets {
        let rendered = render_fm4_offline(preset.params, sr_hz, seed, 48_000, &events, &[]);
        let report = analyze_stereo_slices(&rendered.left, &rendered.right, sr);
        assert_eq!(report.nan_inf_count, 0, "preset {} had NaN/Inf", preset.id);
        assert_eq!(report.clip_sample_count, 0, "preset {} clipped", preset.id);
        assert!(
            report.rms_dbfs > -42.0,
            "preset {} too quiet: {} dBFS",
            preset.id,
            report.rms_dbfs
        );
        assert!(
            mean_dc_offset(&rendered.left) < 0.01 && mean_dc_offset(&rendered.right) < 0.01,
            "preset {} DC offset too high",
            preset.id
        );
    }

    let mut synth = SynthFm4::from_preset(FmPresetKind::SolidBass, sr_hz);
    synth.note_on(48, 110, NoteSource::Live);
    assert_eq!(synth.active_voice_count(), 1);
    synth.note_off(48, NoteSource::Live);
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    for _ in 0..200 {
        synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    }
    assert_eq!(
        synth.active_voice_count(),
        0,
        "released voice should return to idle"
    );
}
