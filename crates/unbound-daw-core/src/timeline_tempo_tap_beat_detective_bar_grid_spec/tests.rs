use super::*;

fn make_pulse_signal(sample_rate: u32, bpm: f64, beats: usize, amp: f32) -> Vec<f32> {
    let beat_samples = ((60.0 / bpm) * f64::from(sample_rate)).round() as usize;
    let total = beat_samples * beats + beat_samples / 2;
    let mut samples = vec![0.0_f32; total];
    for b in 0..beats {
        let start = b * beat_samples + 400;
        let strength = if b % 4 == 0 { amp } else { amp * 0.72 };
        for i in 0..160 {
            let idx = start + i;
            if idx < samples.len() {
                let env = (1.0 - i as f32 / 160.0).powi(2);
                let phase = (i as f32) * 0.9;
                samples[idx] = strength * env * phase.sin();
            }
        }
    }
    samples
}

fn make_transient(id: u64, sample_pos: u64, amp: f64, strength: BeatStrength) -> DetectedTransient {
    DetectedTransient {
        id,
        sample_pos,
        peak_amplitude: amp,
        energy_db: linear_to_db(amp),
        slope: 0.25,
        confidence: BeatConfidence::clamped(0.9),
        strength,
        accepted: true,
    }
}

fn make_anchor(id: u64, sample_pos: u64, tick_pos: i64, bar: u32, beat: u16) -> GridAnchor {
    GridAnchor {
        id: AnchorId(id),
        sample_pos,
        tick_pos,
        bar_index: bar,
        beat_in_bar: beat,
        locked: false,
        label: format!("M{bar}.{beat}"),
    }
}

#[test]
fn sample_pos_and_tick_arithmetic() {
    let p = SamplePos(48_000);
    assert_eq!(p.as_u64(), 48_000);
    assert_eq!(p.checked_add(1_000).ok(), Some(SamplePos(49_000)));
    assert_eq!(p.checked_sub(8_000).ok(), Some(SamplePos(40_000)));
    assert!(SamplePos(10).checked_sub(20).is_err());
    assert!(SamplePos(u64::MAX).checked_add(1).is_err());

    let ms = p.to_ms(48_000).unwrap_or(0.0);
    assert!((ms - 1000.0).abs() < 1e-6);
    assert_eq!(
        SamplePos::from_ms(500.0, 48_000).ok(),
        Some(SamplePos(24_000))
    );
    assert!(SamplePos::from_ms(-5.0, 48_000).is_err());
    assert!(SamplePos(0).to_ms(100).is_err());

    let t = MusicalTick(960);
    assert_eq!(t.checked_add(240).ok(), Some(MusicalTick(1200)));
    assert_eq!(t.checked_sub(960).ok(), Some(MusicalTick(0)));
    assert!(MusicalTick(i64::MAX).checked_add(1).is_err());
    assert!(MusicalTick(i64::MIN).checked_sub(1).is_err());
}

#[test]
fn anchor_id_and_confidence_validation() {
    assert!(AnchorId::new(0).is_err());
    assert_eq!(AnchorId::new(42).ok(), Some(AnchorId(42)));
    assert_eq!(AnchorId(42).as_u64(), 42);

    assert!(BeatConfidence::new(-0.01).is_err());
    assert!(BeatConfidence::new(1.01).is_err());
    assert!(BeatConfidence::new(f64::NAN).is_err());
    let c = BeatConfidence::clamped(1.5);
    assert!((c.as_f64() - 1.0).abs() < 1e-9);
    assert!(c.meets(0.8));
    assert!(!BeatConfidence::clamped(f64::NAN).meets(0.1));
}

#[test]
fn time_signature_rules_and_strengths() {
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(TimeSignature::new(65, 4).is_err());

    let ts44 = TimeSignature::new(4, 4).unwrap_or_default();
    assert!(!ts44.is_compound());
    assert_eq!(ts44.beats_per_bar(), 4);
    assert_eq!(ts44.ticks_per_beat(960).ok(), Some(960));
    assert_eq!(ts44.ticks_per_bar(960).ok(), Some(3840));
    assert_eq!(ts44.beat_strength_for_index(0), BeatStrength::Downbeat);
    assert_eq!(ts44.beat_strength_for_index(2), BeatStrength::StrongBeat);
    assert_eq!(ts44.beat_strength_for_index(1), BeatStrength::WeakBeat);

    let ts68 = TimeSignature::new(6, 8).unwrap_or_default();
    assert!(ts68.is_compound());
    assert_eq!(ts68.grouping_count(), 2);
    assert_eq!(ts68.ticks_per_beat(960).ok(), Some(480));
    assert_eq!(ts68.ticks_per_bar(960).ok(), Some(2880));
    assert_eq!(ts68.beat_strength_for_index(3), BeatStrength::StrongBeat);
}

#[test]
fn tempo_bpm_conversions_and_octave_folding() {
    assert!(TempoBpm::new(19.9).is_err());
    assert!(TempoBpm::new(400.1).is_err());
    assert!(TempoBpm::new(f64::INFINITY).is_err());

    let bpm = TempoBpm::new(120.0).unwrap_or_default();
    assert!((bpm.seconds_per_beat() - 0.5).abs() < 1e-9);
    assert!((bpm.ms_per_beat() - 500.0).abs() < 1e-9);
    assert!((bpm.samples_per_beat(48_000).unwrap_or(0.0) - 24_000.0).abs() < 1e-6);
    assert!((bpm.samples_per_tick(48_000, 960).unwrap_or(0.0) - 25.0).abs() < 1e-6);

    let from_ms = TempoBpm::from_interval_ms(500.0).unwrap_or_default();
    assert!((from_ms.as_f64() - 120.0).abs() < 1e-6);
    let from_smp = TempoBpm::from_interval_samples(24_000.0, 48_000).unwrap_or_default();
    assert!((from_smp.as_f64() - 120.0).abs() < 1e-6);

    let half = TempoBpm::new(60.0).unwrap_or_default();
    let (folded, did_fold) = half.fold_to_octave_center(120.0).unwrap_or_default();
    assert!(did_fold);
    assert!((folded.as_f64() - 120.0).abs() < 1e-6);

    let dbl = TempoBpm::new(240.0).unwrap_or_default();
    let (folded2, did_fold2) = dbl.fold_to_octave_center(120.0).unwrap_or_default();
    assert!(did_fold2);
    assert!((folded2.as_f64() - 120.0).abs() < 1e-6);
}

#[test]
fn subdivision_and_swing_application() {
    assert_eq!(BeatSubdivision::Quarter.ticks(960).ok(), Some(960));
    assert_eq!(BeatSubdivision::Eighth.ticks(960).ok(), Some(480));
    assert_eq!(BeatSubdivision::Sixteenth.ticks(960).ok(), Some(240));
    assert_eq!(BeatSubdivision::TripletEighth.ticks(960).ok(), Some(320));
    assert!(BeatSubdivision::TripletEighth.is_triplet());
    assert!(!BeatSubdivision::Sixteenth.is_triplet());

    assert!(SwingSpec::new(0.49, BeatSubdivision::Sixteenth).is_err());
    assert!(SwingSpec::new(0.76, BeatSubdivision::Sixteenth).is_err());
    assert!(SwingSpec::new(0.60, BeatSubdivision::Quarter).is_err());

    let sw = SwingSpec::new(0.625, BeatSubdivision::Sixteenth)
        .unwrap_or(SwingSpec::straight(BeatSubdivision::Sixteenth));
    assert_eq!(sw.apply_to_tick(0, 960).ok(), Some(0));
    assert_eq!(sw.apply_to_tick(240, 960).ok(), Some(300));
    assert_eq!(sw.apply_to_tick(480, 960).ok(), Some(480));
}

#[test]
fn detective_config_validation_and_threshold() {
    let mut cfg = DetectiveConfig::default();
    assert!(cfg.validate().is_ok());
    let t_mid = cfg.effective_threshold_db();

    cfg.sensitivity = 0.95;
    assert!(cfg.effective_threshold_db() < t_mid);

    cfg.sensitivity = 1.2;
    assert!(cfg.validate().is_err());

    cfg.sensitivity = 0.6;
    cfg.sub_beat_merge_ms = cfg.min_spacing_ms;
    assert!(cfg.validate().is_err());

    cfg.sub_beat_merge_ms = 20.0;
    cfg.rms_window_frames = 0;
    assert!(cfg.validate().is_err());
}

#[test]
fn beat_detective_detects_periodic_pulses() {
    let cfg = DetectiveConfig {
        sample_rate: 48_000,
        sensitivity: 0.75,
        trigger_threshold_db: -22.0,
        hysteresis_db: 6.0,
        min_spacing_ms: 180.0,
        sub_beat_merge_ms: 40.0,
        rms_window_frames: 48,
        peak_lookahead_frames: 48,
        ..DetectiveConfig::default()
    };
    let analyzer = match BeatDetectiveAnalyzer::new(cfg) {
        Ok(a) => a,
        Err(_) => return,
    };
    let empty: [f32; 0] = [];
    assert!(matches!(
        analyzer.analyze_samples(&empty),
        Err(BeatGridError::EmptySignal)
    ));

    let sig = make_pulse_signal(48_000, 120.0, 8, 0.9);
    let hits = analyzer.analyze_samples(&sig).unwrap_or_default();
    assert!(hits.len() >= 6);
    assert!(hits.iter().any(|h| h.strength == BeatStrength::Downbeat));

    let strong = BeatDetectiveAnalyzer::filter_transients(&hits, TransientFilterMode::StrongOnly);
    assert!(!strong.is_empty());
    assert!(strong.len() <= hits.len());
}

#[test]
fn beat_detective_prune_ghosts() {
    let mut hits = vec![
        make_transient(1, 0, 0.95, BeatStrength::Downbeat),
        make_transient(2, 12_000, 0.12, BeatStrength::Ghost),
        make_transient(3, 24_000, 0.65, BeatStrength::StrongBeat),
    ];
    hits[2].confidence = BeatConfidence::clamped(0.2);
    let pruned = BeatDetectiveAnalyzer::prune_ghosts(&mut hits, 0.5);
    assert_eq!(pruned, 2);
    let accepted =
        BeatDetectiveAnalyzer::filter_transients(&hits, TransientFilterMode::AcceptedOnly);
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0].id, 1);
}

#[test]
fn tap_tempo_estimator_steady_and_outlier_rejection() {
    let cfg = TapTempoConfig {
        min_taps: 3,
        max_taps: 12,
        reset_timeout_ms: 2_000.0,
        outlier_mad_factor: 2.5,
        ema_alpha: 0.4,
        ..TapTempoConfig::default()
    };
    let mut est = match TapTempoEstimator::new(cfg.clone()) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(est.estimate().is_err());
    assert_eq!(est.record_tap(0.0).ok(), Some(None));
    assert_eq!(est.record_tap(500.0).ok(), Some(None));
    let third = est.record_tap(1000.0).ok().flatten();
    assert!(third.is_some());
    if let Some(res) = third {
        assert!((res.bpm.as_f64() - 120.0).abs() < 0.5);
        assert!(res.stability_score > 0.95);
    }

    let ts = [0.0, 500.0, 1000.0, 1500.0, 2900.0, 3400.0, 3900.0];
    let robust = TapTempoEstimator::estimate_from_timestamps(&ts, &cfg);
    assert!(robust.is_ok());
    if let Ok(r) = robust {
        assert!(r.outlier_count >= 1);
        assert!((r.bpm.as_f64() - 120.0).abs() < 1.0);
    }

    assert!(est.record_tap(900.0).is_err());
    assert!(est.record_tap(5000.0).ok() == Some(None));
    assert_eq!(est.history().len(), 1);
}

#[test]
fn tap_tempo_sample_input_and_octave_lock() {
    let cfg = TapTempoConfig {
        min_taps: 3,
        octave_lock_bpm: Some(120.0),
        ..TapTempoConfig::default()
    };
    let mut est = match TapTempoEstimator::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let _ = est.record_tap_sample(0, 48_000);
    let _ = est.record_tap_sample(48_000, 48_000);
    let res = est.record_tap_sample(96_000, 48_000).ok().flatten();
    assert!(res.is_some());
    if let Some(r) = res {
        assert!(r.octave_folded);
        assert!((r.bpm.as_f64() - 120.0).abs() < 0.5);
    }
    assert!(est.smoothed_bpm().is_some());
}

#[test]
fn infer_tempo_and_downbeat_from_transients() {
    let mut hits = Vec::new();
    for i in 0..16_u64 {
        let strength = if i % 4 == 0 {
            BeatStrength::Downbeat
        } else {
            BeatStrength::WeakBeat
        };
        let amp = if i % 4 == 0 { 0.95 } else { 0.55 };
        hits.push(make_transient(i + 1, i * 24_000, amp, strength));
    }
    let cfg = AutoTempoInferenceConfig::default();
    let inferred = infer_tempo_from_transients(&hits, 48_000, &cfg);
    assert!(inferred.is_ok());
    if let Ok((bpm, bins, conf)) = inferred {
        assert!((bpm.as_f64() - 120.0).abs() <= 2.0);
        assert!(!bins.is_empty());
        assert!(conf.as_f64() > 0.15);
    }

    let downbeat = detect_downbeat_offset(&hits, 24_000.0, 4);
    assert_eq!(downbeat.ok().map(|x| x.0), Some(0));
}

#[test]
fn group_beats_into_bars_computes_local_bpm() {
    let mut markers = Vec::new();
    for i in 0..8_u64 {
        markers.push(BeatMarker {
            id: i + 1,
            sample_pos: i * 24_000,
            bar_index: (i / 4) as u32 + 1,
            beat_in_bar: (i % 4) as u16 + 1,
            subdivision_index: 0,
            strength: if i % 4 == 0 {
                BeatStrength::Downbeat
            } else {
                BeatStrength::WeakBeat
            },
            confidence: BeatConfidence::clamped(0.9),
            locked: false,
            manual: false,
        });
    }
    let bars = group_beats_into_bars(&markers, TimeSignature::common_time(), 48_000, 1);
    assert!(bars.is_ok());
    if let Ok(list) = bars {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].bar_index, 1);
        assert!((list[0].estimated_bpm.as_f64() - 120.0).abs() < 0.1);
        assert_eq!(list[1].beat_count, 4);
    }
}

#[test]
fn bar_grid_map_anchor_crud_and_monotonic_guards() {
    let policy = RemapPolicy::default();
    let mut grid = match BarGridMap::new(policy, TempoBpm::default(), TimeSignature::common_time())
    {
        Ok(g) => g,
        Err(_) => return,
    };
    assert!(grid.add_anchor(make_anchor(0, 100, 100, 1, 1)).is_err());
    assert!(grid.add_anchor(make_anchor(1, 24_000, 960, 1, 2)).is_ok());
    assert!(grid.add_anchor(make_anchor(1, 48_000, 1920, 1, 3)).is_err());
    assert!(grid.add_anchor(make_anchor(2, 12_000, 1920, 1, 3)).is_err());
    assert!(grid.add_anchor(make_anchor(2, 48_000, 1920, 1, 3)).is_ok());

    assert!(grid.lock_anchor(AnchorId(1), true).is_ok());
    assert!(grid.remove_anchor(AnchorId(1)).is_err());
    assert!(grid.move_anchor_sample(AnchorId(1), 25_000).is_err());
    assert!(grid.move_anchor_sample(AnchorId(2), 50_000).is_ok());
    assert!(grid.remove_anchor(AnchorId(2)).is_ok());
    assert_eq!(grid.anchor_count(), 1);
}

#[test]
fn bar_grid_map_roundtrip_and_signature_changes() {
    let policy = RemapPolicy::default();
    let mut grid = match BarGridMap::new(
        policy,
        TempoBpm::new(120.0).unwrap_or_default(),
        TimeSignature::common_time(),
    ) {
        Ok(g) => g,
        Err(_) => return,
    };
    let _ = grid.add_anchor(make_anchor(1, 24_000, 960, 1, 2));
    let _ = grid.add_anchor(make_anchor(2, 54_000, 1920, 1, 3));

    assert_eq!(grid.sample_to_tick(24_000).ok(), Some(960));
    assert_eq!(grid.tick_to_sample(960).ok(), Some(24_000));
    assert_eq!(grid.sample_to_tick(54_000).ok(), Some(1920));
    assert_eq!(grid.tick_to_sample(1920).ok(), Some(54_000));

    let seg_bpm = grid.local_bpm_at_sample(39_000).unwrap_or_default();
    assert!((seg_bpm.as_f64() - 96.0).abs() < 0.5);

    assert!(
        grid.set_time_signature_at_bar(2, TimeSignature::new(3, 4).unwrap_or_default())
            .is_ok()
    );
    assert_eq!(grid.bar_beat_to_tick(2, 1, 0).ok(), Some(3840));
    assert_eq!(grid.bar_beat_to_tick(3, 1, 0).ok(), Some(6720));
    assert_eq!(grid.tick_to_bar_beat(6720).ok(), Some((3, 1, 0)));
    assert!(grid.bar_beat_to_tick(2, 4, 0).is_err());
}

#[test]
fn bar_grid_remap_to_reference_reports_drift() {
    let policy = RemapPolicy::default();
    let mut grid = match BarGridMap::new(
        policy,
        TempoBpm::new(120.0).unwrap_or_default(),
        TimeSignature::common_time(),
    ) {
        Ok(g) => g,
        Err(_) => return,
    };
    let _ = grid.add_anchor(make_anchor(1, 25_000, 960, 1, 2));
    let _ = grid.add_anchor(make_anchor(2, 49_500, 1920, 1, 3));

    let report = grid.remap_grid_to_reference(TempoBpm::new(120.0).unwrap_or_default());
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.anchor_count, 2);
        assert!(r.max_drift_ms > 10.0);
        assert!((r.weighted_avg_bpm - 120.0).abs() < 0.5);
    }
    assert_eq!(grid.tick_to_sample(960).ok(), Some(24_000));
    assert_eq!(grid.tick_to_sample(1920).ok(), Some(48_000));
}

#[test]
fn planner_conform_reduces_jitter_and_handles_overlaps() {
    let policy = RemapPolicy::default();
    let grid = match BarGridMap::new(
        policy,
        TempoBpm::new(120.0).unwrap_or_default(),
        TimeSignature::common_time(),
    ) {
        Ok(g) => g,
        Err(_) => return,
    };
    let hits = vec![
        make_transient(1, 500, 0.9, BeatStrength::Downbeat),
        make_transient(2, 24_600, 0.8, BeatStrength::StrongBeat),
        make_transient(3, 47_500, 0.7, BeatStrength::WeakBeat),
        make_transient(4, 72_300, 0.15, BeatStrength::Ghost),
    ];
    let cfg = ConformConfig {
        strength: 1.0,
        subdivision: BeatSubdivision::Quarter,
        exclude_ghosts: true,
        padding_ms: 2.0,
        crossfade_ms: 5.0,
        min_slice_ms: 10.0,
        max_shift_ms: 50.0,
        ..ConformConfig::default()
    };
    let plan = BeatDetectivePlanner::plan_conform(0, 96_000, &hits, &grid, &cfg);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.slices.len(), 3);
        assert_eq!(p.total_shifted_count, 3);
        assert!(p.rms_jitter_after_ms < p.rms_jitter_before_ms);
        assert!(
            p.slices
                .windows(2)
                .all(|w| w[0].end_sample <= w[1].start_sample)
        );
    }

    assert!(BeatDetectivePlanner::plan_conform(100, 100, &hits, &grid, &cfg).is_err());
}

#[test]
fn groove_extraction_and_application() {
    let policy = RemapPolicy::default();
    let grid = match BarGridMap::new(
        policy,
        TempoBpm::new(120.0).unwrap_or_default(),
        TimeSignature::common_time(),
    ) {
        Ok(g) => g,
        Err(_) => return,
    };
    let hits = vec![
        make_transient(1, 0, 0.95, BeatStrength::Downbeat),
        make_transient(2, 12_960, 0.65, BeatStrength::Subdivision),
        make_transient(3, 24_000, 0.85, BeatStrength::StrongBeat),
    ];
    let tpl = extract_groove_template("TestSwing", &hits, &grid, BeatSubdivision::Eighth, 1);
    assert!(tpl.is_ok());
    if let Ok(g) = tpl {
        assert_eq!(g.name, "TestSwing");
        assert!(g.swing_estimate > 0.5);
        let shifted = apply_groove_to_tick(480, &g, 1.0, 960).unwrap_or(0);
        assert!(shifted >= 480);
        assert!(apply_groove_to_tick(480, &g, 1.5, 960).is_err());
    }
}

#[test]
fn audit_summary_and_checksum_determinism() {
    let policy = RemapPolicy::default();
    let mut grid = match BarGridMap::new(
        policy,
        TempoBpm::new(120.0).unwrap_or_default(),
        TimeSignature::common_time(),
    ) {
        Ok(g) => g,
        Err(_) => return,
    };
    let _ = grid.add_anchor(make_anchor(1, 24_000, 960, 1, 2));
    let _ = grid.add_anchor(make_anchor(2, 36_000, 1920, 1, 3));

    let audit = audit_bar_grid(&grid, 20.0);
    assert!(audit.passed);
    assert!(audit.tempo_jump_count >= 1);
    assert!(audit.max_tempo_jump_bpm > 20.0);

    let summary = format_grid_summary(&grid);
    assert!(summary.contains("120.00 BPM"));
    assert!(summary.contains("4/4"));

    let sum1 = checksum_grid_state(&grid);
    let sum2 = checksum_grid_state(&grid);
    assert_eq!(sum1, sum2);

    let _ = grid.move_anchor_sample(AnchorId(2), 38_000);
    let sum3 = checksum_grid_state(&grid);
    assert_ne!(sum1, sum3);
}

#[test]
fn error_display_messages_are_chinese() {
    let samples = [
        BeatGridError::InvalidSampleRate(100),
        BeatGridError::InvalidBpm(5.0),
        BeatGridError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4,
        },
        BeatGridError::InvalidPpq(2),
        BeatGridError::InvalidSensitivity(2.0),
        BeatGridError::InsufficientTaps {
            required: 4,
            actual: 1,
        },
        BeatGridError::EmptySignal,
        BeatGridError::EmptyBeatMarkers,
        BeatGridError::EmptyMeasureList,
        BeatGridError::InvalidSwingRatio(0.9),
        BeatGridError::InvalidConfidence(-1.0),
        BeatGridError::InvalidConformStrength(2.0),
        BeatGridError::InvalidSmoothingAlpha(0.0),
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
