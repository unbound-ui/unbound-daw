use super::*;

fn make_stereo_sine_block(
    sample_rate: u32,
    frames: usize,
    freq_l: f64,
    freq_r: f64,
    amp: f64,
) -> StereoBlock {
    let mut out = Vec::with_capacity(frames);
    let fs = sample_rate as f64;
    for n in 0..frames {
        let t = n as f64 / fs;
        out.push(StereoSample {
            left: (2.0 * PI * freq_l * t).sin() * amp,
            right: (2.0 * PI * freq_r * t).sin() * amp,
        });
    }
    StereoBlock {
        sample_rate,
        frames: out,
    }
}

fn make_diffuse_block(sample_rate: u32, frames: usize, seed: u64, amp: f64) -> StereoBlock {
    let mut s = seed;
    let mut out = Vec::with_capacity(frames);
    for _ in 0..frames {
        s = deterministic_rand_u64(s);
        let l = (((s as f64) / (u64::MAX as f64)) * 2.0 - 1.0) * amp;
        s = deterministic_rand_u64(s);
        let r = (((s as f64) / (u64::MAX as f64)) * 2.0 - 1.0) * amp;
        out.push(StereoSample { left: l, right: r });
    }
    StereoBlock {
        sample_rate,
        frames: out,
    }
}

#[test]
fn all_layouts_symmetry_and_channel_counts() {
    for layout in HeightLayout::all_layouts() {
        let map = compute_layout_coords(layout);
        assert!(verify_layout_symmetry(&map).is_ok());
        assert_eq!(map.height_speakers().len(), layout.height_channel_count());
        assert_eq!(map.bed_speakers().len(), layout.bed_channel_count());
        assert_eq!(map.height_ids().len(), layout.height_channel_count());
        assert!(!layout.name().is_empty());
        for spk in &map.speakers {
            let (x, y, z) = spk.unit_vector();
            let norm = (x * x + y * y + z * z).sqrt();
            assert!((norm - 1.0).abs() < 1e-9);
            assert!(!spk.layer.label_zh().is_empty());
            assert!(spk.layer.nominal_elevation_deg() >= 0.0);
        }
    }
    assert!(HeightLayout::Auro3d101.has_top_center());
    assert!(!HeightLayout::Atmos714.has_top_center());
}

#[test]
fn speaker_lookup_and_asymmetry_errors() {
    let map = compute_layout_coords(HeightLayout::Atmos714);
    assert!(map.find_speaker("Tfl").is_ok());
    let missing = map.find_speaker("NO_SUCH");
    assert!(matches!(missing, Err(UpmixError::SpeakerNotFound { .. })));

    let mut bad = map.clone();
    bad.speakers.push(bad.speakers[0].clone());
    assert!(matches!(
        verify_layout_symmetry(&bad),
        Err(UpmixError::DuplicateSpeakerId { .. })
    ));

    let mut asym = compute_layout_coords(HeightLayout::Atmos512);
    if let Some(last) = asym.speakers.last_mut() {
        last.elevation_deg = 22.0;
    }
    assert!(matches!(
        verify_layout_symmetry(&asym),
        Err(UpmixError::AsymmetricLayout { .. })
    ));
}

#[test]
fn all_presets_validate_and_export_reports() {
    for preset in UpmixPreset::all_presets() {
        for layout in [
            HeightLayout::Atmos512,
            HeightLayout::Atmos714,
            HeightLayout::Auro3d101,
        ] {
            let spec = build_preset_spec(preset, layout, 48_000);
            assert!(validate_spec(&spec).is_ok());
            let summary = build_plan_summary(&spec);
            assert!(summary.is_ok());
            if let Ok(s) = summary {
                assert_eq!(s.height_channels, layout.height_channel_count());
                assert_eq!(s.band_count, 4);
                assert!(s.total_latency_ms > 0.0);
                assert_ne!(s.fingerprint, 0);
            }
            let report = export_spec_report(&spec);
            assert!(report.is_ok());
            if let Ok(text) = report {
                assert!(text.contains("预设："));
                assert!(text.contains("规范指纹："));
            }
        }
    }
}

#[test]
fn spec_validation_rejects_invalid_inputs() {
    let base = build_preset_spec(UpmixPreset::NaturalHall, HeightLayout::Atmos714, 48_000);

    let mut s = base.clone();
    s.sample_rate = 4_000;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidSampleRate { .. })
    ));

    let mut s = base.clone();
    s.crossover.split_hz = vec![900.0, 220.0, 3_600.0];
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::NonMonotonicCrossover { .. })
    ));

    let mut s = base.clone();
    s.crossover.split_hz[0] = 20.0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::CrossoverOutOfRange { .. })
    ));

    let mut s = base.clone();
    s.allpass_stages = 0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidAllPassStageCount { .. })
    ));

    let mut s = base.clone();
    s.velvet_taps = 2;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidVelvetTapCount { .. })
    ));

    let mut s = base.clone();
    s.delay_spread.base_delay_ms = 200.0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidDelaySpread { .. })
    ));

    let mut s = base.clone();
    s.bands[0].elevation_deg = 105.0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidElevationAngle { .. })
    ));

    let mut s = base.clone();
    s.bands[0].gain_db = 40.0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidGainDb { .. })
    ));

    let mut s = base.clone();
    s.coherence_gate.diffuse_threshold = 1.5;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidCoherenceThreshold { .. })
    ));

    let mut s = base.clone();
    s.coherence_gate.smoothing_coeff = 1.0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidSmoothingCoeff { .. })
    ));

    let mut s = base.clone();
    s.energy_policy.max_height_energy_ratio = 0.0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidEnergyBudget { .. })
    ));

    let mut s = base.clone();
    s.headroom.ceiling_db = 2.0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidHeadroomCeiling { .. })
    ));

    let mut s = base.clone();
    s.block_size = 0;
    assert!(matches!(
        validate_spec(&s),
        Err(UpmixError::InvalidBlockSize { .. })
    ));
}

#[test]
fn error_metadata_and_chinese_display() {
    let errors = vec![
        UpmixError::InvalidSampleRate { rate: 1000 },
        UpmixError::InvalidBandCount { count: 1 },
        UpmixError::NonMonotonicCrossover {
            index: 1,
            prev_hz: 1000.0,
            curr_hz: 500.0,
        },
        UpmixError::CrossoverOutOfRange {
            hz: 30.0,
            nyquist_hz: 22800.0,
        },
        UpmixError::InvalidAllPassStageCount { count: 0 },
        UpmixError::InvalidAllPassCoeff {
            stage: 0,
            coeff: 1.2,
        },
        UpmixError::InvalidVelvetTapCount { count: 1 },
        UpmixError::InvalidDelaySpread { delay_ms: -1.0 },
        UpmixError::InvalidElevationAngle { angle_deg: 99.0 },
        UpmixError::InvalidAzimuthAngle {
            angle_deg: f64::NAN,
        },
        UpmixError::InvalidEnergyBudget { total_ratio: 1.5 },
        UpmixError::InvalidHeadroomCeiling { ceiling_db: 1.0 },
        UpmixError::InvalidCoherenceThreshold { value: 2.0 },
        UpmixError::InvalidGainDb { gain_db: 30.0 },
        UpmixError::EmptyInputBlock,
        UpmixError::SpeakerNotFound {
            id: "X".to_string(),
        },
        UpmixError::DuplicateSpeakerId {
            id: "Tfl".to_string(),
        },
        UpmixError::AsymmetricLayout {
            detail: "测试不对称".to_string(),
        },
        UpmixError::NonFiniteSignal { frame_index: 3 },
        UpmixError::DelayLineOverflow {
            requested: 20,
            capacity: 8,
        },
        UpmixError::EnergyConservationViolation {
            input_energy: 1.0,
            output_energy: 2.0,
        },
        UpmixError::CorrelationExceeded {
            pair: "Tfl:Tfr".to_string(),
            corr: 0.9,
            limit: 0.35,
        },
        UpmixError::InvalidSmoothingCoeff { coeff: 1.0 },
        UpmixError::InvalidBlockSize { frames: 0 },
    ];

    for err in &errors {
        assert!(err.code().starts_with('E'));
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| c as u32 >= 0x4e00));
        assert!(!err.severity().label_zh().is_empty());
    }
    assert!(
        UpmixError::CorrelationExceeded {
            pair: "A:B".to_string(),
            corr: 0.8,
            limit: 0.3,
        }
        .is_recoverable()
    );
    assert!(!UpmixError::InvalidSampleRate { rate: 1 }.is_recoverable());
}

#[test]
fn mid_side_and_coherence_gate_behavior() {
    let mono = vec![
        StereoSample {
            left: 0.5,
            right: 0.5,
        };
        256
    ];
    let mono_metrics = compute_block_coherence(&mono);
    assert!(mono_metrics.is_ok());
    if let Ok(m) = mono_metrics {
        assert!((m.correlation - 1.0).abs() < 1e-6);
        assert!(m.side_energy < 1e-12);
        assert!(m.diffuse_ratio < 0.05);
    }

    let anti = vec![
        StereoSample {
            left: 0.5,
            right: -0.5,
        };
        256
    ];
    let anti_metrics = compute_block_coherence(&anti);
    assert!(anti_metrics.is_ok());
    if let Ok(m) = anti_metrics {
        assert!((m.correlation + 1.0).abs() < 1e-6);
        assert!(m.mid_energy < 1e-12);
        assert!(m.diffuse_ratio >= 0.59);
    }

    let gate = CoherenceGateSpec {
        diffuse_threshold: 0.3,
        transient_suppression: 0.6,
        smoothing_coeff: 0.9,
        protect_center_vocal: true,
    };
    let low_g = apply_coherence_gate(0.1, &gate, 2.0);
    let high_g = apply_coherence_gate(0.85, &gate, 2.0);
    assert!(high_g > low_g);
    let peak_g = apply_coherence_gate(0.85, &gate, 12.0);
    assert!(peak_g < high_g);
}

#[test]
fn splitter_and_decorrelator_stability() {
    let mut splitter = LinkwitzRileySplitter::new(&[220.0, 900.0, 3_600.0], 48_000);
    assert_eq!(splitter.band_count(), 4);
    let parts = splitter.process(StereoSample {
        left: 0.5,
        right: -0.25,
    });
    assert_eq!(parts.len(), 4);
    splitter.reset();

    let mut dl = PrimeDelayLine::new(8);
    assert_eq!(dl.capacity(), 8);
    assert!(dl.read(12).is_err());
    dl.write(0.75);
    assert!(dl.read(1).is_ok());
    dl.reset();

    assert!(AllPassCell::new(0, 17, 0.99).is_err());
    let ap_res = AllPassCell::new(0, 17, 0.6);
    assert!(ap_res.is_ok());
    if let Ok(mut ap) = ap_res {
        let y = ap.process(1.0);
        assert!(y.is_finite());
        assert_eq!(ap.delay_samples(), 17);
        ap.reset();
    }

    let v_res = VelvetTapBank::new(16, 256, 42);
    assert!(v_res.is_ok());
    if let Ok(mut vb) = v_res {
        assert_eq!(vb.tap_count(), 16);
        let y = vb.process(0.8);
        assert!(y.is_finite());
        vb.reset();
    }
}

#[test]
fn elevation_curves_and_panning_conservation() {
    for curve in [
        ElevationCurve::Linear,
        ElevationCurve::ConstantPowerSine,
        ElevationCurve::SmoothStep,
        ElevationCurve::ExponentialLift,
    ] {
        assert!(!curve.label_zh().is_empty());
        let low = compute_elevation_weights(0.0, curve);
        let mid = compute_elevation_weights(45.0, curve);
        let high = compute_elevation_weights(90.0, curve);
        assert!(low.is_ok() && mid.is_ok() && high.is_ok());
        if let (Ok(l), Ok(m), Ok(h)) = (low, mid, high) {
            assert!((l.bed_gain - 1.0).abs() < 1e-9);
            assert!(l.height_gain.abs() < 1e-9);
            assert!(h.bed_gain.abs() < 1e-9);
            assert!((h.height_gain - 1.0).abs() < 1e-9);
            let power = m.bed_gain * m.bed_gain + m.height_gain * m.height_gain;
            assert!((power - 1.0).abs() < 1e-9);
        }
    }

    let (bl, bh) = compute_vbap_vertical_gain(22.5, 0.0, 45.0);
    assert!((bl * bl + bh * bh - 1.0).abs() < 1e-9);

    let map = compute_layout_coords(HeightLayout::Atmos916);
    let gains = allocate_height_speaker_gains(&map, 45.0, 0.5, 45.0);
    let sum_sq: f64 = gains.values().map(|g| g * g).sum();
    assert!((sum_sq - 1.0).abs() < 1e-9);
}

#[test]
fn engine_end_to_end_diffuse_upmix_and_determinism() {
    let spec = build_preset_spec(UpmixPreset::NaturalHall, HeightLayout::Atmos714, 48_000);
    let e1_res = HeightUpmixEngine::new(spec.clone());
    let e2_res = HeightUpmixEngine::new(spec.clone());
    assert!(e1_res.is_ok() && e2_res.is_ok());
    if let (Ok(mut e1), Ok(mut e2)) = (e1_res, e2_res) {
        let block = make_diffuse_block(48_000, 1024, 0x1234_5678_abcd_ef01, 0.35);
        let out1 = e1.process_block(&block);
        let out2 = e2.process_block(&block);
        assert!(out1.is_ok() && out2.is_ok());
        if let (Ok(o1), Ok(o2)) = (out1, out2) {
            assert_eq!(o1.frames.len(), 1024);
            assert_eq!(o1.metrics.speaker_snapshots.len(), 4);
            assert_eq!(o1.metrics.band_snapshots.len(), 4);
            assert!(o1.metrics.height_energy > 0.0);
            assert!(
                o1.metrics.height_energy_ratio <= spec.energy_policy.max_height_energy_ratio + 0.05
            );
            assert!((o1.metrics.height_energy - o2.metrics.height_energy).abs() < 1e-12);
            assert!(o1.metrics.mono_folddown_loss_db < 6.0);
            assert!(!o1.metrics.pair_correlations.is_empty());
        }
        e1.reset();
        assert_eq!(e1.channel_map().layout, HeightLayout::Atmos714);
        assert_eq!(e1.spec().sample_rate, 48_000);
    }
}

#[test]
fn engine_handles_all_topologies_and_rejects_bad_block() {
    for preset in [
        UpmixPreset::IntimateVocal,
        UpmixPreset::ElectronicImmersion,
        UpmixPreset::CinemaWide,
        UpmixPreset::BroadcastSafe,
    ] {
        let spec = build_preset_spec(preset, HeightLayout::Atmos514, 48_000);
        let eng_res = HeightUpmixEngine::new(spec);
        assert!(eng_res.is_ok());
        if let Ok(mut eng) = eng_res {
            let sine = make_stereo_sine_block(48_000, 512, 440.0, 554.37, 0.3);
            let out = eng.process_block(&sine);
            assert!(out.is_ok());
            if let Ok(o) = out {
                assert!(o.metrics.input_energy > 0.0);
                assert!(o.metrics.bed_energy > 0.0);
            }

            let empty = StereoBlock {
                sample_rate: 48_000,
                frames: Vec::new(),
            };
            assert!(matches!(
                eng.process_block(&empty),
                Err(UpmixError::EmptyInputBlock)
            ));

            let bad_sig = StereoBlock {
                sample_rate: 48_000,
                frames: vec![StereoSample {
                    left: f64::NAN,
                    right: 0.0,
                }],
            };
            assert!(matches!(
                eng.process_block(&bad_sig),
                Err(UpmixError::NonFiniteSignal { frame_index: 0 })
            ));
        }
    }
}

#[test]
fn decorrelator_bank_and_diff_specs() {
    let spec_a = build_preset_spec(UpmixPreset::NaturalHall, HeightLayout::Atmos514, 48_000);
    let spec_b = build_preset_spec(UpmixPreset::CinemaWide, HeightLayout::Atmos916, 96_000);
    let diffs = diff_specs(&spec_a, &spec_b);
    assert!(diffs.len() >= 5);
    assert_ne!(
        compute_spec_fingerprint(&spec_a),
        compute_spec_fingerprint(&spec_b)
    );

    let bank_res = build_decorrelator_bank(&spec_a);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        assert!(bank.group_delay_ms("Tfl").is_ok());
        assert!(bank.group_delay_ms("UNKNOWN").is_err());
        assert!(bank.process_for("Tfl", 0.5, 0.8).is_ok());
        assert!(bank.process_for("UNKNOWN", 0.5, 0.8).is_err());
        bank.reset();
    }
}

#[test]
fn math_helpers_and_headroom_protection() {
    assert_eq!(clamp_f64(-5.0, 0.0, 1.0), 0.0);
    assert_eq!(clamp_f64(5.0, 0.0, 1.0), 1.0);
    assert!((lerp_f64(10.0, 20.0, 0.25) - 12.5).abs() < 1e-9);
    assert!((db_to_lin(0.0) - 1.0).abs() < 1e-9);
    assert!((lin_to_db(1.0)).abs() < 1e-9);
    assert_eq!(safe_div(10.0, 0.0), 0.0);
    assert!((wrap_angle_deg(270.0) + 90.0).abs() < 1e-9);
    assert!((wrap_angle_deg(-270.0) - 90.0).abs() < 1e-9);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(rms_energy(&[]), 0.0);
    assert!((peak_abs(&[-0.5, 0.9, -0.2]) - 0.9).abs() < 1e-9);
    assert!((angular_distance_deg(0.0, 0.0, 0.0, 90.0) - 90.0).abs() < 1e-9);

    let hr = HeadroomSpec {
        ceiling_db: -1.0,
        lookahead_ms: 2.0,
        soft_knee_db: 3.0,
    };
    let clamped = apply_headroom_protection(10.0, &hr);
    assert!(clamped <= db_to_lin(hr.ceiling_db) + 1e-9);
    assert_eq!(apply_headroom_protection(0.0, &hr), 0.0);

    let mut heights = BTreeMap::new();
    heights.insert("Tfl".to_string(), 0.8);
    heights.insert("Tfr".to_string(), 0.8);
    let (_bl, _br, scale) = enforce_energy_conservation(0.8, 0.8, &mut heights, 1.0, 0.01);
    assert!(scale < 1.0);

    assert_eq!(measure_mono_folddown_loss_db(&[], &[], &[]), 0.0);
    assert_eq!(StereoSample::zero().energy(), 0.0);
    assert!(measure_interchannel_correlation(&[], &[]).is_err());
    assert!(measure_interchannel_correlation(&[f64::NAN], &[0.1]).is_err());
}
