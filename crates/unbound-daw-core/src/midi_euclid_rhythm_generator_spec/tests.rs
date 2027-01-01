use super::*;

#[test]
fn bjorklund_classic_patterns() {
    let tresillo = bjorklund(8, 3);
    assert_eq!(
        tresillo,
        Ok(vec![true, false, false, true, false, false, true, false])
    );

    let cinquillo = bjorklund(8, 5);
    assert_eq!(
        cinquillo,
        Ok(vec![true, false, true, true, false, true, true, false])
    );

    let bossa = bjorklund(16, 5);
    assert_eq!(
        bossa,
        Ok(vec![
            true, false, false, true, false, false, true, false, false, true, false, false, true,
            false, false, false
        ])
    );

    let empty = bjorklund(4, 0);
    assert_eq!(empty, Ok(vec![false, false, false, false]));

    let full = bjorklund(4, 4);
    assert_eq!(full, Ok(vec![true, true, true, true]));
}

#[test]
fn rotation_and_pattern_metrics() {
    let spec = EuclidPatternSpec {
        steps: 8,
        pulses: 3,
        rotation: 2,
    };
    let pattern = build_euclid_pattern(spec);
    assert!(pattern.is_ok());
    if let Ok(pat) = pattern {
        assert_eq!(pat.steps(), 8);
        assert_eq!(pat.pulses(), 3);
        assert_eq!(pat.rotation(), 2);
        assert_eq!(
            pat.hits(),
            &[true, false, true, false, false, true, false, false]
        );
        assert_eq!(pat.hit_indices(), vec![0, 2, 5]);
        assert_eq!(pat.inter_onset_intervals(), vec![2, 3, 3]);
        assert!((pat.density() - 0.375).abs() < 1e-9);
        assert!(pat.is_hit(5));
        assert!(!pat.is_hit(1));
        assert_eq!(
            pat.complement(),
            vec![false, true, false, true, true, false, true, true]
        );
    }

    let neg = rotate_steps(&[true, false, false, true, false, false, true, false], -3);
    assert_eq!(
        neg,
        vec![true, false, false, true, false, true, false, false]
    );
}

#[test]
fn accent_weights_and_velocity_mapping() {
    let hits = [true, false, false, true, false, false, true, false];

    let uniform = compute_accent_weights(&hits, &AccentWeightMode::Uniform);
    assert_eq!(uniform, Ok(vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]));

    let downbeat = compute_accent_weights(&hits, &AccentWeightMode::DownbeatBoost { boost: 2.0 });
    assert_eq!(downbeat, Ok(vec![1.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.5, 0.0]));

    let gap_prop = compute_accent_weights(&hits, &AccentWeightMode::GapProportional);
    assert_eq!(
        gap_prop,
        Ok(vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0 / 3.0, 0.0])
    );

    let strong_weak = compute_accent_weights(
        &hits,
        &AccentWeightMode::StrongWeak {
            strong: 1.0,
            weak: 0.4,
            period: 3,
        },
    );
    assert_eq!(
        strong_weak,
        Ok(vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0])
    );

    let custom = compute_accent_weights(&hits, &AccentWeightMode::Custom(vec![1.0, 0.5, 0.25]));
    assert_eq!(custom, Ok(vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]));

    let v_low = map_weight_to_velocity(0.0, 60, 120);
    let v_mid = map_weight_to_velocity(0.5, 60, 120);
    let v_high = map_weight_to_velocity(1.0, 60, 120);
    assert_eq!(v_low, Ok(60));
    assert_eq!(v_mid, Ok(90));
    assert_eq!(v_high, Ok(120));
}

#[test]
fn multivoice_lcm_and_midi_export_determinism() {
    let kick = EuclidVoiceSpec {
        voice_id: 1,
        pattern: EuclidPatternSpec {
            steps: 8,
            pulses: 3,
            rotation: 0,
        },
        accent_mode: AccentWeightMode::DownbeatBoost { boost: 2.0 },
        channel: 9,
        pitch: 36,
        min_velocity: 80,
        max_velocity: 120,
        gate_ratio: 0.5,
        step_subdivision: 4,
        swing_ratio: 0.5,
    };
    let hat = EuclidVoiceSpec {
        voice_id: 2,
        pattern: EuclidPatternSpec {
            steps: 6,
            pulses: 2,
            rotation: 0,
        },
        accent_mode: AccentWeightMode::Uniform,
        channel: 9,
        pitch: 42,
        min_velocity: 70,
        max_velocity: 100,
        gate_ratio: 0.25,
        step_subdivision: 4,
        swing_ratio: 0.5,
    };

    let voices = vec![kick, hat];
    let cycle_ticks = compute_polymetric_cycle_ticks(&voices, 960);
    assert_eq!(cycle_ticks, Ok(5760));

    let first = export_midi_events(&voices, 960, 1);
    let second = export_midi_events(&voices, 960, 1);
    assert!(first.is_ok());
    assert_eq!(first, second);

    if let Ok(result) = first {
        assert_eq!(result.ppq, 960);
        assert_eq!(result.cycle_ticks, 5760);
        assert_eq!(result.total_ticks, 5760);
        assert_eq!(result.events.len(), 34);
        assert!(result.events.windows(2).all(|w| w[0].tick <= w[1].tick));

        let coincident = summarize_coincident_hits(&result);
        assert_eq!(coincident.get(&0), Some(&vec![1, 2]));
        assert_eq!(coincident.get(&720), Some(&vec![1, 2]));
    }
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let err_zero = bjorklund(0, 0);
    assert_eq!(err_zero, Err(EuclidRhythmError::ZeroSteps));
    if let Err(err) = err_zero {
        assert!(err.to_string().contains("步数必须大于 0"));
    }

    let err_pulses = bjorklund(4, 5);
    assert_eq!(
        err_pulses,
        Err(EuclidRhythmError::PulsesExceedSteps {
            pulses: 5,
            steps: 4
        })
    );
    if let Err(err) = err_pulses {
        assert!(err.to_string().contains("脉冲数 5"));
    }

    let err_weight = compute_accent_weights(&[true], &AccentWeightMode::Custom(vec![-0.1]));
    assert!(err_weight.is_err());
    if let Err(err) = err_weight {
        assert!(err.to_string().contains("非负有限数"));
    }

    let err_vel = map_weight_to_velocity(0.5, 100, 80);
    assert_eq!(
        err_vel,
        Err(EuclidRhythmError::VelocityRangeInverted { min: 100, max: 80 })
    );

    let err_empty = export_midi_events(&[], 960, 1);
    assert_eq!(err_empty, Err(EuclidRhythmError::EmptyVoices));

    let bad_voice = EuclidVoiceSpec {
        voice_id: 1,
        pattern: EuclidPatternSpec {
            steps: 4,
            pulses: 2,
            rotation: 0,
        },
        accent_mode: AccentWeightMode::Uniform,
        channel: 16,
        pitch: 60,
        min_velocity: 60,
        max_velocity: 100,
        gate_ratio: 0.5,
        step_subdivision: 4,
        swing_ratio: 0.5,
    };
    let err_chan = export_midi_events(&[bad_voice], 960, 1);
    assert_eq!(
        err_chan,
        Err(EuclidRhythmError::InvalidChannel { channel: 16 })
    );
}

#[test]
fn swing_offset_and_retrigger_ordering() {
    let voice = EuclidVoiceSpec {
        voice_id: 7,
        pattern: EuclidPatternSpec {
            steps: 2,
            pulses: 2,
            rotation: 0,
        },
        accent_mode: AccentWeightMode::Uniform,
        channel: 0,
        pitch: 60,
        min_velocity: 90,
        max_velocity: 90,
        gate_ratio: 1.0,
        step_subdivision: 4,
        swing_ratio: 0.625,
    };
    let res = export_midi_events(&[voice], 960, 2);
    assert!(res.is_ok());
    if let Ok(exported) = res {
        let onsets: Vec<u64> = exported
            .events
            .iter()
            .filter_map(|e| match e.kind {
                MidiEventKind::NoteOn { .. } => Some(e.tick),
                MidiEventKind::NoteOff { .. } => None,
            })
            .collect();
        assert_eq!(onsets, vec![0, 300, 480, 780]);
        for pair in exported.events.windows(2) {
            if pair[0].tick == pair[1].tick {
                assert!(matches!(pair[0].kind, MidiEventKind::NoteOff { .. }));
                assert!(matches!(pair[1].kind, MidiEventKind::NoteOn { .. }));
            }
        }
    }
}
