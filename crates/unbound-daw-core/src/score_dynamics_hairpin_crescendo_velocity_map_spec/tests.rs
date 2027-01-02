use super::{
    AccentArticulation, DiagnosticSeverity, DynamicConflictKind, DynamicCurveShape, DynamicLevel,
    DynamicMappingConfig, DynamicMark, DynamicSummaryStats, DynamicsHairpinMapper,
    DynamicsMapError, HairpinKind, HairpinSpan, InstrumentResponseProfile, NoteDynamicInput,
    ScoreTickPos, TickRange, VelocityLayerBoundary, VelocityMappingMode, default_four_layers,
    validate_velocity_layers,
};

fn build_piano_mapper() -> DynamicsHairpinMapper {
    let cfg = DynamicMappingConfig::default_piano();
    match DynamicsHairpinMapper::new(cfg) {
        Ok(m) => m,
        Err(e) => unreachable_test_err(e),
    }
}

fn build_strings_mapper() -> DynamicsHairpinMapper {
    let cfg = DynamicMappingConfig::default_strings();
    match DynamicsHairpinMapper::new(cfg) {
        Ok(m) => m,
        Err(e) => unreachable_test_err(e),
    }
}

fn unreachable_test_err(e: DynamicsMapError) -> DynamicsHairpinMapper {
    assert!(false, "初始化映射器失败：{e}");
    loop {}
}

fn make_range(start: u64, end: u64) -> TickRange {
    match TickRange::new(start, end) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "构造刻度区间失败：{e}");
            TickRange {
                start_tick: 0,
                end_tick: 1,
            }
        }
    }
}

#[test]
fn dynamic_level_symbols_and_parsing_roundtrip() {
    for &lvl in DynamicLevel::all_levels() {
        let sym = lvl.symbol();
        let parsed = DynamicLevel::from_symbol(sym);
        assert_eq!(parsed, Ok(lvl));
        assert!(!lvl.chinese_label().is_empty());
        assert!(lvl.base_velocity() >= 1 && lvl.base_velocity() <= 127);
        assert!(lvl.base_cc11() <= 127);
    }
    assert_eq!(
        DynamicLevel::from_symbol(" SUB. P "),
        Ok(DynamicLevel::SubitoP)
    );
    assert_eq!(
        DynamicLevel::from_symbol("subitof"),
        Ok(DynamicLevel::SubitoF)
    );
    assert_eq!(
        DynamicLevel::from_symbol("niente"),
        Ok(DynamicLevel::Niente)
    );
    assert!(matches!(
        DynamicLevel::from_symbol("ffffz"),
        Err(DynamicsMapError::UnknownDynamicSymbol { .. })
    ));
}

#[test]
fn dynamic_level_monotonic_ordering_core_scale() {
    let scale = [
        DynamicLevel::Niente,
        DynamicLevel::Ppp,
        DynamicLevel::Pp,
        DynamicLevel::P,
        DynamicLevel::Mp,
        DynamicLevel::Mf,
        DynamicLevel::F,
        DynamicLevel::Ff,
        DynamicLevel::Fff,
    ];
    for pair in scale.windows(2) {
        assert!(pair[0].base_velocity() < pair[1].base_velocity());
        assert!(pair[0].base_cc11() < pair[1].base_cc11());
        assert!(pair[0].rank() < pair[1].rank());
    }
    assert!(DynamicLevel::Sfz.is_instantaneous_accent());
    assert!(!DynamicLevel::Sfz.is_sustained_state());
    assert!(DynamicLevel::Fp.is_subito());
    assert_eq!(DynamicLevel::Fp.settle_level(), DynamicLevel::P);
    assert_eq!(DynamicLevel::SubitoF.settle_level(), DynamicLevel::F);
}

#[test]
fn hairpin_kind_metadata_and_polarity() {
    assert!(HairpinKind::Crescendo.is_increasing());
    assert!(HairpinKind::CrescendoPocoAPoco.is_increasing());
    assert_eq!(HairpinKind::Crescendo.target_delta_sign(), 1);
    assert!(HairpinKind::Diminuendo.is_decreasing());
    assert!(HairpinKind::Decrescendo.is_decreasing());
    assert!(HairpinKind::Morendo.is_to_silence());
    assert!(HairpinKind::DiminuendoAlNiente.is_to_silence());
    assert_eq!(HairpinKind::Diminuendo.target_delta_sign(), -1);
    assert!(HairpinKind::MessaDiVoce.is_compound());
    assert_eq!(HairpinKind::MessaDiVoce.target_delta_sign(), 0);
    assert_eq!(
        HairpinKind::Crescendo.default_curve(),
        DynamicCurveShape::EaseIn
    );
    assert_eq!(
        HairpinKind::Diminuendo.default_curve(),
        DynamicCurveShape::EaseOut
    );
    assert_eq!(
        HairpinKind::Calando.default_curve(),
        DynamicCurveShape::SCurve
    );
}

#[test]
fn curve_shapes_endpoints_and_monotonicity() {
    let curves = [
        DynamicCurveShape::Linear,
        DynamicCurveShape::Exponential,
        DynamicCurveShape::Logarithmic,
        DynamicCurveShape::SCurve,
        DynamicCurveShape::EaseIn,
        DynamicCurveShape::EaseOut,
        DynamicCurveShape::Parabolic,
    ];
    for curve in curves {
        assert!(curve.is_monotonic());
        assert!(!curve.chinese_label().is_empty());
        let start = curve.evaluate(0.0, 1.0);
        let end = curve.evaluate(1.0, 1.0);
        assert!(matches!(start, Ok(v) if v.abs() < 1e-6));
        assert!(matches!(end, Ok(v) if (v - 1.0).abs() < 1e-6));
        let mut prev = -1.0_f64;
        for step in 0..=10 {
            let t = step as f64 / 10.0;
            if let Ok(v) = curve.evaluate(t, 1.2) {
                assert!(v + 1e-9 >= prev);
                prev = v;
            } else {
                assert!(false, "曲线采样不应失败");
            }
        }
    }
    assert!(!DynamicCurveShape::EqualPower.is_monotonic());
    if let Ok(mid) = DynamicCurveShape::EqualPower.evaluate(0.5, 1.0) {
        assert!((mid - 1.0).abs() < 1e-6);
    } else {
        assert!(false, "等功率曲线中点计算失败");
    }
    if let Ok(inv) = DynamicCurveShape::EaseIn.inverse_approx(0.25, 1.0) {
        assert!((inv - 0.5).abs() < 1e-3);
    } else {
        assert!(false, "曲线逆近似计算失败");
    }
    assert!(matches!(
        DynamicCurveShape::Linear.evaluate(f64::NAN, 1.0),
        Err(DynamicsMapError::NonFiniteFloat { .. })
    ));
    assert!(matches!(
        DynamicCurveShape::Linear.evaluate(0.5, 0.1),
        Err(DynamicsMapError::InvalidCurveGamma { .. })
    ));
}

#[test]
fn score_tick_position_conversion_and_validation() {
    let pos = ScoreTickPos::from_measure_beat(3, 2, 120, 4, 4, 960);
    let p = match pos {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "转换乐谱位置失败：{e}");
            return;
        }
    };
    assert_eq!(p.absolute_tick, 2 * 3840 + 960 + 120);
    let back = ScoreTickPos::from_absolute_tick(p.absolute_tick, 4, 4, 960);
    assert_eq!(back, Ok(p));
    assert!(matches!(
        ScoreTickPos::from_measure_beat(0, 1, 0, 4, 4, 960),
        Err(DynamicsMapError::InvalidScorePosition { .. })
    ));
    assert!(matches!(
        ScoreTickPos::from_measure_beat(1, 5, 0, 4, 4, 960),
        Err(DynamicsMapError::InvalidScorePosition { .. })
    ));
    assert!(matches!(
        ScoreTickPos::from_measure_beat(1, 1, 0, 4, 3, 960),
        Err(DynamicsMapError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        ScoreTickPos::from_absolute_tick(100, 4, 4, 0),
        Err(DynamicsMapError::InvalidTicksPerQuarter { .. })
    ));
}

#[test]
fn tick_range_overlap_intersect_and_split() {
    let a = make_range(0, 960);
    let b = make_range(480, 1440);
    let c = make_range(960, 1920);
    assert!(a.overlaps(&b));
    assert!(!a.overlaps(&c));
    assert_eq!(a.overlap_start(&b), Some(480));
    assert_eq!(a.intersect(&b), Some(make_range(480, 960)));
    assert_eq!(a.intersect(&c), None);
    assert_eq!(a.clamp_tick(2000), 960);
    assert!(a.contains(960));
    assert!(!a.contains_half_open(960));
    let split = a.split_at(320);
    assert_eq!(split, Ok((make_range(0, 320), make_range(320, 960))));
    assert!(matches!(
        a.split_at(960),
        Err(DynamicsMapError::InvalidSplitTick { .. })
    ));
    assert!(matches!(
        TickRange::new(500, 500),
        Err(DynamicsMapError::InvalidTickRange { .. })
    ));
}

#[test]
fn instrument_profiles_and_config_validation() {
    let profiles = [
        InstrumentResponseProfile::PianoPercussive,
        InstrumentResponseProfile::BowedStringSustained,
        InstrumentResponseProfile::WoodwindBreath,
        InstrumentResponseProfile::BrassFlare,
        InstrumentResponseProfile::VocalLyric,
        InstrumentResponseProfile::OrganTerraced,
        InstrumentResponseProfile::HarpPlucked,
        InstrumentResponseProfile::ChoirBlend,
        InstrumentResponseProfile::SynthPad,
    ];
    for profile in profiles {
        let cfg = DynamicMappingConfig::from_profile(profile);
        assert!(cfg.validate().is_ok());
        assert!(((cfg.velocity_weight + cfg.cc11_weight) - 1.0).abs() < 1e-9);
        assert!(!profile.chinese_label().is_empty());
    }
    let organ = DynamicMappingConfig::default_organ();
    assert_eq!(organ.mapping_mode, VelocityMappingMode::TerracedLayerSwitch);
    assert!(!InstrumentResponseProfile::PianoPercussive.supports_intra_note_cc11());
    assert!(InstrumentResponseProfile::BowedStringSustained.supports_intra_note_cc11());

    let mut bad_cfg = DynamicMappingConfig::default_piano();
    bad_cfg.velocity_floor = 100;
    bad_cfg.velocity_ceiling = 50;
    assert!(matches!(
        bad_cfg.validate(),
        Err(DynamicsMapError::InvalidFloorCeiling { .. })
    ));

    let mut bad_step = DynamicMappingConfig::default_piano();
    bad_step.cc11_sample_step_ticks = 0;
    assert!(matches!(
        bad_step.validate(),
        Err(DynamicsMapError::InvalidSampleStepTicks { .. })
    ));
}

#[test]
fn velocity_layer_validation_and_lookup() {
    let layers = default_four_layers();
    assert!(validate_velocity_layers(&layers).is_ok());
    let mapper = build_piano_mapper();
    assert_eq!(mapper.resolve_velocity_layer(1), 0);
    assert_eq!(mapper.resolve_velocity_layer(36), 0);
    assert_eq!(mapper.resolve_velocity_layer(37), 1);
    assert_eq!(mapper.resolve_velocity_layer(73), 2);
    assert_eq!(mapper.resolve_velocity_layer(127), 3);

    let gapped = vec![
        VelocityLayerBoundary {
            layer_index: 0,
            min_velocity: 1,
            max_velocity: 50,
            cc11_base: 40,
            timbre_label: "弱层".to_string(),
        },
        VelocityLayerBoundary {
            layer_index: 1,
            min_velocity: 52,
            max_velocity: 127,
            cc11_base: 100,
            timbre_label: "强层".to_string(),
        },
    ];
    assert!(matches!(
        validate_velocity_layers(&gapped),
        Err(DynamicsMapError::NonContiguousVelocityLayers { .. })
    ));
    assert!(matches!(
        validate_velocity_layers(&[]),
        Err(DynamicsMapError::EmptyVelocityLayers)
    ));
}

#[test]
fn compile_voice_crescendo_and_diminuendo_monotonic_cc11() {
    let mapper = build_strings_mapper();
    let marks = vec![
        DynamicMark::new(1, 1, 0, 0, DynamicLevel::Pp),
        DynamicMark::new(2, 1, 0, 1920, DynamicLevel::Ff),
        DynamicMark::new(3, 1, 0, 3840, DynamicLevel::P),
    ];
    let hairpins = vec![
        HairpinSpan::new(10, 1, 0, make_range(0, 1920), HairpinKind::Crescendo)
            .with_levels(DynamicLevel::Pp, DynamicLevel::Ff)
            .with_curve(DynamicCurveShape::Linear, 1.0),
        HairpinSpan::new(11, 1, 0, make_range(1920, 3840), HairpinKind::Diminuendo)
            .with_levels(DynamicLevel::Ff, DynamicLevel::P)
            .with_curve(DynamicCurveShape::Linear, 1.0),
    ];
    let timeline = match mapper.compile_voice(1, &marks, &hairpins) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "编译声部失败：{e}");
            return;
        }
    };
    let cresc_events: Vec<_> = timeline
        .cc11_events
        .iter()
        .filter(|e| e.hairpin_id == Some(10))
        .cloned()
        .collect();
    let dim_events: Vec<_> = timeline
        .cc11_events
        .iter()
        .filter(|e| e.hairpin_id == Some(11))
        .cloned()
        .collect();
    assert!(cresc_events.len() >= 3);
    assert!(dim_events.len() >= 3);
    assert!(mapper.verify_monotonicity(&cresc_events, true));
    assert!(mapper.verify_monotonicity(&dim_events, false));
    assert!(mapper.compute_continuity_score(&timeline) > 0.3);
}

#[test]
fn compile_voice_messa_di_voce_peaks_in_middle() {
    let mapper = build_strings_mapper();
    let hp = HairpinSpan::new(20, 2, 0, make_range(0, 1920), HairpinKind::MessaDiVoce)
        .with_levels(DynamicLevel::Pp, DynamicLevel::Pp)
        .with_peak(DynamicLevel::Ff, 0.5)
        .with_curve(DynamicCurveShape::Linear, 1.0);
    let (sv, ev, sc, ec) = match mapper.infer_hairpin_endpoints(&hp, DynamicLevel::Pp, None) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "推断端点失败：{e}");
            return;
        }
    };
    let start = mapper.sample_hairpin_at(&hp, 0, sv, ev, sc, ec);
    let mid = mapper.sample_hairpin_at(&hp, 960, sv, ev, sc, ec);
    let end = mapper.sample_hairpin_at(&hp, 1920, sv, ev, sc, ec);
    if let (Ok(s), Ok(m), Ok(e)) = (start, mid, end) {
        assert!(m.0 > s.0 + 30.0);
        assert!(m.0 > e.0 + 30.0);
        assert!(m.1 > s.1 + 30.0);
        assert!(m.1 > e.1 + 30.0);
    } else {
        assert!(false, "采样先渐强后渐弱发夹线失败");
    }
}

#[test]
fn detect_overlapping_hairpins_and_inverted_direction() {
    let mapper = build_piano_mapper();
    let hp_a = HairpinSpan::new(1, 1, 0, make_range(0, 960), HairpinKind::Crescendo)
        .with_levels(DynamicLevel::F, DynamicLevel::P);
    let hp_b = HairpinSpan::new(2, 1, 0, make_range(480, 1440), HairpinKind::Diminuendo);
    assert!(matches!(
        mapper.compile_voice(1, &[], &[hp_a.clone(), hp_b.clone()]),
        Err(DynamicsMapError::OverlappingHairpins { .. })
    ));

    let mut lenient = DynamicMappingConfig::default_piano();
    lenient.allow_overlapping_hairpins = true;
    lenient.clamp_inverted_hairpins = true;
    let lenient_mapper = match DynamicsHairpinMapper::new(lenient) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化宽松映射器失败：{e}");
            return;
        }
    };
    let timeline = match lenient_mapper.compile_voice(1, &[], &[hp_a, hp_b]) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "宽松模式编译失败：{e}");
            return;
        }
    };
    assert!(
        timeline
            .diagnostics
            .iter()
            .any(|d| d.kind == DynamicConflictKind::OverlappingHairpins)
    );
    assert!(
        timeline
            .diagnostics
            .iter()
            .any(|d| d.kind == DynamicConflictKind::InvertedCrescendo)
    );
}

#[test]
fn detect_simultaneous_and_redundant_marks() {
    let mapper = build_piano_mapper();
    let marks = vec![
        DynamicMark::new(1, 1, 0, 0, DynamicLevel::P),
        DynamicMark::new(2, 1, 0, 0, DynamicLevel::F),
        DynamicMark::new(3, 1, 0, 960, DynamicLevel::F),
    ];
    let timeline = match mapper.compile_voice(1, &marks, &[]) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "编译失败：{e}");
            return;
        }
    };
    assert!(
        timeline
            .diagnostics
            .iter()
            .any(|d| d.kind == DynamicConflictKind::SimultaneousMarks
                && d.severity == DiagnosticSeverity::Warning)
    );
    assert!(
        timeline
            .diagnostics
            .iter()
            .any(|d| d.kind == DynamicConflictKind::RedundantRestatement
                && d.severity == DiagnosticSeverity::Info)
    );
}

#[test]
fn fp_and_sfz_envelope_generation() {
    let mapper = build_strings_mapper();
    let fp = match mapper.build_fp_envelope(1, 480, DynamicLevel::Fp, DynamicLevel::P, 20) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "生成 fp 包络失败：{e}");
            return;
        }
    };
    assert_eq!(fp.len(), 5);
    assert!(fp[0].value > fp[4].value);
    assert!(mapper.verify_monotonicity(&fp, false));

    let sfz = match mapper.build_sfz_envelope(1, 960, DynamicLevel::Mf, 240) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "生成 sfz 包络失败：{e}");
            return;
        }
    };
    assert_eq!(sfz.len(), 3);
    assert!(sfz[0].value > sfz[2].value);
    assert!(matches!(
        mapper.build_fp_envelope(1, 0, DynamicLevel::Fp, DynamicLevel::P, 0),
        Err(DynamicsMapError::InvalidDropTicks { value: 0 })
    ));
}

#[test]
fn compile_score_multi_voice_notes_audit_and_exports() {
    let mut cfg = DynamicMappingConfig::default_strings();
    cfg.humanize_sigma = 2.0;
    let mapper = match DynamicsHairpinMapper::new(cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化映射器失败：{e}");
            return;
        }
    };
    let marks = vec![
        DynamicMark::new(1, 1, 0, 0, DynamicLevel::P),
        DynamicMark::new(2, 1, 0, 1920, DynamicLevel::F),
        DynamicMark::new(3, 2, 1, 0, DynamicLevel::Mf),
        DynamicMark::new(4, 2, 1, 960, DynamicLevel::Fp),
    ];
    let hairpins = vec![
        HairpinSpan::new(100, 1, 0, make_range(0, 1920), HairpinKind::Crescendo)
            .with_levels(DynamicLevel::P, DynamicLevel::F),
    ];
    let mut n1 = NoteDynamicInput::new(10, 1, 0, 0, 480, 60);
    n1.accent = AccentArticulation::Tenuto;
    let mut n2 = NoteDynamicInput::new(11, 1, 0, 960, 480, 64);
    n2.accent = AccentArticulation::Accent;
    let mut n3 = NoteDynamicInput::new(12, 2, 1, 960, 480, 55);
    n3.accent = AccentArticulation::Staccato;
    let report = match mapper.compile_score(&marks, &hairpins, &[n1, n2, n3]) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "全谱动态编译失败：{e}");
            return;
        }
    };
    assert_eq!(report.schema_version, 1);
    assert_eq!(report.voices.len(), 2);
    assert_eq!(report.mapped_notes.len(), 3);
    assert_eq!(report.total_marks, 4);
    assert_eq!(report.total_hairpins, 1);
    assert!(report.max_velocity_seen >= report.min_velocity_seen);
    assert!(report.dynamic_range_ratio >= 1.0);
    assert_eq!(report.mapped_notes[2].duration_ticks, 240);

    let stats = DynamicSummaryStats::from_report(&report);
    assert!(!stats.velocity_histogram.is_empty());
    assert!(!stats.cc11_histogram.is_empty());
    assert_eq!(
        stats.hairpin_kind_counts.get(&HairpinKind::Crescendo),
        Some(&1)
    );

    let audit = mapper.audit_report(&report, 40, 40);
    assert!(audit.passed);
    assert_eq!(audit.error_count, 0);

    let csv = mapper.export_csv_summary(&report);
    assert!(csv.starts_with("voice_id,marks,hairpins,cc11_events,diagnostics,continuity_score\n"));
    assert!(csv.contains("1,2,1,"));
    if let Some(t1) = report.voices.get(&1) {
        let tsv = mapper.export_cc11_timeline_tsv(t1);
        assert!(
            tsv.starts_with("tick\tvoice_id\tcontroller\tvalue\traw_value\tprogress\thairpin_id\n")
        );
    } else {
        assert!(false, "缺少声部 1 时间线");
    }
    assert_eq!(
        DynamicsHairpinMapper::supported_controller_numbers(),
        [11, 1, 7]
    );
}

#[test]
fn mapping_modes_velocity_only_and_cc11_only() {
    let mut vel_only_cfg = DynamicMappingConfig::default_piano();
    vel_only_cfg.mapping_mode = VelocityMappingMode::VelocityOnly;
    let vel_mapper = match DynamicsHairpinMapper::new(vel_only_cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let hp = HairpinSpan::new(1, 1, 0, make_range(0, 960), HairpinKind::Crescendo)
        .with_levels(DynamicLevel::Pp, DynamicLevel::Ff);
    let t_vel = match vel_mapper.compile_voice(1, &[], &[hp.clone()]) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "编译失败：{e}");
            return;
        }
    };
    assert!(t_vel.cc11_events.iter().all(|e| e.value == 127));

    let mut cc_only_cfg = DynamicMappingConfig::default_strings();
    cc_only_cfg.mapping_mode = VelocityMappingMode::Cc11Only;
    let cc_mapper = match DynamicsHairpinMapper::new(cc_only_cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let t_cc = match cc_mapper.compile_voice(1, &[], &[hp]) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "编译失败：{e}");
            return;
        }
    };
    let hp_pts: Vec<_> = t_cc
        .velocity_points
        .iter()
        .filter(|p| p.source_id == Some(1))
        .collect();
    assert!(hp_pts.len() >= 2);
    assert_eq!(hp_pts[0].velocity, hp_pts[1].velocity);
}

#[test]
fn error_messages_are_chinese_and_reject_duplicate_ids() {
    let mapper = build_piano_mapper();
    let m1 = DynamicMark::new(42, 1, 0, 0, DynamicLevel::P);
    let m2 = DynamicMark::new(42, 1, 0, 480, DynamicLevel::F);
    let err = mapper.compile_voice(1, &[m1, m2], &[]);
    match err {
        Err(e) => {
            let msg = format!("{e}");
            assert!(msg.contains("重复"));
            assert!(msg.contains("42"));
        }
        Ok(_) => assert!(false, "应当拒绝重复力度记号编号"),
    }
    let wrong_voice = DynamicMark::new(1, 9, 0, 0, DynamicLevel::P);
    assert!(matches!(
        mapper.compile_voice(1, &[wrong_voice], &[]),
        Err(DynamicsMapError::MismatchedVoiceId {
            wanted: 1,
            actual: 9
        })
    ));
}
