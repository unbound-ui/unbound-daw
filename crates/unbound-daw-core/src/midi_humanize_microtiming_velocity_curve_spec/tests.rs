use std::collections::BTreeSet;

use super::{
    BeatPositionClass, DurationOverlapConfig, GridSignature, HumanizeBatchInput, HumanizeConfig,
    HumanizeError, MicrotimingConfig, MidiHumanizePipeline, MidiNoteEvent, SplitMix64,
    SustainPedalEvent, VelocityConfig, VelocityCurveMode, VelocityKnot, evaluate_velocity_curve,
    validate_config,
};

fn build_pipeline(config: HumanizeConfig) -> MidiHumanizePipeline {
    match MidiHumanizePipeline::new(config) {
        Ok(pipeline) => pipeline,
        Err(err) => {
            assert!(false, "初始化管线失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_splitmix64_determinism_and_gaussian_bounds() {
    let mut prng_a = SplitMix64::from_seed(123_456_789);
    let mut prng_b = SplitMix64::from_seed(123_456_789);

    for _ in 0..64 {
        assert_eq!(prng_a.next_u64(), prng_b.next_u64());
    }

    let mut prng_c = SplitMix64::from_seed(987_654_321);
    let mut sum = 0.0;
    let count = 2000usize;
    for _ in 0..count {
        let sample = prng_c.next_clamped_gaussian(8.0, 20.0);
        assert!(sample.is_finite());
        assert!(sample >= -20.0 && sample <= 20.0);
        sum += sample;
    }
    let mean = sum / (count as f64);
    assert!(mean.abs() < 1.5);
    assert_eq!(prng_c.next_clamped_gaussian(0.0, 20.0), 0.0);
    assert_eq!(prng_c.next_clamped_gaussian(8.0, 0.0), 0.0);
}

#[test]
fn test_grid_classification_push_pull_and_swing_composition() {
    let config = HumanizeConfig {
        grid: GridSignature {
            ppq: 480,
            beats_per_bar: 4,
            beat_unit: 4,
            subdivision_per_beat: 2,
        },
        microtiming: MicrotimingConfig {
            push_pull_ticks: 5,
            downbeat_bias_ticks: -4,
            strong_beat_bias_ticks: -2,
            weak_beat_bias_ticks: 3,
            subdivision_bias_ticks: 6,
            swing_ratio: 0.65,
            swing_strength: 1.0,
            jitter_std_dev_ticks: 0.0,
            ..MicrotimingConfig::default()
        },
        ..HumanizeConfig::default()
    };

    let pipeline = build_pipeline(config);
    assert_eq!(pipeline.config().grid.ppq, 480);

    assert_eq!(
        pipeline.classify_beat_position(0),
        BeatPositionClass::Downbeat
    );
    assert_eq!(
        pipeline.classify_beat_position(480),
        BeatPositionClass::WeakBeat
    );
    assert_eq!(
        pipeline.classify_beat_position(960),
        BeatPositionClass::StrongBeat
    );
    assert_eq!(
        pipeline.classify_beat_position(240),
        BeatPositionClass::OffbeatSubdivision
    );
    assert_eq!(
        pipeline.classify_beat_position(123),
        BeatPositionClass::FreePosition
    );

    assert_eq!(
        pipeline.compute_deterministic_timing_shift(0),
        (BeatPositionClass::Downbeat, 1)
    );
    assert_eq!(
        pipeline.compute_deterministic_timing_shift(480),
        (BeatPositionClass::WeakBeat, 8)
    );
    assert_eq!(
        pipeline.compute_deterministic_timing_shift(960),
        (BeatPositionClass::StrongBeat, 3)
    );
    assert_eq!(pipeline.compute_swing_offset_ticks(240), 72);
    assert_eq!(
        pipeline.compute_deterministic_timing_shift(240),
        (BeatPositionClass::OffbeatSubdivision, 83)
    );
    assert_eq!(
        pipeline.compute_deterministic_timing_shift(123),
        (BeatPositionClass::FreePosition, 5)
    );
}

#[test]
fn test_velocity_curves_compressor_and_soft_gate() {
    let lin = match evaluate_velocity_curve(&VelocityCurveMode::Linear, 0.5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性曲线求值失败：{}", err);
            0.0
        }
    };
    assert!((lin - 0.5).abs() < 1e-9);

    let exp = match evaluate_velocity_curve(&VelocityCurveMode::Exponential { gamma: 2.0 }, 0.5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "指数曲线求值失败：{}", err);
            0.0
        }
    };
    assert!((exp - 0.25).abs() < 1e-9);

    let scurve_mode = VelocityCurveMode::SCurve {
        steepness: 8.0,
        midpoint: 0.5,
    };
    let s_low = match evaluate_velocity_curve(&scurve_mode, 0.0) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    let s_mid = match evaluate_velocity_curve(&scurve_mode, 0.5) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    let s_high = match evaluate_velocity_curve(&scurve_mode, 1.0) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    assert!(s_low.abs() < 1e-9);
    assert!((s_mid - 0.5).abs() < 1e-6);
    assert!((s_high - 1.0).abs() < 1e-9);

    let piecewise = VelocityCurveMode::PiecewiseLinear {
        knots: vec![
            VelocityKnot {
                input: 0.0,
                output: 0.0,
            },
            VelocityKnot {
                input: 0.5,
                output: 0.8,
            },
            VelocityKnot {
                input: 1.0,
                output: 1.0,
            },
        ],
    };
    let pw_val = match evaluate_velocity_curve(&piecewise, 0.25) {
        Ok(v) => v,
        Err(_) => -1.0,
    };
    assert!((pw_val - 0.4).abs() < 1e-9);

    let config = HumanizeConfig {
        velocity: VelocityConfig {
            curve: VelocityCurveMode::Linear,
            accent_downbeat_delta: 10,
            accent_strong_beat_delta: 4,
            accent_weak_beat_delta: -2,
            accent_subdivision_delta: -6,
            jitter_std_dev: 0.0,
            jitter_max_abs: 0,
            soft_gate_threshold: 30,
            soft_gate_attenuation: 0.5,
            compressor_threshold: 100,
            compressor_ratio: 2.0,
            makeup_gain: 2,
            min_velocity: 5,
            max_velocity: 120,
        },
        ..HumanizeConfig::default()
    };
    let pipeline = build_pipeline(config);

    let loud = match pipeline.map_velocity(110, BeatPositionClass::Downbeat, 0.0) {
        Ok(v) => v,
        Err(_) => 0,
    };
    assert_eq!(loud, 112);

    let soft = match pipeline.map_velocity(20, BeatPositionClass::FreePosition, 0.0) {
        Ok(v) => v,
        Err(_) => 0,
    };
    assert_eq!(soft, 12);

    let floored = match pipeline.map_velocity(4, BeatPositionClass::OffbeatSubdivision, 0.0) {
        Ok(v) => v,
        Err(_) => 0,
    };
    assert_eq!(floored, 5);
}

#[test]
fn test_sustain_window_correction_and_same_pitch_overlap_prevention() {
    let config = HumanizeConfig {
        microtiming: MicrotimingConfig {
            jitter_std_dev_ticks: 0.0,
            ..MicrotimingConfig::default()
        },
        velocity: VelocityConfig {
            jitter_std_dev: 0.0,
            ..VelocityConfig::default()
        },
        duration_overlap: DurationOverlapConfig {
            duration_scale: 1.0,
            duration_jitter_std_dev_ticks: 0.0,
            min_duration_ticks: 10,
            prevent_same_pitch_overlap: true,
            overlap_gap_ticks: 5,
            enable_sustain_window_correction: true,
            sustain_cc64_threshold: 64,
            sustain_release_tail_ticks: 10,
            sustain_retrigger_gap_ticks: 15,
            ..DurationOverlapConfig::default()
        },
        ..HumanizeConfig::default()
    };

    let pipeline = build_pipeline(config);
    let input = HumanizeBatchInput {
        notes: vec![
            MidiNoteEvent {
                id: 1,
                channel: 0,
                pitch: 60,
                start_tick: 100,
                duration_ticks: 100,
                velocity: 90,
            },
            MidiNoteEvent {
                id: 2,
                channel: 0,
                pitch: 60,
                start_tick: 400,
                duration_ticks: 100,
                velocity: 85,
            },
            MidiNoteEvent {
                id: 3,
                channel: 0,
                pitch: 64,
                start_tick: 120,
                duration_ticks: 80,
                velocity: 80,
            },
        ],
        sustain_events: vec![
            SustainPedalEvent {
                id: 10,
                channel: 0,
                tick: 50,
                value: 127,
            },
            SustainPedalEvent {
                id: 11,
                channel: 0,
                tick: 600,
                value: 0,
            },
        ],
    };

    let output = match pipeline.process_batch(&input) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "批处理失败：{}", err);
            return;
        }
    };

    assert_eq!(output.sustain_windows.len(), 1);
    assert_eq!(output.sustain_windows[0].start_tick, 50);
    assert_eq!(output.sustain_windows[0].end_tick, 600);

    let note1 = &output.notes[0];
    assert!(note1.extended_by_sustain);
    assert!(note1.clipped_for_overlap);
    assert_eq!(note1.pedal_window_index, Some(0));
    assert_eq!(
        note1.humanized_start_tick + note1.humanized_duration_ticks,
        385
    );

    let note2 = &output.notes[1];
    assert!(note2.extended_by_sustain);
    assert!(!note2.clipped_for_overlap);
    assert_eq!(
        note2.humanized_start_tick + note2.humanized_duration_ticks,
        610
    );

    let note3 = &output.notes[2];
    assert!(note3.extended_by_sustain);
    assert!(!note3.clipped_for_overlap);
    assert_eq!(
        note3.humanized_start_tick + note3.humanized_duration_ticks,
        610
    );

    assert_eq!(output.summary.total_notes, 3);
    assert_eq!(output.summary.processed_notes, 3);
    assert_eq!(output.summary.skipped_notes, 0);
    assert_eq!(output.summary.overlap_clipped_count, 1);
    assert_eq!(output.summary.sustain_extended_count, 3);
    assert_eq!(output.summary.sustain_window_count, 1);
    assert_eq!(output.summary.per_channel_note_counts.get(&0), Some(&3));
}

#[test]
fn test_chord_cohesion_channel_filter_and_determinism() {
    let mut channel_filter = BTreeSet::new();
    channel_filter.insert(0);

    let config = HumanizeConfig {
        seed: 0xABCD_1234_5678_EF01,
        microtiming: MicrotimingConfig {
            jitter_std_dev_ticks: 10.0,
            jitter_max_abs_ticks: 25,
            preserve_chord_cohesion: true,
            chord_window_ticks: 15,
            chord_spread_scale: 0.2,
            ..MicrotimingConfig::default()
        },
        velocity: VelocityConfig {
            jitter_std_dev: 5.0,
            jitter_max_abs: 12,
            ..VelocityConfig::default()
        },
        duration_overlap: DurationOverlapConfig {
            duration_scale: 0.95,
            duration_jitter_std_dev_ticks: 6.0,
            duration_jitter_max_abs_ticks: 20,
            ..DurationOverlapConfig::default()
        },
        channel_filter,
        ..HumanizeConfig::default()
    };

    let pipeline = build_pipeline(config);
    let input = HumanizeBatchInput {
        notes: vec![
            MidiNoteEvent {
                id: 101,
                channel: 0,
                pitch: 60,
                start_tick: 480,
                duration_ticks: 240,
                velocity: 90,
            },
            MidiNoteEvent {
                id: 102,
                channel: 0,
                pitch: 64,
                start_tick: 485,
                duration_ticks: 240,
                velocity: 88,
            },
            MidiNoteEvent {
                id: 103,
                channel: 1,
                pitch: 48,
                start_tick: 480,
                duration_ticks: 480,
                velocity: 100,
            },
        ],
        sustain_events: vec![],
    };

    let run1 = match pipeline.process_batch(&input) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "首次批处理失败：{}", err);
            return;
        }
    };
    let run2 = match pipeline.process_batch(&input) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "二次批处理失败：{}", err);
            return;
        }
    };
    assert_eq!(run1, run2);

    assert!(!run1.notes[0].bypassed_by_channel_filter);
    assert!(!run1.notes[1].bypassed_by_channel_filter);
    assert!(run1.notes[2].bypassed_by_channel_filter);
    assert_eq!(run1.notes[2].humanized_start_tick, 480);
    assert_eq!(run1.notes[2].humanized_velocity, 100);
    assert_eq!(run1.summary.processed_notes, 2);
    assert_eq!(run1.summary.skipped_notes, 1);
    assert_eq!(run1.summary.per_channel_note_counts.get(&0), Some(&2));
    assert_eq!(run1.summary.per_channel_note_counts.get(&1), Some(&1));
}

#[test]
fn test_negative_start_tick_handling_and_open_sustain_pedal() {
    let clamp_cfg = HumanizeConfig {
        microtiming: MicrotimingConfig {
            push_pull_ticks: -50,
            clamp_negative_to_zero: true,
            ..MicrotimingConfig::default()
        },
        ..HumanizeConfig::default()
    };
    let clamp_pipeline = build_pipeline(clamp_cfg);
    let input = HumanizeBatchInput {
        notes: vec![MidiNoteEvent {
            id: 1,
            channel: 2,
            pitch: 62,
            start_tick: 10,
            duration_ticks: 100,
            velocity: 75,
        }],
        sustain_events: vec![SustainPedalEvent {
            id: 1,
            channel: 2,
            tick: 0,
            value: 100,
        }],
    };
    let clamped_out = match clamp_pipeline.process_batch(&input) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "归零模式不应报错：{}", err);
            return;
        }
    };
    assert_eq!(clamped_out.notes[0].humanized_start_tick, 0);
    assert_eq!(clamped_out.notes[0].timing_offset_ticks, -10);
    assert_eq!(clamped_out.sustain_windows.len(), 1);
    assert_eq!(clamped_out.sustain_windows[0].end_tick, 100);

    let strict_cfg = HumanizeConfig {
        microtiming: MicrotimingConfig {
            push_pull_ticks: -50,
            clamp_negative_to_zero: false,
            ..MicrotimingConfig::default()
        },
        ..HumanizeConfig::default()
    };
    let strict_pipeline = build_pipeline(strict_cfg);
    let err = match strict_pipeline.process_batch(&input) {
        Ok(_) => {
            assert!(false, "严格模式遇到负起始刻度必须报错");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err,
        HumanizeError::NegativeHumanizedStartTick {
            note_id: 1,
            computed_tick: -40
        }
    );
    assert!(err.to_string().contains("负值"));
}

#[test]
fn test_validation_and_chinese_error_messages() {
    let mut invalid_cases: Vec<HumanizeConfig> = Vec::new();

    let mut c1 = HumanizeConfig::default();
    c1.grid.ppq = 0;
    invalid_cases.push(c1);

    let mut c2 = HumanizeConfig::default();
    c2.grid.beats_per_bar = 0;
    invalid_cases.push(c2);

    let mut c3 = HumanizeConfig::default();
    c3.grid.beat_unit = 3;
    invalid_cases.push(c3);

    let mut c4 = HumanizeConfig::default();
    c4.grid.subdivision_per_beat = 0;
    invalid_cases.push(c4);

    let mut c5 = HumanizeConfig::default();
    c5.grid.ppq = 100;
    c5.grid.subdivision_per_beat = 3;
    invalid_cases.push(c5);

    let mut c6 = HumanizeConfig::default();
    c6.microtiming.swing_ratio = 0.9;
    invalid_cases.push(c6);

    let mut c7 = HumanizeConfig::default();
    c7.microtiming.swing_strength = -0.1;
    invalid_cases.push(c7);

    let mut c8 = HumanizeConfig::default();
    c8.microtiming.jitter_std_dev_ticks = -1.0;
    invalid_cases.push(c8);

    let mut c9 = HumanizeConfig::default();
    c9.microtiming.chord_spread_scale = 1.5;
    invalid_cases.push(c9);

    let mut c10 = HumanizeConfig::default();
    c10.velocity.curve = VelocityCurveMode::Exponential { gamma: 0.0 };
    invalid_cases.push(c10);

    let mut c11 = HumanizeConfig::default();
    c11.velocity.curve = VelocityCurveMode::SCurve {
        steepness: 0.0,
        midpoint: 0.5,
    };
    invalid_cases.push(c11);

    let mut c12 = HumanizeConfig::default();
    c12.velocity.curve = VelocityCurveMode::PiecewiseLinear {
        knots: vec![VelocityKnot {
            input: 0.0,
            output: 0.0,
        }],
    };
    invalid_cases.push(c12);

    let mut c13 = HumanizeConfig::default();
    c13.velocity.curve = VelocityCurveMode::PiecewiseLinear {
        knots: vec![
            VelocityKnot {
                input: 0.0,
                output: 0.0,
            },
            VelocityKnot {
                input: 0.5,
                output: 0.5,
            },
            VelocityKnot {
                input: 0.5,
                output: 0.8,
            },
            VelocityKnot {
                input: 1.0,
                output: 1.0,
            },
        ],
    };
    invalid_cases.push(c13);

    let mut c14 = HumanizeConfig::default();
    c14.velocity.curve = VelocityCurveMode::PiecewiseLinear {
        knots: vec![
            VelocityKnot {
                input: 0.1,
                output: 0.1,
            },
            VelocityKnot {
                input: 1.0,
                output: 1.0,
            },
        ],
    };
    invalid_cases.push(c14);

    let mut c15 = HumanizeConfig::default();
    c15.velocity.jitter_std_dev = f64::NAN;
    invalid_cases.push(c15);

    let mut c16 = HumanizeConfig::default();
    c16.velocity.soft_gate_attenuation = 1.5;
    invalid_cases.push(c16);

    let mut c17 = HumanizeConfig::default();
    c17.velocity.compressor_ratio = 0.5;
    invalid_cases.push(c17);

    let mut c18 = HumanizeConfig::default();
    c18.velocity.min_velocity = 80;
    c18.velocity.max_velocity = 60;
    invalid_cases.push(c18);

    let mut c19 = HumanizeConfig::default();
    c19.duration_overlap.duration_scale = 0.0;
    invalid_cases.push(c19);

    let mut c20 = HumanizeConfig::default();
    c20.duration_overlap.duration_jitter_std_dev_ticks = -2.0;
    invalid_cases.push(c20);

    let mut c21 = HumanizeConfig::default();
    c21.duration_overlap.min_duration_ticks = 0;
    invalid_cases.push(c21);

    let mut c22 = HumanizeConfig::default();
    c22.duration_overlap.sustain_cc64_threshold = 0;
    invalid_cases.push(c22);

    let mut c23 = HumanizeConfig::default();
    c23.channel_filter.insert(16);
    invalid_cases.push(c23);

    for cfg in invalid_cases {
        match validate_config(&cfg) {
            Ok(()) => assert!(false, "非法配置应校验失败"),
            Err(err) => {
                let text = err.to_string();
                assert!(!text.is_empty());
                assert!(
                    text.chars()
                        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
                );
            }
        }
    }

    let pipeline = build_pipeline(HumanizeConfig::default());
    let bad_inputs = vec![
        HumanizeBatchInput {
            notes: vec![MidiNoteEvent {
                id: 1,
                channel: 16,
                pitch: 60,
                start_tick: 0,
                duration_ticks: 100,
                velocity: 80,
            }],
            sustain_events: vec![],
        },
        HumanizeBatchInput {
            notes: vec![MidiNoteEvent {
                id: 1,
                channel: 0,
                pitch: 128,
                start_tick: 0,
                duration_ticks: 100,
                velocity: 80,
            }],
            sustain_events: vec![],
        },
        HumanizeBatchInput {
            notes: vec![MidiNoteEvent {
                id: 1,
                channel: 0,
                pitch: 60,
                start_tick: 0,
                duration_ticks: 100,
                velocity: 0,
            }],
            sustain_events: vec![],
        },
        HumanizeBatchInput {
            notes: vec![MidiNoteEvent {
                id: 1,
                channel: 0,
                pitch: 60,
                start_tick: 0,
                duration_ticks: 0,
                velocity: 80,
            }],
            sustain_events: vec![],
        },
        HumanizeBatchInput {
            notes: vec![
                MidiNoteEvent {
                    id: 7,
                    channel: 0,
                    pitch: 60,
                    start_tick: 0,
                    duration_ticks: 100,
                    velocity: 80,
                },
                MidiNoteEvent {
                    id: 7,
                    channel: 0,
                    pitch: 64,
                    start_tick: 120,
                    duration_ticks: 100,
                    velocity: 80,
                },
            ],
            sustain_events: vec![],
        },
        HumanizeBatchInput {
            notes: vec![],
            sustain_events: vec![SustainPedalEvent {
                id: 9,
                channel: 0,
                tick: 0,
                value: 128,
            }],
        },
    ];

    for bad in bad_inputs {
        match pipeline.process_batch(&bad) {
            Ok(_) => assert!(false, "非法批次输入应返回错误"),
            Err(err) => {
                let text = err.to_string();
                assert!(
                    text.chars()
                        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
                );
            }
        }
    }
}

#[test]
fn test_empty_batch_and_same_start_overlap_floor() {
    let pipeline = build_pipeline(HumanizeConfig::default());
    let empty_out = match pipeline.process_batch(&HumanizeBatchInput {
        notes: vec![],
        sustain_events: vec![],
    }) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "空批次不应失败：{}", err);
            return;
        }
    };
    assert_eq!(empty_out.summary.total_notes, 0);
    assert_eq!(empty_out.summary.mean_timing_offset_ticks, 0.0);
    assert_eq!(empty_out.summary.mean_velocity_delta, 0.0);
    assert_eq!(empty_out.summary.min_output_velocity, None);
    assert_eq!(empty_out.summary.max_output_velocity, None);

    let same_start_out = match pipeline.process_batch(&HumanizeBatchInput {
        notes: vec![
            MidiNoteEvent {
                id: 1,
                channel: 0,
                pitch: 60,
                start_tick: 480,
                duration_ticks: 240,
                velocity: 90,
            },
            MidiNoteEvent {
                id: 2,
                channel: 0,
                pitch: 60,
                start_tick: 480,
                duration_ticks: 240,
                velocity: 95,
            },
        ],
        sustain_events: vec![],
    }) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "同起始刻度防重叠不应失败：{}", err);
            return;
        }
    };
    assert!(same_start_out.notes[0].clipped_for_overlap);
    assert_eq!(same_start_out.notes[0].humanized_duration_ticks, 1);
    assert!(!same_start_out.notes[1].clipped_for_overlap);
    assert_eq!(same_start_out.notes[1].humanized_duration_ticks, 240);
}
