use super::*;

#[test]
fn bjorklund_classic_patterns_match_canonical_forms() {
    let e_3_8 = EuclideanPattern::new(3, 8, 0).ok();
    assert!(e_3_8.is_some());
    if let Some(p) = e_3_8 {
        assert_eq!(p.to_bit_string(), "10010010");
        assert_eq!(p.hit_indices(), vec![0, 3, 6]);
        assert!(p.is_maximally_even());
    }

    let e_5_8 = EuclideanPattern::new(5, 8, 0).ok();
    assert!(e_5_8.is_some());
    if let Some(p) = e_5_8 {
        assert_eq!(p.to_bit_string(), "10110110");
        assert!(p.is_maximally_even());
    }

    let e_4_12 = EuclideanPattern::new(4, 12, 0).ok();
    assert!(e_4_12.is_some());
    if let Some(p) = e_4_12 {
        assert_eq!(p.to_bit_string(), "100100100100");
        assert_eq!(p.min_gap(), 3);
        assert_eq!(p.max_gap(), 3);
        assert!(p.is_maximally_even());
    }

    let e_5_16 = EuclideanPattern::new(5, 16, 0).ok();
    assert!(e_5_16.is_some());
    if let Some(p) = e_5_16 {
        assert_eq!(p.to_bit_string(), "1001001001001000");
        assert!(p.is_maximally_even());
    }
}

#[test]
fn bjorklund_boundary_and_error_cases() {
    assert_eq!(
        build_bjorklund_distribution(0, 0),
        Err(EuclideanError::InvalidSteps)
    );
    assert_eq!(
        build_bjorklund_distribution(9, 8),
        Err(EuclideanError::PulsesExceedSteps {
            pulses: 9,
            steps: 8
        })
    );
    assert_eq!(
        build_bjorklund_distribution(0, 4),
        Ok(vec![false, false, false, false])
    );
    assert_eq!(
        build_bjorklund_distribution(4, 4),
        Ok(vec![true, true, true, true])
    );
    let err_msg = format!(
        "{}",
        EuclideanError::PulsesExceedSteps {
            pulses: 5,
            steps: 4
        }
    );
    assert!(err_msg.contains("脉冲数"));
    assert!(err_msg.contains("步数"));
}

#[test]
fn circular_rotation_supports_positive_negative_and_overflow_offsets() {
    let base = EuclideanPattern::new(3, 8, 0).ok();
    assert!(base.is_some());
    if let Some(p) = base {
        let r1 = p.rotated(1).ok();
        assert!(r1.is_some());
        if let Some(p1) = r1 {
            assert_eq!(p1.to_bit_string(), "01001001");
            assert_eq!(p1.normalized_rotation(), 1);
        }

        let rm1 = p.rotated(-1).ok();
        assert!(rm1.is_some());
        if let Some(pm1) = rm1 {
            assert_eq!(pm1.to_bit_string(), "00100101");
            assert_eq!(pm1.normalized_rotation(), 7);
        }

        let r8 = p.rotated(8).ok();
        assert!(r8.is_some());
        if let Some(p8) = r8 {
            assert_eq!(p8.to_bit_string(), p.to_bit_string());
            assert_eq!(p8.normalized_rotation(), 0);
        }

        let rn15 = p.rotated(-15).ok();
        assert!(rn15.is_some());
        if let Some(pn15) = rn15 {
            assert_eq!(pn15.to_bit_string(), "01001001");
            assert_eq!(pn15.normalized_rotation(), 1);
        }
    }

    assert_eq!(
        apply_circular_rotation(&[], 1),
        Err(EuclideanError::EmptyPattern)
    );
}

#[test]
fn velocity_map_validation_and_accent_ghost_classification() {
    assert_eq!(
        VelocityMap::standard(128, 90, 45),
        Err(EuclideanError::InvalidVelocity { velocity: 128 })
    );
    assert_eq!(
        VelocityMap::standard(60, 50, 80),
        Err(EuclideanError::GhostVelocityTooHigh {
            ghost: 80,
            accent: 60
        })
    );
    assert_eq!(
        VelocityMap::new(110, 85, 45, 0, 2),
        Err(EuclideanError::InvalidAccentInterval)
    );

    let vm = VelocityMap::standard(112, 88, 42).ok();
    assert!(vm.is_some());
    if let Some(m) = vm {
        assert_eq!(m.classify_hit(0, 0), HitAccent::Accent);
        assert_eq!(m.velocity_for(HitAccent::Accent), 112);
        assert_eq!(m.classify_hit(3, 1), HitAccent::Ghost);
        assert_eq!(m.velocity_for(HitAccent::Ghost), 42);
        assert_eq!(m.classify_hit(6, 2), HitAccent::Regular);
        assert_eq!(m.velocity_for(HitAccent::Regular), 88);
    }
}

#[test]
fn polymetric_lcm_and_deterministic_midi_stream() {
    let kick_pat = EuclideanPattern::new(3, 8, 0).ok();
    let snare_pat = EuclideanPattern::new(2, 6, 1).ok();
    let hat_pat = EuclideanPattern::new(5, 12, 0).ok();
    let vm = VelocityMap::standard(110, 86, 48).ok();

    assert!(kick_pat.is_some() && snare_pat.is_some() && hat_pat.is_some() && vm.is_some());
    if let (Some(kp), Some(sp), Some(hp), Some(m)) = (kick_pat, snare_pat, hat_pat, vm) {
        let kick = EuclideanVoice::new(1, "底鼓".to_string(), 9, 36, kp, m.clone(), 120).ok();
        let snare = EuclideanVoice::new(2, "军鼓".to_string(), 9, 38, sp, m.clone(), 90).ok();
        let hat = EuclideanVoice::new(3, "踩镲".to_string(), 9, 42, hp, m, 60).ok();
        assert!(kick.is_some() && snare.is_some() && hat.is_some());

        if let (Some(v1), Some(v2), Some(v3)) = (kick, snare, hat) {
            let cfg = PolymetricConfig::new(120, 2, vec![v3, v1, v2]).ok();
            assert!(cfg.is_some());
            if let Some(c) = cfg {
                assert_eq!(c.lcm_cycle_steps(), Ok(24));
                assert_eq!(c.total_steps(), Ok(48));
                assert_eq!(c.total_ticks(), Ok(5760));

                let events_a = c.build_events().ok();
                let events_b = c.build_events().ok();
                assert!(events_a.is_some() && events_b.is_some());
                assert_eq!(events_a, events_b);

                if let Some(ev) = events_a {
                    assert_eq!(validate_euclidean_stream(&ev), Ok(()));
                    let summary = c.summarize().ok();
                    assert!(summary.is_some());
                    if let Some(s) = summary {
                        assert_eq!(s.lcm_steps, 24);
                        assert_eq!(s.total_steps, 48);
                        assert_eq!(s.total_events, ev.len());
                        assert_eq!(s.events_per_voice.get(&1), Some(&18));
                        assert_eq!(s.events_per_voice.get(&2), Some(&16));
                        assert_eq!(s.events_per_voice.get(&3), Some(&20));
                        assert!(s.density_ratio > 0.0 && s.density_ratio <= 1.0);
                    }
                }
            }
        }
    }
}

#[test]
fn polymetric_rejects_duplicate_voices_and_bad_params() {
    let pat = EuclideanPattern::new(3, 8, 0).ok();
    let vm = VelocityMap::standard(100, 80, 40).ok();
    assert!(pat.is_some() && vm.is_some());
    if let (Some(p), Some(m)) = (pat, vm) {
        assert_eq!(
            EuclideanVoice::new(1, "A".to_string(), 16, 36, p.clone(), m.clone(), 120),
            Err(EuclideanError::InvalidChannel { channel: 16 })
        );
        assert_eq!(
            EuclideanVoice::new(1, "A".to_string(), 0, 128, p.clone(), m.clone(), 120),
            Err(EuclideanError::InvalidMidiNote { note: 128 })
        );
        assert_eq!(
            EuclideanVoice::new(1, "A".to_string(), 0, 36, p.clone(), m.clone(), 0),
            Err(EuclideanError::InvalidGateTicks)
        );
        let v1 = EuclideanVoice::new(7, "A".to_string(), 0, 36, p.clone(), m.clone(), 120).ok();
        let v2 = EuclideanVoice::new(7, "B".to_string(), 0, 38, p, m, 120).ok();
        assert!(v1.is_some() && v2.is_some());
        if let (Some(a), Some(b)) = (v1, v2) {
            assert_eq!(
                PolymetricConfig::new(120, 1, vec![a, b]),
                Err(EuclideanError::DuplicateVoiceId { voice_id: 7 })
            );
        }
    }
    assert_eq!(
        PolymetricConfig::new(0, 1, vec![]),
        Err(EuclideanError::InvalidTicksPerStep)
    );
    assert_eq!(
        PolymetricConfig::new(120, 0, vec![]),
        Err(EuclideanError::InvalidCycleRepeats)
    );
    assert_eq!(
        PolymetricConfig::new(120, 1, vec![]),
        Err(EuclideanError::EmptyVoices)
    );
}

#[test]
fn gcd_lcm_math_and_overflow_safety() {
    assert_eq!(gcd_usize(12, 8), 4);
    assert_eq!(gcd_usize(7, 13), 1);
    assert_eq!(lcm_usize(8, 6), Ok(24));
    assert_eq!(lcm_usize(5, 7), Ok(35));
    assert_eq!(lcm_usize(0, 5), Err(EuclideanError::InvalidSteps));
    assert_eq!(
        lcm_usize(usize::MAX, usize::MAX - 1),
        Err(EuclideanError::CycleOverflow)
    );
}
