use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::automation::LfoWaveform;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::mod_matrix_rt::{
    CompiledTrackMacroBank, CompiledTrackModMatrix, MAX_BINDINGS_PER_MACRO, MAX_STEP_MOD_STEPS,
    MAX_TRACK_MOD_ROUTES, MAX_TRACK_MOD_SOURCES, ModCurveKind, ModMatrixRtError, ModPolarity,
    ModRouteConfig, ModScope, ModSourceConfig, ModTargetDescriptor, ModTelemetryTripleBuffer,
    MpeAxis, MpeInputFrame, SyncDivision, TRACK_MACRO_SLOT_COUNT, TrackMacroBindingConfig,
    TrackMacroSlotConfig,
};
use unbound_daw_dsp::smoother::param_key_hash;

fn build_comprehensive_matrix(sample_rate_hz: f64, bpm: f64) -> CompiledTrackModMatrix {
    let cutoff_hash = param_key_hash("cutoff_hz");
    let reso_hash = param_key_hash("resonance");
    let mix_hash = param_key_hash("reverb_mix");
    let pan_hash = param_key_hash("pan");

    let mut step_values = [0.0; MAX_STEP_MOD_STEPS];
    for (idx, v) in step_values.iter_mut().take(8).enumerate() {
        *v = (idx as f64) / 7.0;
    }

    let sources = vec![
        ModSourceConfig::Lfo {
            waveform: LfoWaveform::Sine,
            rate_hz: 2.5,
            sync_bpm: false,
            sync_division: SyncDivision::Quarter,
            phase_offset: 0.1,
            retrigger: true,
            smooth_ms: 2.0,
            polarity: ModPolarity::Bipolar,
            seed: 101,
        },
        ModSourceConfig::Lfo {
            waveform: LfoWaveform::SampleAndHold,
            rate_hz: 4.0,
            sync_bpm: true,
            sync_division: SyncDivision::Sixteenth,
            phase_offset: 0.0,
            retrigger: false,
            smooth_ms: 1.5,
            polarity: ModPolarity::Bipolar,
            seed: 202,
        },
        ModSourceConfig::EnvelopeFollower {
            attack_ms: 4.0,
            release_ms: 85.0,
            sensitivity_db: 6.0,
            low_cut_hz: 40.0,
            high_cut_hz: 12_000.0,
        },
        ModSourceConfig::StepModulator {
            step_count: 8,
            steps: step_values,
            sync_division: SyncDivision::Sixteenth,
            swing: 0.25,
            smooth_ms: 3.0,
            polarity: ModPolarity::Unipolar,
        },
        ModSourceConfig::Mpe {
            axis: MpeAxis::SlideCc74,
            curve: ModCurveKind::SCurve,
            smooth_ms: 4.0,
        },
        ModSourceConfig::Macro { slot_index: 0 },
        ModSourceConfig::RandomWalk {
            rate_hz: 6.0,
            sync_bpm: false,
            sync_division: SyncDivision::Eighth,
            slew_ms: 8.0,
            seed: 777,
            polarity: ModPolarity::Bipolar,
        },
        ModSourceConfig::Mpe {
            axis: MpeAxis::PitchBend,
            curve: ModCurveKind::Linear,
            smooth_ms: 2.0,
        },
    ];

    let routes = vec![
        ModRouteConfig {
            source_idx: 0,
            via_source_idx: Some(5),
            target_node_idx: 0,
            target_param_hash: cutoff_hash,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            depth: 0.35,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 2,
            via_source_idx: None,
            target_node_idx: 0,
            target_param_hash: cutoff_hash,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            depth: 0.25,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Exponential,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 3,
            via_source_idx: None,
            target_node_idx: 0,
            target_param_hash: reso_hash,
            param_min: 0.1,
            param_max: 10.0,
            param_log_scale: false,
            depth: 0.4,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Logarithmic,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 4,
            via_source_idx: None,
            target_node_idx: 1,
            target_param_hash: mix_hash,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            depth: 0.3,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::SCurve,
            scope: ModScope::PolyPerVoice,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 6,
            via_source_idx: Some(1),
            target_node_idx: 2,
            target_param_hash: pan_hash,
            param_min: -1.0,
            param_max: 1.0,
            param_log_scale: false,
            depth: 0.45,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        },
        ModRouteConfig {
            source_idx: 7,
            via_source_idx: None,
            target_node_idx: 2,
            target_param_hash: pan_hash,
            param_min: -1.0,
            param_max: 1.0,
            param_log_scale: false,
            depth: 0.2,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::PolyPerVoice,
            enabled: true,
        },
    ];

    let targets = vec![
        ModTargetDescriptor {
            node_idx: 0,
            param_hash: cutoff_hash,
            base_norm: 0.5,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            smooth_ms: 4.0,
        },
        ModTargetDescriptor {
            node_idx: 0,
            param_hash: reso_hash,
            base_norm: 0.3,
            param_min: 0.1,
            param_max: 10.0,
            param_log_scale: false,
            smooth_ms: 3.0,
        },
        ModTargetDescriptor {
            node_idx: 1,
            param_hash: mix_hash,
            base_norm: 0.2,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            smooth_ms: 5.0,
        },
        ModTargetDescriptor {
            node_idx: 2,
            param_hash: pan_hash,
            base_norm: 0.5,
            param_min: -1.0,
            param_max: 1.0,
            param_log_scale: false,
            smooth_ms: 2.0,
        },
    ];

    let macro_configs = vec![
        TrackMacroSlotConfig {
            slot_index: 0,
            initial_value_norm: 0.75,
            smooth_ms: 4.0,
            bindings: vec![
                TrackMacroBindingConfig {
                    node_idx: 1,
                    param_hash: mix_hash,
                    range_start_norm: 0.15,
                    range_end_norm: 0.85,
                    curve: ModCurveKind::Linear,
                    enabled: true,
                },
                TrackMacroBindingConfig {
                    node_idx: 0,
                    param_hash: cutoff_hash,
                    range_start_norm: 0.85,
                    range_end_norm: 0.25,
                    curve: ModCurveKind::Exponential,
                    enabled: true,
                },
            ],
        },
        TrackMacroSlotConfig {
            slot_index: 1,
            initial_value_norm: 0.4,
            smooth_ms: 2.0,
            bindings: Vec::new(),
        },
    ];

    let macro_bank = CompiledTrackMacroBank::compile(&macro_configs, sample_rate_hz).unwrap();
    CompiledTrackModMatrix::compile(sample_rate_hz, bpm, &sources, &routes, &targets, macro_bank)
        .unwrap()
}

fn generate_sidechain(total_frames: usize, sample_rate_hz: f64) -> Vec<f64> {
    (0..total_frames)
        .map(|i| {
            let t = (i as f64) / sample_rate_hz;
            let env = if (i / 600) % 2 == 0 { 0.85 } else { 0.1 };
            env * (TAU * 220.0 * t).sin() + 0.25 * (TAU * 880.0 * t).cos()
        })
        .collect()
}

#[test]
fn offline_vs_realtime_fixed_128_and_variable_chunks_match_within_tolerance() {
    let sr = 48_000.0;
    let bpm = 128.0;
    let total_frames = 4_096usize;
    let sidechain = generate_sidechain(total_frames, sr);
    let mpe = MpeInputFrame {
        channel_pressure: 0.4,
        poly_aftertouch: 0.65,
        slide_cc74: 0.72,
        pitch_bend: -0.3,
        velocity: 0.88,
        release_velocity: 0.2,
        key_track: 0.5,
        mod_wheel_cc1: 0.6,
    };

    let mut offline = build_comprehensive_matrix(sr, bpm);
    let mut rt_fixed = build_comprehensive_matrix(sr, bpm);
    let mut rt_var = build_comprehensive_matrix(sr, bpm);

    let mut offline_targets = [
        vec![0.0; total_frames],
        vec![0.0; total_frames],
        vec![0.0; total_frames],
        vec![0.0; total_frames],
    ];
    for frame in 0..total_frames {
        offline.process_sample(frame as u64, sidechain[frame], &mpe);
        for (t_idx, buf) in offline_targets.iter_mut().enumerate() {
            buf[frame] = offline.targets[t_idx].last_physical_value;
        }
    }

    let mut fixed_targets = [
        vec![0.0; total_frames],
        vec![0.0; total_frames],
        vec![0.0; total_frames],
        vec![0.0; total_frames],
    ];
    let mut pos = 0usize;
    while pos < total_frames {
        let len = (total_frames - pos).min(BLOCK_FRAMES);
        for offset in 0..len {
            let abs = pos + offset;
            rt_fixed.process_sample(abs as u64, sidechain[abs], &mpe);
            for (t_idx, buf) in fixed_targets.iter_mut().enumerate() {
                buf[abs] = rt_fixed.targets[t_idx].last_physical_value;
            }
        }
        pos += len;
    }

    let chunk_pattern = [17usize, 63, 128, 255, 73, 19, 131, 512];
    let mut var_targets = [
        vec![0.0; total_frames],
        vec![0.0; total_frames],
        vec![0.0; total_frames],
        vec![0.0; total_frames],
    ];
    let mut pos_var = 0usize;
    let mut chunk_idx = 0usize;
    while pos_var < total_frames {
        let len = (total_frames - pos_var).min(chunk_pattern[chunk_idx % chunk_pattern.len()]);
        for offset in 0..len {
            let abs = pos_var + offset;
            rt_var.process_sample(abs as u64, sidechain[abs], &mpe);
            for (t_idx, buf) in var_targets.iter_mut().enumerate() {
                buf[abs] = rt_var.targets[t_idx].last_physical_value;
            }
        }
        pos_var += len;
        chunk_idx += 1;
    }

    let mut max_abs_diff = 0.0_f64;
    for t_idx in 0..4 {
        for frame in 0..total_frames {
            let a = offline_targets[t_idx][frame];
            let b = fixed_targets[t_idx][frame];
            let c = var_targets[t_idx][frame];
            assert!(a.is_finite() && b.is_finite() && c.is_finite());
            max_abs_diff = max_abs_diff.max((a - b).abs()).max((a - c).abs());
        }
    }
    assert!(
        max_abs_diff <= 1e-6,
        "max_abs_diff exceeded tolerance: {max_abs_diff}"
    );
}

#[test]
fn realtime_hot_path_and_telemetry_are_strictly_zero_alloc() {
    let sr = 48_000.0;
    let mut matrix = build_comprehensive_matrix(sr, 120.0);
    let (mut producer, mut consumer) = ModTelemetryTripleBuffer::split();
    let sidechain = [0.25_f64; BLOCK_FRAMES];
    let mut out_physical = [0.0_f64; BLOCK_FRAMES];
    let mpe = MpeInputFrame {
        channel_pressure: 0.5,
        poly_aftertouch: 0.5,
        slide_cc74: 0.4,
        pitch_bend: 0.2,
        velocity: 0.9,
        release_velocity: 0.1,
        key_track: 0.6,
        mod_wheel_cc1: 0.7,
    };
    let cutoff_hash = param_key_hash("cutoff_hz");

    assert_no_alloc(|| {
        for block in 0..16u64 {
            let start = block * (BLOCK_FRAMES as u64);
            let _ = matrix.set_macro_norm(0, 0.2 + 0.04 * (block as f64));
            let _ = matrix.set_target_base_norm(0, cutoff_hash, 0.45);
            let _ = matrix.set_bpm(124.0);
            if block == 4 {
                matrix.retrigger_sources(start);
            }
            let written = matrix.process_block_into(start, &sidechain, &mpe, 0, &mut out_physical);
            assert_eq!(written, BLOCK_FRAMES);
            matrix.publish_telemetry(start + BLOCK_FRAMES as u64, &mut producer);
            let snap = consumer.read_latest();
            assert_eq!(snap.sequence, block + 1);
            assert_eq!(snap.sample_frame, start + BLOCK_FRAMES as u64);
            assert_eq!(snap.source_count, 8);
            assert_eq!(snap.target_count, 4);
        }
    });

    for &val in &out_physical {
        assert!(val.is_finite());
        assert!((20.0..=20_000.0).contains(&val));
    }
}

#[test]
fn macro_inverted_range_clamping_and_anti_zipper_smoothing_work() {
    let sr = 48_000.0;
    let reverb_hash = param_key_hash("reverb_mix");
    let filter_hash = param_key_hash("filter_cutoff");

    let macro_configs = vec![TrackMacroSlotConfig {
        slot_index: 0,
        initial_value_norm: 0.0,
        smooth_ms: 0.0,
        bindings: vec![
            TrackMacroBindingConfig {
                node_idx: 0,
                param_hash: reverb_hash,
                range_start_norm: 0.1,
                range_end_norm: 0.9,
                curve: ModCurveKind::Linear,
                enabled: true,
            },
            TrackMacroBindingConfig {
                node_idx: 1,
                param_hash: filter_hash,
                range_start_norm: 0.95,
                range_end_norm: 0.15,
                curve: ModCurveKind::Linear,
                enabled: true,
            },
        ],
    }];

    let targets = vec![
        ModTargetDescriptor {
            node_idx: 0,
            param_hash: reverb_hash,
            base_norm: 0.5,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            smooth_ms: 0.0,
        },
        ModTargetDescriptor {
            node_idx: 1,
            param_hash: filter_hash,
            base_norm: 0.5,
            param_min: 100.0,
            param_max: 10_000.0,
            param_log_scale: true,
            smooth_ms: 5.0,
        },
    ];

    let bank = CompiledTrackMacroBank::compile(&macro_configs, sr).unwrap();
    let mut matrix = CompiledTrackModMatrix::compile(sr, 120.0, &[], &[], &targets, bank).unwrap();
    let mpe = MpeInputFrame::zeroed();

    matrix.process_sample(0, 0.0, &mpe);
    let rev_at_zero = matrix.target_modulated_norm(0, reverb_hash).unwrap();
    assert!((rev_at_zero - 0.1).abs() < 1e-9);

    assert!(matrix.set_macro_norm(0, 1.0));
    matrix.process_sample(1, 0.0, &mpe);
    let rev_at_one = matrix.target_modulated_norm(0, reverb_hash).unwrap();
    assert!((rev_at_one - 0.9).abs() < 1e-9);

    let smoothed_step_1 = matrix.target_modulated_norm(1, filter_hash).unwrap();
    assert!(smoothed_step_1 < 0.95 && smoothed_step_1 > 0.15);

    let mut prev = smoothed_step_1;
    for f in 2..2_000u64 {
        matrix.process_sample(f, 0.0, &mpe);
        let cur = matrix.target_modulated_norm(1, filter_hash).unwrap();
        assert!(cur <= prev + 1e-12);
        prev = cur;
    }
    assert!((prev - 0.15).abs() < 1e-3);
}

#[test]
fn all_lfo_waveforms_retrigger_and_non_finite_resilience() {
    let sr = 48_000.0;
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::Square,
        LfoWaveform::SampleAndHold,
    ];
    let target_hash = param_key_hash("gain");
    let sources: Vec<ModSourceConfig> = waveforms
        .iter()
        .enumerate()
        .map(|(idx, &wf)| ModSourceConfig::Lfo {
            waveform: wf,
            rate_hz: 5.0,
            sync_bpm: false,
            sync_division: SyncDivision::Quarter,
            phase_offset: 0.0,
            retrigger: true,
            smooth_ms: 0.0,
            polarity: ModPolarity::Bipolar,
            seed: 500 + idx as u64,
        })
        .collect();
    let routes: Vec<ModRouteConfig> = (0..waveforms.len())
        .map(|idx| ModRouteConfig {
            source_idx: idx as u8,
            via_source_idx: None,
            target_node_idx: 0,
            target_param_hash: target_hash,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            depth: 0.1,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        })
        .collect();
    let targets = vec![ModTargetDescriptor {
        node_idx: 0,
        param_hash: target_hash,
        base_norm: 0.5,
        param_min: 0.0,
        param_max: 1.0,
        param_log_scale: false,
        smooth_ms: 1.0,
    }];
    let bank = CompiledTrackMacroBank::empty(sr).unwrap();
    let mut matrix =
        CompiledTrackModMatrix::compile(sr, 120.0, &sources, &routes, &targets, bank).unwrap();

    let nan_mpe = MpeInputFrame {
        channel_pressure: f64::NAN,
        poly_aftertouch: f64::INFINITY,
        slide_cc74: f64::NEG_INFINITY,
        pitch_bend: f64::NAN,
        velocity: 1.5,
        release_velocity: -0.5,
        key_track: f64::NAN,
        mod_wheel_cc1: f64::INFINITY,
    };

    matrix.process_sample(0, f64::NAN, &nan_mpe);
    let sine_at_0 = matrix.source_values[0];
    assert!(sine_at_0.abs() < 1e-9);

    for f in 1..2400u64 {
        matrix.process_sample(
            f,
            if f % 2 == 0 { f64::INFINITY } else { f64::NAN },
            &nan_mpe,
        );
    }
    matrix.retrigger_sources(2400);
    matrix.process_sample(2400, 0.0, &nan_mpe);
    let sine_retriggered = matrix.source_values[0];
    assert!(sine_retriggered.abs() < 1e-9);

    assert!(!matrix.set_bpm(f64::NAN));
    assert!(!matrix.set_macro_norm(0, f64::INFINITY));
    assert!(!matrix.set_target_base_norm(0, target_hash, f64::NAN));
    let val = matrix.target_physical_value(0, target_hash).unwrap();
    assert!(val.is_finite());
    assert!((0.0..=1.0).contains(&val));
}

#[test]
fn telemetry_triple_buffer_is_lock_free_and_monotonic_across_threads() {
    let sr = 48_000.0;
    let mut matrix = build_comprehensive_matrix(sr, 128.0);
    let (mut producer, mut consumer) = ModTelemetryTripleBuffer::split();
    let done = Arc::new(AtomicBool::new(false));
    let done_reader = Arc::clone(&done);

    let reader_handle = thread::spawn(move || {
        let mut last_seq = 0u64;
        let mut reads = 0u64;
        while !done_reader.load(Ordering::Acquire) || reads < 10 {
            let snap = consumer.read_latest();
            assert!(snap.sequence >= last_seq);
            last_seq = snap.sequence;
            for &v in &snap.source_values {
                assert!(v.is_finite());
            }
            for &m in &snap.macro_values {
                assert!(m.is_finite());
            }
            for t in &snap.targets {
                if t.active {
                    assert!(t.base_norm.is_finite());
                    assert!(t.modulated_norm.is_finite());
                    assert!(t.min_swing_norm.is_finite());
                    assert!(t.max_swing_norm.is_finite());
                    assert!(t.min_swing_norm <= t.max_swing_norm + 1e-6);
                }
            }
            reads += 1;
        }
        last_seq
    });

    let mpe = MpeInputFrame::zeroed();
    let sidechain = [0.4_f64; BLOCK_FRAMES];
    for block in 0..200u64 {
        matrix.process_block_with_telemetry(
            block * (BLOCK_FRAMES as u64),
            &sidechain,
            &mpe,
            &mut producer,
        );
    }
    done.store(true, Ordering::Release);
    let observed_seq = reader_handle.join().unwrap();
    let final_snap = matrix.snapshot_telemetry(200 * (BLOCK_FRAMES as u64));
    assert!(observed_seq <= 200);
    assert_eq!(final_snap.sequence, 201);
}

#[test]
fn capacity_limits_and_fail_fast_validation_errors() {
    let sr = 48_000.0;
    let empty_bank = CompiledTrackMacroBank::empty(sr).unwrap();

    let too_many_sources =
        vec![ModSourceConfig::Macro { slot_index: 0 }; MAX_TRACK_MOD_SOURCES + 1];
    assert!(matches!(
        CompiledTrackModMatrix::compile(sr, 120.0, &too_many_sources, &[], &[], empty_bank),
        Err(ModMatrixRtError::TooManySources { .. })
    ));

    let valid_sources = vec![ModSourceConfig::Macro { slot_index: 0 }; MAX_TRACK_MOD_SOURCES];
    let too_many_routes = vec![
        ModRouteConfig {
            source_idx: 0,
            via_source_idx: None,
            target_node_idx: 0,
            target_param_hash: 1,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            depth: 0.1,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        };
        MAX_TRACK_MOD_ROUTES + 1
    ];
    assert!(matches!(
        CompiledTrackModMatrix::compile(
            sr,
            120.0,
            &valid_sources,
            &too_many_routes,
            &[],
            empty_bank
        ),
        Err(ModMatrixRtError::TooManyRoutes { .. })
    ));

    let bad_log_target = vec![ModTargetDescriptor {
        node_idx: 0,
        param_hash: 1,
        base_norm: 0.5,
        param_min: 0.0,
        param_max: 1000.0,
        param_log_scale: true,
        smooth_ms: 5.0,
    }];
    assert!(matches!(
        CompiledTrackModMatrix::compile(sr, 120.0, &[], &[], &bad_log_target, empty_bank),
        Err(ModMatrixRtError::InvalidTargetRange { .. })
    ));

    let bad_env = vec![ModSourceConfig::EnvelopeFollower {
        attack_ms: 5.0,
        release_ms: 50.0,
        sensitivity_db: 0.0,
        low_cut_hz: 500.0,
        high_cut_hz: 200.0,
    }];
    assert!(matches!(
        CompiledTrackModMatrix::compile(sr, 120.0, &bad_env, &[], &[], empty_bank),
        Err(ModMatrixRtError::InvalidCutoffRange { .. })
    ));

    let bad_macro_slot = vec![TrackMacroSlotConfig {
        slot_index: TRACK_MACRO_SLOT_COUNT as u8,
        initial_value_norm: 0.5,
        smooth_ms: 5.0,
        bindings: Vec::new(),
    }];
    assert!(matches!(
        CompiledTrackMacroBank::compile(&bad_macro_slot, sr),
        Err(ModMatrixRtError::InvalidMacroSlot { .. })
    ));

    let too_many_bindings = vec![TrackMacroSlotConfig {
        slot_index: 0,
        initial_value_norm: 0.5,
        smooth_ms: 5.0,
        bindings: vec![
            TrackMacroBindingConfig {
                node_idx: 0,
                param_hash: 1,
                range_start_norm: 0.0,
                range_end_norm: 1.0,
                curve: ModCurveKind::Linear,
                enabled: true,
            };
            MAX_BINDINGS_PER_MACRO + 1
        ],
    }];
    assert!(matches!(
        CompiledTrackMacroBank::compile(&too_many_bindings, sr),
        Err(ModMatrixRtError::TooManyMacroBindings { .. })
    ));

    let full_routes = vec![
        ModRouteConfig {
            source_idx: 0,
            via_source_idx: Some(1),
            target_node_idx: 0,
            target_param_hash: 42,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            depth: 0.01,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        };
        MAX_TRACK_MOD_ROUTES
    ];
    let full_targets = vec![ModTargetDescriptor {
        node_idx: 0,
        param_hash: 42,
        base_norm: 0.5,
        param_min: 0.0,
        param_max: 1.0,
        param_log_scale: false,
        smooth_ms: 2.0,
    }];
    let mut full_matrix = CompiledTrackModMatrix::compile(
        sr,
        120.0,
        &valid_sources,
        &full_routes,
        &full_targets,
        empty_bank,
    )
    .unwrap();
    let mpe = MpeInputFrame::zeroed();
    assert_no_alloc(|| {
        for f in 0..BLOCK_FRAMES as u64 {
            full_matrix.process_sample(f, 0.1, &mpe);
        }
    });
    assert!(
        full_matrix
            .target_physical_value(0, 42)
            .unwrap()
            .is_finite()
    );
}
