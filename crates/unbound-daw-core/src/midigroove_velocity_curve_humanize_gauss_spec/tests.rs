use super::*;

fn sample_notes(count: u64) -> Vec<MidiNoteEvent> {
    let mut notes = Vec::new();
    for i in 0..count {
        let vel = ((i * 7 + 19) % 127 + 1) as u8;
        notes.push(MidiNoteEvent {
            note_id: i + 1,
            start_tick: (i as i64) * 240,
            duration_ticks: 240,
            pitch: (48 + (i % 24)) as u8,
            velocity_7bit: vel,
            velocity_16bit: None,
        });
    }
    notes
}

#[test]
fn test_midi1_midi2_velocity_conversion_and_monotonicity() {
    assert_eq!(default_ppq(), 960);
    assert_eq!(midi1_max_velocity(), 127);
    assert_eq!(midi2_max_velocity(), 65_535);

    assert_eq!(midi1_to_midi2_velocity(0), Ok(0));
    assert_eq!(midi1_to_midi2_velocity(64), Ok(32_768));
    assert_eq!(midi1_to_midi2_velocity(127), Ok(65_535));
    assert!(midi1_to_midi2_velocity(128).is_err());

    let mut prev = 0_u16;
    for v7 in 1..=127_u8 {
        match midi1_to_midi2_velocity(v7) {
            Ok(v16) => {
                assert!(v16 > prev);
                assert_eq!(midi2_to_midi1_velocity(v16), v7);
                prev = v16;
            }
            Err(_) => assert!(false),
        }
    }

    assert_eq!(midi2_to_midi1_velocity(0), 0);
    assert_eq!(midi2_to_midi1_velocity(1), 1);
    assert_eq!(midi2_to_midi1_velocity(65_535), 127);

    assert_eq!(unit_f64_to_midi1(0.0001, true), Ok(1));
    assert_eq!(unit_f64_to_midi1(0.0, true), Ok(0));
    assert!(unit_f64_to_midi1(f64::NAN, true).is_err());
    assert_eq!(unit_f64_to_midi2(0.000_001, true), Ok(1));
    assert_eq!(unit_f64_to_midi2(0.0, true), Ok(0));
    assert!(unit_f64_to_midi2(f64::INFINITY, true).is_err());
}

#[test]
fn test_all_seven_velocity_curves_and_monotonicity() {
    let curves = vec![
        VelocityCurveKind::Linear {
            slope: 1.0,
            offset: 0.0,
        },
        VelocityCurveKind::Gamma { gamma: 2.2 },
        VelocityCurveKind::SCurve {
            steepness: 8.0,
            midpoint: 0.5,
        },
        VelocityCurveKind::Logarithmic { strength: 12.0 },
        VelocityCurveKind::Exponential { strength: 4.5 },
        VelocityCurveKind::Fixed { velocity_7bit: 96 },
        VelocityCurveKind::Compander {
            threshold: 0.6,
            ratio: 3.0,
            knee_width: 0.2,
            makeup_gain: 1.15,
            gate_floor: 0.1,
            gate_attenuation: 0.25,
        },
    ];

    for kind in curves {
        let cfg = VelocityCurveConfig {
            kind,
            min_output_7bit: 1,
            max_output_7bit: 127,
            preserve_zero_as_note_off: true,
        };
        match cfg.verify_monotonicity() {
            Ok(report) => {
                assert!(report.is_monotonic_7bit);
                assert!(report.is_monotonic_16bit);
                assert_eq!(report.sampled_16bit_points, 257);
                assert!(report.min_mapped_7bit >= 1);
                assert!(report.max_mapped_7bit <= 127);
            }
            Err(_) => assert!(false),
        }
        assert_eq!(cfg.map_velocity_7bit(0), Ok(0));
        assert_eq!(cfg.map_velocity_16bit(0), Ok(0));
    }
}

#[test]
fn test_compander_compression_and_gate_behavior() {
    let comp_cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::Compander {
            threshold: 0.5,
            ratio: 4.0,
            knee_width: 0.1,
            makeup_gain: 1.0,
            gate_floor: 0.15,
            gate_attenuation: 0.1,
        },
        min_output_7bit: 1,
        max_output_7bit: 127,
        preserve_zero_as_note_off: true,
    };
    let low_out = match comp_cfg.evaluate_unit(0.1) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!((low_out - 0.01).abs() < 1e-9);

    let high_out = match comp_cfg.evaluate_unit(0.9) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!((high_out - 0.6).abs() < 1e-9);

    let exp_cfg = VelocityCurveConfig {
        kind: VelocityCurveKind::Compander {
            threshold: 0.5,
            ratio: 0.5,
            knee_width: 0.0,
            makeup_gain: 1.0,
            gate_floor: 0.0,
            gate_attenuation: 1.0,
        },
        min_output_7bit: 1,
        max_output_7bit: 127,
        preserve_zero_as_note_off: true,
    };
    let exp_out = match exp_cfg.evaluate_unit(0.7) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!((exp_out - 0.9).abs() < 1e-9);
}

#[test]
fn test_prng_seed_reproducibility_and_gaussian_distribution() {
    for algo in [PrngAlgorithm::SplitMix64, PrngAlgorithm::Xorshift64Star] {
        let mut rng_a = DeterministicPrng::new(0, 42, algo);
        let mut rng_b = DeterministicPrng::new(0, 42, algo);
        let mut sum = 0.0_f64;
        let mut sq_sum = 0.0_f64;
        let n = 4000_usize;
        for _ in 0..n {
            let za = rng_a.next_standard_normal();
            let zb = rng_b.next_standard_normal();
            assert_eq!(za.to_bits(), zb.to_bits());
            assert!(za.is_finite());
            sum += za;
            sq_sum += za * za;
        }
        let mean = sum / (n as f64);
        let std_dev = ((sq_sum / (n as f64)) - mean * mean).sqrt();
        assert!(mean.abs() < 0.08);
        assert!(std_dev > 0.9 && std_dev < 1.1);
    }
}

#[test]
fn test_processor_determinism_and_histogram_snapshot() {
    let curve = VelocityCurveConfig {
        kind: VelocityCurveKind::SCurve {
            steepness: 6.0,
            midpoint: 0.5,
        },
        min_output_7bit: 8,
        max_output_7bit: 124,
        preserve_zero_as_note_off: true,
    };
    let humanize = GaussianHumanizeConfig::default();
    let processor =
        match MidiGrooveProcessor::new(curve, humanize, VelocityResolution::Midi1SevenBit) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };

    let notes = sample_notes(64);
    let run_a = match processor.process_batch(&notes) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let run_b = match processor.process_batch(&notes) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(run_a, run_b);
    assert_eq!(run_a.events.len(), 64);
    assert_eq!(run_a.report.total_notes, 64);
    assert_eq!(run_a.report.histogram.bucket_count, 16);
    assert!(!run_a.report.histogram.active_bucket_indices.is_empty());
    assert!(run_a.report.summary_zh.contains("已完成 64 个音符"));

    let total_bucket_hits: usize = run_a.report.histogram.velocity_buckets.values().sum();
    assert_eq!(total_bucket_hits, 64);

    for ev in &run_a.events {
        assert!(ev.tick_offset.abs() <= 30);
        assert!(ev.humanized_start_tick >= 0);
        assert!(ev.duration_ratio_applied >= 0.75 && ev.duration_ratio_applied <= 1.25);
        assert!(ev.humanized_velocity_7bit >= 1 && ev.humanized_velocity_7bit <= 127);
        assert_eq!(
            ev.humanized_velocity_16bit,
            match midi1_to_midi2_velocity(ev.humanized_velocity_7bit) {
                Ok(v) => v,
                Err(_) => 0,
            }
        );
    }
}

#[test]
fn test_extreme_boundaries_zero_and_127_and_midi2_mode() {
    let curve = VelocityCurveConfig::default();
    let humanize = GaussianHumanizeConfig {
        seed: 9999,
        algorithm: PrngAlgorithm::Xorshift64Star,
        tick_sigma: 40.0,
        tick_clamp: 60,
        duration_ratio_sigma: 0.25,
        duration_ratio_min: 0.5,
        duration_ratio_max: 1.5,
        velocity_sigma: 25.0,
        velocity_clamp: 40,
        velocity_min_7bit: 1,
        velocity_max_7bit: 127,
        preserve_zero_velocity: true,
        allow_negative_start_tick: false,
        min_duration_ticks: 10,
        histogram_buckets: 8,
    };

    let processor =
        match MidiGrooveProcessor::new(curve, humanize, VelocityResolution::Midi2SixteenBit) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };

    let edge_notes = vec![
        MidiNoteEvent {
            note_id: 100,
            start_tick: 0,
            duration_ticks: 12,
            pitch: 60,
            velocity_7bit: 0,
            velocity_16bit: Some(0),
        },
        MidiNoteEvent {
            note_id: 101,
            start_tick: 0,
            duration_ticks: 12,
            pitch: 62,
            velocity_7bit: 1,
            velocity_16bit: Some(512),
        },
        MidiNoteEvent {
            note_id: 102,
            start_tick: 0,
            duration_ticks: 12,
            pitch: 64,
            velocity_7bit: 127,
            velocity_16bit: Some(65_535),
        },
        MidiNoteEvent {
            note_id: 103,
            start_tick: 120,
            duration_ticks: 12,
            pitch: 67,
            velocity_7bit: 127,
            velocity_16bit: None,
        },
    ];

    let outcome = match processor.process_batch(&edge_notes) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(outcome.report.zero_velocity_preserved_count, 1);
    assert!(outcome.events[0].zero_velocity_preserved);
    assert_eq!(outcome.events[0].humanized_velocity_7bit, 0);
    assert_eq!(outcome.events[0].humanized_velocity_16bit, 0);

    for ev in &outcome.events[1..] {
        assert!(!ev.zero_velocity_preserved);
        assert!(ev.humanized_velocity_7bit >= 1 && ev.humanized_velocity_7bit <= 127);
        assert!(ev.humanized_velocity_16bit >= 512);
        assert!(ev.humanized_duration_ticks >= 10);
        assert!(ev.humanized_start_tick >= 0);
    }
}

#[test]
fn test_chinese_error_messages_and_validation() {
    let bad_curve = VelocityCurveConfig {
        kind: VelocityCurveKind::Gamma { gamma: f64::NAN },
        ..VelocityCurveConfig::default()
    };
    match bad_curve.validate() {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("非有限浮点数"));
        }
        Ok(()) => assert!(false),
    }

    let bad_range = VelocityCurveConfig {
        min_output_7bit: 100,
        max_output_7bit: 50,
        ..VelocityCurveConfig::default()
    };
    match bad_range.validate() {
        Err(err) => assert!(err.to_string().contains("无效的 7 位力度输出区间")),
        Ok(()) => assert!(false),
    }

    let bad_humanize = GaussianHumanizeConfig {
        histogram_buckets: 1,
        ..GaussianHumanizeConfig::default()
    };
    match bad_humanize.validate() {
        Err(err) => assert!(err.to_string().contains("直方图分桶数")),
        Ok(()) => assert!(false),
    }

    let bad_note = MidiNoteEvent {
        note_id: 77,
        start_tick: 0,
        duration_ticks: 0,
        pitch: 60,
        velocity_7bit: 80,
        velocity_16bit: None,
    };
    let processor = match MidiGrooveProcessor::new(
        VelocityCurveConfig::default(),
        GaussianHumanizeConfig::default(),
        VelocityResolution::Midi1SevenBit,
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    match processor.process_batch(&[bad_note]) {
        Err(err) => assert!(err.to_string().contains("音符 77 输入参数无效")),
        Ok(_) => assert!(false),
    }

    let empty_outcome = match processor.process_batch(&[]) {
        Ok(o) => o,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(empty_outcome.report.total_notes, 0);
    assert_eq!(empty_outcome.report.velocity_stats.sample_count, 0);
}
