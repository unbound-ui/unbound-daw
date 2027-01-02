use super::{
    BarreKind, BarreSpan, ChordVoicing, DiagramOrientation, FingerNumber, FretboardGridRegistry,
    FretboardSpecError, GridLayoutConfig, Handedness, InstrumentKind, LabelRole, NoteEmphasis,
    PositionLabelStyle, StringMark, StringMarkerKind, TuningPreset, VoicingRules, audit_voicing,
    build_fretboard_layout, diff_layouts, export_layout_manifest_zh, infer_barres,
    to_roman_numeral, transpose_voicing,
};

#[test]
fn presets_and_tuning_validation() {
    let rules = VoicingRules::default();
    let registry = FretboardGridRegistry::with_standard_presets(&rules);
    assert!(registry.is_ok());
    let reg = match registry {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "预设库构建失败：{e}");
            return;
        }
    };
    assert_eq!(reg.len(), 6);
    assert!(reg.get("guitar_C_open").is_some());
    assert!(reg.get("guitar_F_barre").is_some());
    assert!(reg.get("bass4_G_pos2").is_some());

    let bass5 = TuningPreset::Bass5StandardB.to_profile();
    assert_eq!(bass5.string_count(), 5);
    assert!(bass5.instrument.is_bass());
    assert_eq!(bass5.instrument, InstrumentKind::Bass5);
    assert!(bass5.validate().is_ok());

    let gtr7 = TuningPreset::Guitar7StandardB.to_profile();
    assert_eq!(gtr7.string_count(), 7);
    assert!(!gtr7.instrument.is_bass());
    assert!(gtr7.validate().is_ok());
}

#[test]
fn open_chord_layout_and_no_overlaps() {
    let gtr = TuningPreset::GuitarStandardE.to_profile();
    let voicing = ChordVoicing::new(
        "C",
        0,
        gtr,
        vec![
            StringMark::Muted,
            StringMark::fretted_root(3, FingerNumber::Ring),
            StringMark::fretted(2, FingerNumber::Middle),
            StringMark::Open,
            StringMark::fretted(1, FingerNumber::Index),
            StringMark::Open,
        ],
    );
    let config = GridLayoutConfig::default();
    let layout = match build_fretboard_layout(&voicing, &config) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "排版失败：{e}");
            return;
        }
    };
    assert!(layout.window.show_nut);
    assert_eq!(layout.window.start_fret, 1);
    assert!(layout.window.position_label.is_none());
    assert_eq!(layout.dots.len(), 3);
    assert_eq!(layout.markers.len(), 3);
    assert!(layout.barres.is_empty());
    assert!(layout.verify_no_overlaps().is_ok());

    let muted_count = layout
        .markers
        .iter()
        .filter(|m| m.kind == StringMarkerKind::Muted)
        .count();
    let open_count = layout
        .markers
        .iter()
        .filter(|m| m.kind == StringMarkerKind::Open)
        .count();
    assert_eq!(muted_count, 1);
    assert_eq!(open_count, 2);

    let manifest = export_layout_manifest_zh(&layout);
    assert!(manifest.contains("和弦指板图：C"));
    assert!(manifest.contains("弦枕=显示"));
}

#[test]
fn full_barre_and_inferred_barre_detection() {
    let gtr = TuningPreset::GuitarStandardE.to_profile();
    let marks = vec![
        StringMark::fretted_root(5, FingerNumber::Index),
        StringMark::fretted(7, FingerNumber::Ring),
        StringMark::fretted(7, FingerNumber::Pinky),
        StringMark::fretted(6, FingerNumber::Middle),
        StringMark::fretted(5, FingerNumber::Index),
        StringMark::fretted(5, FingerNumber::Index),
    ];
    let inferred = infer_barres(&marks, true);
    assert_eq!(inferred.len(), 1);
    assert_eq!(inferred[0].fret, 5);
    assert_eq!(inferred[0].from_string, 0);
    assert_eq!(inferred[0].to_string, 5);
    assert_eq!(inferred[0].kind, BarreKind::Full);

    let voicing = ChordVoicing::new("A", 9, gtr, marks);
    let mut config = GridLayoutConfig::default();
    config.position_label_style = PositionLabelStyle::RomanNumeral;
    let layout = match build_fretboard_layout(&voicing, &config) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "高把位横按排版失败：{e}");
            return;
        }
    };
    assert!(!layout.window.show_nut);
    assert_eq!(layout.window.start_fret, 5);
    assert_eq!(layout.window.position_label.as_deref(), Some("V"));
    assert_eq!(layout.barres.len(), 1);
    assert_eq!(layout.dots.len(), 3);
    assert!(layout.verify_no_overlaps().is_ok());
    assert_eq!(to_roman_numeral(9), "IX");
    assert_eq!(to_roman_numeral(12), "XII");
}

#[test]
fn barre_conflict_errors_are_chinese() {
    let gtr = TuningPreset::GuitarStandardE.to_profile();
    let rules = VoicingRules::default();

    let mut blocked_open = ChordVoicing::new(
        "BadOpen",
        0,
        gtr.clone(),
        vec![
            StringMark::fretted(3, FingerNumber::Index),
            StringMark::Open,
            StringMark::fretted(3, FingerNumber::Index),
            StringMark::fretted(5, FingerNumber::Ring),
            StringMark::Muted,
            StringMark::Muted,
        ],
    );
    blocked_open.barres.push(BarreSpan {
        fret: 3,
        from_string: 0,
        to_string: 2,
        finger: FingerNumber::Index,
        kind: BarreKind::Partial,
    });
    let err = blocked_open.validate(&rules);
    assert!(matches!(
        err,
        Err(FretboardSpecError::BarreBlockedByOpenString { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("空弦标记阻塞"));
    }

    let mut blocked_lower = ChordVoicing::new(
        "BadLower",
        0,
        gtr,
        vec![
            StringMark::fretted(3, FingerNumber::Index),
            StringMark::fretted(1, FingerNumber::Index),
            StringMark::fretted(3, FingerNumber::Index),
            StringMark::Muted,
            StringMark::Muted,
            StringMark::Muted,
        ],
    );
    blocked_lower.barres.push(BarreSpan {
        fret: 3,
        from_string: 0,
        to_string: 2,
        finger: FingerNumber::Index,
        kind: BarreKind::Partial,
    });
    let err2 = blocked_lower.validate(&rules);
    assert!(matches!(
        err2,
        Err(FretboardSpecError::BarreBlockedByLowerFret { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("更低的"));
    }
}

#[test]
fn horizontal_and_left_handed_mirror_layout() {
    let bass = TuningPreset::Bass4StandardE.to_profile();
    let mut voicing = ChordVoicing::new(
        "E7",
        4,
        bass,
        vec![
            StringMark::Open,
            StringMark::fretted(2, FingerNumber::Middle),
            StringMark::Open,
            StringMark::fretted(1, FingerNumber::Index),
        ],
    );
    let mut config = GridLayoutConfig::default();
    config.orientation = DiagramOrientation::Horizontal;
    config.show_intervals = true;

    let right_layout = match build_fretboard_layout(&voicing, &config) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "右手横排排版失败：{e}");
            return;
        }
    };
    voicing.handedness = Handedness::LeftHanded;
    let left_layout = match build_fretboard_layout(&voicing, &config) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "左手横排排版失败：{e}");
            return;
        }
    };

    assert!(right_layout.verify_no_overlaps().is_ok());
    assert!(left_layout.verify_no_overlaps().is_ok());
    let diff = diff_layouts(&right_layout, &left_layout);
    assert!(!diff.fingerprint_equal);
    assert_eq!(diff.dot_count_delta, 0);
    assert_eq!(diff.marker_count_delta, 0);

    let title_count = left_layout
        .labels
        .iter()
        .filter(|l| l.role == LabelRole::ChordTitle)
        .count();
    assert_eq!(title_count, 1);
}

#[test]
fn transpose_and_audit_report() {
    let gtr = TuningPreset::GuitarStandardE.to_profile();
    let rules = VoicingRules::default();
    let mut f_major = ChordVoicing::new(
        "F",
        5,
        gtr,
        vec![
            StringMark::Fretted {
                fret: 1,
                finger: FingerNumber::Index,
                emphasis: NoteEmphasis::Root,
            },
            StringMark::fretted(3, FingerNumber::Ring),
            StringMark::fretted(3, FingerNumber::Pinky),
            StringMark::fretted(2, FingerNumber::Middle),
            StringMark::fretted(1, FingerNumber::Index),
            StringMark::fretted(1, FingerNumber::Index),
        ],
    );
    f_major.barres.push(BarreSpan {
        fret: 1,
        from_string: 0,
        to_string: 5,
        finger: FingerNumber::Index,
        kind: BarreKind::Full,
    });

    let report = match audit_voicing(&f_major, &rules) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "审计失败：{e}");
            return;
        }
    };
    assert!(report.has_root);
    assert_eq!(report.fret_span, 3);
    assert_eq!(report.finger_count, 4);
    assert_eq!(report.barre_count, 1);
    assert!(report.playability_bps >= 9000);

    let g_major = match transpose_voicing(&f_major, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "移调失败：{e}");
            return;
        }
    };
    assert_eq!(g_major.root_pitch_class, 7);
    assert_eq!(g_major.barres[0].fret, 3);

    let bad_transpose = transpose_voicing(&f_major, -2);
    assert!(matches!(
        bad_transpose,
        Err(FretboardSpecError::TransposeOutOfRange { .. })
    ));
}

#[test]
fn capo_and_position_label_styles() {
    let gtr = TuningPreset::GuitarStandardE.to_profile();
    let mut voicing = ChordVoicing::new(
        "D/F#",
        2,
        gtr,
        vec![
            StringMark::fretted(2, FingerNumber::Thumb),
            StringMark::Muted,
            StringMark::Open,
            StringMark::fretted(2, FingerNumber::Index),
            StringMark::fretted(3, FingerNumber::Ring),
            StringMark::fretted(2, FingerNumber::Middle),
        ],
    );
    voicing.bass_pitch_class = Some(6);
    voicing.capo_fret = Some(2);

    let mut config = GridLayoutConfig::default();
    config.position_label_style = PositionLabelStyle::ChineseFret;
    let layout = match build_fretboard_layout(&voicing, &config) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "变调夹排版失败：{e}");
            return;
        }
    };
    assert!(!layout.window.show_nut);
    assert_eq!(layout.window.position_label.as_deref(), Some("2品"));
    assert!(
        layout
            .labels
            .iter()
            .any(|l| l.role == LabelRole::CapoIndicator && l.text == "变调夹2品")
    );
    assert!(layout.verify_no_overlaps().is_ok());
}

#[test]
fn fret_span_exceeds_window_and_deterministic_fingerprint() {
    let gtr = TuningPreset::GuitarStandardE.to_profile();
    let wide = ChordVoicing::new(
        "Stretch",
        0,
        gtr,
        vec![
            StringMark::Muted,
            StringMark::fretted(2, FingerNumber::Index),
            StringMark::fretted(7, FingerNumber::Pinky),
            StringMark::Muted,
            StringMark::Muted,
            StringMark::Muted,
        ],
    );
    let rules = VoicingRules::default();
    let err = wide.validate(&rules);
    assert!(matches!(
        err,
        Err(FretboardSpecError::FretSpanExceedsWindow { .. })
    ));

    let reg = match FretboardGridRegistry::with_standard_presets(&rules) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "预设库构建失败：{e}");
            return;
        }
    };
    let config = GridLayoutConfig::default();
    let layouts_a = reg.build_all_layouts(&config);
    let layouts_b = reg.build_all_layouts(&config);
    assert!(layouts_a.is_ok());
    assert!(layouts_b.is_ok());
    if let (Ok(a), Ok(b)) = (layouts_a, layouts_b) {
        assert_eq!(a.len(), b.len());
        for (k, la) in &a {
            if let Some(lb) = b.get(k) {
                assert_eq!(la.fingerprint(), lb.fingerprint());
            }
        }
    }
}
