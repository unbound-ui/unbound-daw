use super::{
    ArrangementMarker, MarkerColor, MarkerKind, MarkerPalettePreset, MarkerSpecError, SnapGridUnit,
    SnapPolicy, compute_snap_alignment, default_max_markers, default_max_name_chars,
    default_min_contrast_milli, default_ppq, normalize_marker_name, preset_color,
    snap_marker_to_grid, validate_arrangement_markers, validate_policy,
};

fn make_region(id: u64, name: &str, start: u64, end: u64, lane: u8) -> ArrangementMarker {
    ArrangementMarker {
        id,
        name: name.to_string(),
        start_tick: start,
        kind: MarkerKind::Region { end_tick: end },
        color: MarkerColor::new(0xFF, 0x70, 0x43),
        preset: MarkerPalettePreset::Chorus,
        locked: false,
        lane_index: lane,
    }
}

#[test]
fn defaults_and_hex_color_roundtrip() {
    assert_eq!(default_ppq(), 960);
    assert_eq!(default_max_markers(), 1024);
    assert_eq!(default_max_name_chars(), 64);
    assert_eq!(default_min_contrast_milli(), 3000);

    let parsed = MarkerColor::from_hex_rgb("#42a5f5");
    assert_eq!(parsed, Ok(MarkerColor::new(0x42, 0xA5, 0xF5)));
    if let Ok(color) = parsed {
        assert_eq!(color.to_hex_rgb(), "#42A5F5");
        assert!(color.contrast_ratio_milli(MarkerColor::new(0x1E, 0x1E, 0x24)) >= 3000);
    }

    let invalid = MarkerColor::from_hex_rgb("#12345");
    assert!(matches!(
        invalid,
        Err(MarkerSpecError::InvalidHexColor { .. })
    ));
    assert!(preset_color(MarkerPalettePreset::Intro).is_some());
    assert!(preset_color(MarkerPalettePreset::Custom).is_none());
}

#[test]
fn validates_policy_and_grid_ticks() {
    let policy = SnapPolicy::default();
    assert_eq!(validate_policy(&policy), Ok(960));

    let bar_policy = SnapPolicy {
        grid: SnapGridUnit::Bar,
        beats_per_bar: 3,
        beat_unit: 4,
        ..policy
    };
    assert_eq!(validate_policy(&bar_policy), Ok(2880));

    let bad_policy = SnapPolicy {
        beats_per_bar: 0,
        ..policy
    };
    assert!(matches!(
        validate_policy(&bad_policy),
        Err(MarkerSpecError::InvalidPolicy(_))
    ));
}

#[test]
fn snap_alignment_and_tolerance() {
    let res = compute_snap_alignment(1440, 960, 0);
    assert!(res.is_ok());
    if let Ok(aligned) = res {
        assert_eq!(aligned.snapped_tick, 1920);
        assert_eq!(aligned.delta_ticks, 480);
        assert!(!aligned.within_tolerance);
    }

    let close = compute_snap_alignment(980, 960, 30);
    assert!(close.is_ok());
    if let Ok(aligned) = close {
        assert_eq!(aligned.snapped_tick, 960);
        assert_eq!(aligned.delta_ticks, -20);
        assert!(aligned.within_tolerance);
    }

    let marker = make_region(1, "副歌 A", 10, 3830, 0);
    let snapped = snap_marker_to_grid(&marker, &SnapPolicy::default());
    assert!(snapped.is_ok());
    if let Ok(m) = snapped {
        assert_eq!(m.start_tick, 0);
        assert_eq!(m.kind, MarkerKind::Region { end_tick: 3840 });
    }
}

#[test]
fn validates_unique_names_and_case_folding() {
    assert_eq!(normalize_marker_name("  Chorus A  ", true), "chorus a");
    assert_eq!(normalize_marker_name("  Chorus A  ", false), "Chorus A");

    let markers = vec![
        make_region(1, "Chorus", 0, 1920, 0),
        make_region(2, " chorus ", 1920, 3840, 0),
    ];
    let err = validate_arrangement_markers(&markers, &SnapPolicy::default());
    assert!(matches!(
        err,
        Err(MarkerSpecError::DuplicateMarkerName {
            first_id: 1,
            duplicate_id: 2,
            ..
        })
    ));

    let sensitive = SnapPolicy {
        case_insensitive_names: false,
        ..SnapPolicy::default()
    };
    let ok = validate_arrangement_markers(&markers, &sensitive);
    assert!(ok.is_ok());
}

#[test]
fn rejects_empty_control_char_and_too_long_names() {
    let empty = vec![make_region(1, "   ", 0, 1920, 0)];
    assert!(matches!(
        validate_arrangement_markers(&empty, &SnapPolicy::default()),
        Err(MarkerSpecError::EmptyMarkerName { id: 1 })
    ));

    let ctrl = vec![make_region(2, "A\nB", 0, 1920, 0)];
    assert!(matches!(
        validate_arrangement_markers(&ctrl, &SnapPolicy::default()),
        Err(MarkerSpecError::InvalidMarkerNameChar { id: 2, .. })
    ));

    let long_policy = SnapPolicy {
        max_name_chars: 4,
        ..SnapPolicy::default()
    };
    let long = vec![make_region(3, "前奏第一段", 0, 1920, 0)];
    assert!(matches!(
        validate_arrangement_markers(&long, &long_policy),
        Err(MarkerSpecError::MarkerNameTooLong { id: 3, .. })
    ));
}

#[test]
fn rejects_low_contrast_color_and_overlap() {
    let mut low = make_region(1, "暗色标记", 0, 1920, 0);
    low.color = MarkerColor::new(0x20, 0x20, 0x26);
    assert!(matches!(
        validate_arrangement_markers(&[low], &SnapPolicy::default()),
        Err(MarkerSpecError::InsufficientColorContrast { id: 1, .. })
    ));

    let overlapping = vec![
        make_region(1, "主歌", 0, 2880, 0),
        make_region(2, "副歌", 1920, 3840, 0),
    ];
    assert!(matches!(
        validate_arrangement_markers(&overlapping, &SnapPolicy::default()),
        Err(MarkerSpecError::RegionOverlapSameLane {
            lane_index: 0,
            first_id: 1,
            second_id: 2
        })
    ));
}

#[test]
fn accepts_valid_mixed_markers_and_generates_summary() {
    let markers = vec![
        ArrangementMarker {
            id: 1,
            name: "前奏".to_string(),
            start_tick: 0,
            kind: MarkerKind::Region { end_tick: 3840 },
            color: MarkerColor::new(0x4C, 0xAF, 0x50),
            preset: MarkerPalettePreset::Intro,
            locked: true,
            lane_index: 0,
        },
        ArrangementMarker {
            id: 2,
            name: "拍点提示".to_string(),
            start_tick: 3840,
            kind: MarkerKind::Point,
            color: MarkerColor::new(0xEC, 0x40, 0x7A),
            preset: MarkerPalettePreset::Cue,
            locked: false,
            lane_index: 1,
        },
    ];
    let summary = validate_arrangement_markers(&markers, &SnapPolicy::default());
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.total_markers, 2);
        assert_eq!(s.region_count, 1);
        assert_eq!(s.point_count, 1);
        assert_eq!(s.locked_count, 1);
        assert_eq!(s.snapped_count, 2);
        assert_eq!(s.lane_counts.get(&0), Some(&1));
        assert_eq!(s.lane_counts.get(&1), Some(&1));
        assert_eq!(s.preset_counts.get("前奏"), Some(&1));
        assert_eq!(s.preset_counts.get("提示点"), Some(&1));
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = MarkerSpecError::DuplicateMarkerId { id: 7 };
    assert!(err.to_string().contains("重复标记编号"));
    let err2 = MarkerSpecError::SnapGridOverflow;
    assert!(err2.to_string().contains("溢出"));
}
