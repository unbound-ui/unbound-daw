use super::{
    DrumCategory, DrumMapError, DrumMapStandard, DrumMapTable, DrumNoteEntry, DrumNoteEvent,
    DrumPiece, RemapOutcome, RemapResolution, UnmappedFallbackPolicy, VelocityCurveConfig,
    VelocityCurveKind, build_standard_remap_table, canonical_notes,
};

fn sample_event(tick: u64, note: u8, velocity: u8, duration_ticks: u64) -> DrumNoteEvent {
    DrumNoteEvent {
        tick,
        note,
        velocity,
        channel: 9,
        duration_ticks,
    }
}

#[test]
fn canonical_tables_cover_all_pieces_with_unique_notes() {
    let standards = [
        DrumMapStandard::GeneralMidi,
        DrumMapStandard::Bfd,
        DrumMapStandard::SuperiorDrummer,
        DrumMapStandard::AddictiveDrums,
    ];
    for std_kind in standards {
        let map = canonical_notes(std_kind);
        assert_eq!(map.len(), DrumPiece::all().len());
        let mut seen = std::collections::BTreeSet::new();
        for (&piece, &note) in &map {
            assert!(note <= 127);
            assert!(seen.insert(note), "重复音高 {:?} 在 {:?}", piece, std_kind);
        }
    }
}

#[test]
fn standard_remap_gm_to_bfd_superior_addictive() {
    let gm_to_bfd = build_standard_remap_table(DrumMapStandard::GeneralMidi, DrumMapStandard::Bfd);
    assert!(gm_to_bfd.is_ok());
    let Ok(gm_to_bfd) = gm_to_bfd else {
        return;
    };
    let kick_out = gm_to_bfd.remap_event(sample_event(0, 36, 100, 240));
    assert!(matches!(
        kick_out,
        Ok(RemapOutcome::Mapped(ref ev))
            if ev.event.note == 24
                && ev.event.velocity == 100
                && ev.piece == Some(DrumPiece::Kick)
                && ev.resolution == RemapResolution::Direct
    ));

    let gm_to_sd = build_standard_remap_table(
        DrumMapStandard::GeneralMidi,
        DrumMapStandard::SuperiorDrummer,
    );
    assert!(gm_to_sd.is_ok());
    let Ok(gm_to_sd) = gm_to_sd else {
        return;
    };
    let hh_open = gm_to_sd.remap_event(sample_event(480, 46, 90, 480));
    assert!(matches!(
        hh_open,
        Ok(RemapOutcome::Mapped(ref ev))
            if ev.event.note == 26
                && ev.piece == Some(DrumPiece::HiHatOpen)
                && ev.choke_group == Some(1)
    ));

    let gm_to_ad = build_standard_remap_table(
        DrumMapStandard::GeneralMidi,
        DrumMapStandard::AddictiveDrums,
    );
    assert!(gm_to_ad.is_ok());
    let Ok(gm_to_ad) = gm_to_ad else {
        return;
    };
    let snare_rim = gm_to_ad.remap_event(sample_event(960, 40, 115, 240));
    assert!(matches!(
        snare_rim,
        Ok(RemapOutcome::Mapped(ref ev))
            if ev.event.note == 37 && ev.piece == Some(DrumPiece::SnareRimshot)
    ));
}

#[test]
fn invert_roundtrip_restores_original_notes() {
    let gm_to_ad = build_standard_remap_table(
        DrumMapStandard::GeneralMidi,
        DrumMapStandard::AddictiveDrums,
    );
    assert!(gm_to_ad.is_ok());
    let Ok(gm_to_ad) = gm_to_ad else {
        return;
    };
    let ad_to_gm = gm_to_ad.invert();
    assert!(ad_to_gm.is_ok());
    let Ok(ad_to_gm) = ad_to_gm else {
        return;
    };

    let gm_map = canonical_notes(DrumMapStandard::GeneralMidi);
    for &piece in DrumPiece::all() {
        let orig_note_opt = gm_map.get(&piece).copied();
        assert!(orig_note_opt.is_some());
        let Some(orig_note) = orig_note_opt else {
            continue;
        };
        let fwd_res = gm_to_ad.remap_event(sample_event(0, orig_note, 96, 120));
        assert!(matches!(fwd_res, Ok(RemapOutcome::Mapped(_))));
        let Ok(RemapOutcome::Mapped(fwd)) = fwd_res else {
            continue;
        };
        let back_res = ad_to_gm.remap_event(fwd.event);
        assert!(matches!(back_res, Ok(RemapOutcome::Mapped(_))));
        let Ok(RemapOutcome::Mapped(back)) = back_res else {
            continue;
        };
        assert_eq!(back.event.note, orig_note);
        assert_eq!(back.event.velocity, 96);
        assert_eq!(back.piece, Some(piece));
    }
}

#[test]
fn compose_transitive_mapping_matches_two_steps() {
    let gm_to_bfd = build_standard_remap_table(DrumMapStandard::GeneralMidi, DrumMapStandard::Bfd);
    assert!(gm_to_bfd.is_ok());
    let Ok(gm_to_bfd) = gm_to_bfd else {
        return;
    };
    let bfd_to_ad =
        build_standard_remap_table(DrumMapStandard::Bfd, DrumMapStandard::AddictiveDrums);
    assert!(bfd_to_ad.is_ok());
    let Ok(bfd_to_ad) = bfd_to_ad else {
        return;
    };
    let composed = gm_to_bfd.compose(&bfd_to_ad);
    assert!(composed.is_ok());
    let Ok(composed) = composed else {
        return;
    };

    assert_eq!(composed.source_standard, DrumMapStandard::GeneralMidi);
    assert_eq!(composed.target_standard, DrumMapStandard::AddictiveDrums);

    let event = sample_event(240, 42, 88, 120);
    let step1_res = gm_to_bfd.remap_event(event);
    assert!(matches!(step1_res, Ok(RemapOutcome::Mapped(_))));
    let Ok(RemapOutcome::Mapped(step1)) = step1_res else {
        return;
    };
    let step2_res = bfd_to_ad.remap_event(step1.event);
    assert!(matches!(step2_res, Ok(RemapOutcome::Mapped(_))));
    let Ok(RemapOutcome::Mapped(step2)) = step2_res else {
        return;
    };
    let direct_res = composed.remap_event(event);
    assert!(matches!(direct_res, Ok(RemapOutcome::Mapped(_))));
    let Ok(RemapOutcome::Mapped(direct)) = direct_res else {
        return;
    };
    assert_eq!(direct.event.note, step2.event.note);
    assert_eq!(direct.piece, step2.piece);
}

#[test]
fn velocity_curves_behave_as_expected() {
    let linear = VelocityCurveConfig::linear();
    assert_eq!(linear.apply(0), Ok(0));
    assert_eq!(linear.apply(64), Ok(64));
    assert_eq!(linear.apply(127), Ok(127));

    let soft = VelocityCurveConfig::with_kind(VelocityCurveKind::Soft);
    let hard = VelocityCurveConfig::with_kind(VelocityCurveKind::Hard);
    let soft_mid = soft.apply(64);
    let hard_mid = hard.apply(64);
    assert!(soft_mid.is_ok() && hard_mid.is_ok());
    if let (Ok(s), Ok(h)) = (soft_mid, hard_mid) {
        assert!(s > 64);
        assert!(h < 64);
    }

    let fixed = VelocityCurveConfig::with_kind(VelocityCurveKind::Fixed { value: 110 });
    assert_eq!(fixed.apply(0), Ok(0));
    assert_eq!(fixed.apply(30), Ok(110));

    let mut fixed_override_zero = fixed.clone();
    fixed_override_zero.preserve_zero = false;
    assert_eq!(fixed_override_zero.apply(0), Ok(110));

    let piecewise = VelocityCurveConfig::with_kind(VelocityCurveKind::PiecewiseLinear {
        points: vec![(1, 20), (64, 100), (127, 127)],
    });
    assert_eq!(piecewise.apply(1), Ok(20));
    assert_eq!(piecewise.apply(64), Ok(100));
    assert_eq!(piecewise.apply(127), Ok(127));

    let scurve = VelocityCurveConfig::with_kind(VelocityCurveKind::SCurve);
    let s_low = scurve.apply(32);
    let s_high = scurve.apply(96);
    assert!(s_low.is_ok() && s_high.is_ok());
    if let (Ok(lo), Ok(hi)) = (s_low, s_high) {
        assert!(lo < 32);
        assert!(hi > 96);
    }

    let gamma = VelocityCurveConfig::with_kind(VelocityCurveKind::CustomGamma { gamma: 2.0 });
    let g_mid = gamma.apply(64);
    assert!(matches!(g_mid, Ok(v) if v < 40));
}

#[test]
fn velocity_curve_validation_rejects_invalid_configs() {
    let bad_range = VelocityCurveConfig {
        input_min: 90,
        input_max: 40,
        ..VelocityCurveConfig::default()
    };
    assert!(matches!(
        bad_range.validate(),
        Err(DrumMapError::InvalidVelocityRange { min: 90, max: 40 })
    ));

    let bad_gamma = VelocityCurveConfig::with_kind(VelocityCurveKind::CustomGamma { gamma: 9.0 });
    assert!(matches!(
        bad_gamma.validate(),
        Err(DrumMapError::InvalidGamma { .. })
    ));

    let bad_scale = VelocityCurveConfig {
        scale: -1.0,
        ..VelocityCurveConfig::default()
    };
    assert!(matches!(
        bad_scale.validate(),
        Err(DrumMapError::InvalidScale { .. })
    ));

    let bad_offset = VelocityCurveConfig {
        offset: 200,
        ..VelocityCurveConfig::default()
    };
    assert!(matches!(
        bad_offset.validate(),
        Err(DrumMapError::InvalidOffset { offset: 200 })
    ));

    let bad_points = VelocityCurveConfig::with_kind(VelocityCurveKind::PiecewiseLinear {
        points: vec![(50, 50), (40, 80)],
    });
    assert!(matches!(
        bad_points.validate(),
        Err(DrumMapError::InvalidPiecewisePoints { .. })
    ));
}

#[test]
fn unmapped_fallback_policies_cover_all_modes() {
    let mut table = DrumMapTable::new(
        "测试回退表",
        DrumMapStandard::Custom,
        DrumMapStandard::GeneralMidi,
    );
    assert!(
        table
            .insert_entry(DrumNoteEntry::simple(36, 36, DrumPiece::Kick))
            .is_ok()
    );
    assert!(
        table
            .insert_entry(DrumNoteEntry::simple(40, 40, DrumPiece::SnareRimshot))
            .is_ok()
    );

    let unmapped = sample_event(100, 38, 80, 120);

    table.fallback_policy = UnmappedFallbackPolicy::Drop;
    assert_eq!(
        table.remap_event(unmapped),
        Ok(RemapOutcome::Dropped {
            source_note: 38,
            tick: 100
        })
    );

    table.fallback_policy = UnmappedFallbackPolicy::PassThrough;
    assert!(matches!(
        table.remap_event(unmapped),
        Ok(RemapOutcome::Mapped(ref ev))
            if ev.event.note == 38 && ev.resolution == RemapResolution::FallbackPassThrough
    ));

    table.fallback_policy = UnmappedFallbackPolicy::ClampToNearestPiece;
    assert!(matches!(
        table.remap_event(unmapped),
        Ok(RemapOutcome::Mapped(ref ev))
            if ev.event.note == 36
                && ev.resolution == RemapResolution::FallbackNearest { matched_source: 36 }
    ));

    table.fallback_policy = UnmappedFallbackPolicy::RouteToDefaultNote { note: 37 };
    assert!(matches!(
        table.remap_event(unmapped),
        Ok(RemapOutcome::Mapped(ref ev))
            if ev.event.note == 37 && ev.resolution == RemapResolution::FallbackDefaultNote
    ));

    table.fallback_policy = UnmappedFallbackPolicy::RouteToPiece {
        piece: DrumPiece::SnareRimshot,
    };
    assert!(matches!(
        table.remap_event(unmapped),
        Ok(RemapOutcome::Mapped(ref ev))
            if ev.event.note == 40
                && ev.resolution == RemapResolution::FallbackPiece {
                    piece: DrumPiece::SnareRimshot
                }
    ));
}

#[test]
fn batch_remap_report_and_choke_detection() {
    let table_res = build_standard_remap_table(DrumMapStandard::GeneralMidi, DrumMapStandard::Bfd);
    assert!(table_res.is_ok());
    let Ok(mut table) = table_res else {
        return;
    };
    table.fallback_policy = UnmappedFallbackPolicy::Drop;

    let events = [
        sample_event(0, 36, 110, 240),
        sample_event(240, 46, 95, 480),
        sample_event(480, 42, 90, 120),
        sample_event(720, 120, 80, 120),
    ];
    let report_res = table.remap_batch(&events);
    assert!(report_res.is_ok());
    let Ok(report) = report_res else {
        return;
    };
    assert_eq!(report.mapped_count, 3);
    assert_eq!(report.fallback_count, 0);
    assert_eq!(report.dropped_count, 1);
    assert!(report.unmapped_source_notes.contains(&120));
    assert_eq!(report.per_piece_counts.get(&DrumPiece::Kick), Some(&1));

    let chokes = table.detect_choke_events(&report.mapped_events);
    assert_eq!(chokes.len(), 1);
    assert_eq!(chokes[0].tick, 480);
    assert_eq!(chokes[0].choke_group, 1);
    assert_eq!(chokes[0].choked_note, 33);
    assert_eq!(chokes[0].triggering_note, 30);
}

#[test]
fn coverage_report_detects_duplicate_targets_and_missing_pieces() {
    let mut table = DrumMapTable::new(
        "冲突测试",
        DrumMapStandard::Custom,
        DrumMapStandard::GeneralMidi,
    );
    assert!(
        table
            .insert_entry(DrumNoteEntry::simple(36, 36, DrumPiece::Kick))
            .is_ok()
    );
    assert!(
        table
            .insert_entry(DrumNoteEntry::simple(35, 36, DrumPiece::KickAlt))
            .is_ok()
    );

    let cov = table.coverage_report();
    assert_eq!(cov.entry_count, 2);
    assert_eq!(cov.unique_target_notes, 1);
    assert!(cov.duplicate_targets.contains_key(&36));
    assert_eq!(cov.missing_pieces.len(), DrumPiece::all().len() - 2);

    assert_eq!(DrumPiece::Kick.category(), DrumCategory::Kick);
    assert!(DrumPiece::HiHatClosed.is_hihat_group());
    assert!(!DrumPiece::Snare.is_hihat_group());
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let err = DrumMapError::InvalidMidiNote {
        field: "源音高",
        note: 128,
    };
    let msg = err.to_string();
    assert!(msg.contains("超出有效 MIDI 范围"));
    assert!(msg.contains("128"));

    let empty = DrumMapError::EmptyMap;
    assert_eq!(empty.to_string(), "鼓组映射表不能为空");
}
