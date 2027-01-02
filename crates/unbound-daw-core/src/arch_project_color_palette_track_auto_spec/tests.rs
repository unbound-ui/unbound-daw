use super::*;

fn sample_allocator(strategy: AllocationStrategy) -> Option<AutoPaletteAllocator> {
    let spec = ColorPaletteSpec::default_daw_dark();
    let policy = AllocationPolicy {
        strategy,
        ..AllocationPolicy::default()
    };
    AutoPaletteAllocator::new(spec, policy).ok()
}

#[test]
fn hex_color_round_trip_and_errors() {
    let parsed = RgbColor::from_hex("#1A2B3C");
    assert_eq!(parsed, Ok(RgbColor::new(0x1a, 0x2b, 0x3c)));
    assert_eq!(
        parsed.ok().map(RgbColor::to_hex),
        Some("#1A2B3C".to_string())
    );

    let short = RgbColor::from_hex("#f0A");
    assert_eq!(short, Ok(RgbColor::new(255, 0, 170)));

    assert!(RgbColor::from_hex("#12").is_err());
    assert!(RgbColor::from_hex("#ZZZZZZ").is_err());
    assert!(RgbColor::from_hex("12345").is_err());
}

#[test]
fn wcag_contrast_ratio_black_white() {
    let black = RgbColor::new(0, 0, 0);
    let white = RgbColor::new(255, 255, 255);
    let ratio = black.contrast_ratio(white);
    assert!((ratio - 21.0).abs() < 1e-6);
    assert!((black.contrast_ratio(black) - 1.0).abs() < 1e-6);
    assert!(ContrastLevel::AaaNormal.passes(ratio));
    assert!(!ContrastLevel::AaLarge.passes(1.2));
}

#[test]
fn palette_validation_rejects_invalid_specs() {
    let mut spec = ColorPaletteSpec::default_daw_dark();
    assert!(spec.validate().is_ok());

    spec.schema_version = 9;
    assert_eq!(
        spec.validate(),
        Err(PaletteError::UnsupportedSchemaVersion(9))
    );

    spec.schema_version = 1;
    spec.swatches.clear();
    assert_eq!(spec.validate(), Err(PaletteError::EmptyPalette));
}

#[test]
fn add_and_remove_swatch_lifecycle() {
    let mut spec = ColorPaletteSpec::default_daw_dark();
    let extra = PaletteSwatch::new("extra-cyan", "扩展青色", RgbColor::new(40, 200, 210));
    assert!(extra.is_ok());
    if let Ok(sw) = extra {
        let sw = sw.with_category(TrackCategory::Synth).with_tag("bright");
        assert!(spec.add_swatch(sw.clone()).is_ok());
        assert_eq!(
            spec.add_swatch(sw),
            Err(PaletteError::DuplicateSwatchId("extra-cyan".to_string()))
        );
    }
    assert!(spec.remove_swatch("extra-cyan").is_ok());
    assert_eq!(
        spec.remove_swatch("missing-id"),
        Err(PaletteError::UnknownSwatchId("missing-id".to_string()))
    );
}

#[test]
fn category_first_matches_expected_swatch() {
    let alloc = sample_allocator(AllocationStrategy::CategoryFirst);
    assert!(alloc.is_some());
    if let Some(mut alloc) = alloc {
        let req = TrackRequest::new("t-vocal", "主唱", TrackCategory::Vocal);
        assert!(req.is_ok());
        if let Ok(r) = req {
            let res = alloc.assign_track(&r);
            assert!(res.is_ok());
            if let Ok(item) = res {
                assert_eq!(item.swatch_id.as_deref(), Some("vocal-coral"));
                assert!(item.passes_contrast);
            }
        }
        assert_eq!(alloc.usage_summary().get("vocal-coral").copied(), Some(1));
    }
}

#[test]
fn folder_inheritance_and_custom_override() {
    let alloc = sample_allocator(AllocationStrategy::CategoryFirst);
    assert!(alloc.is_some());
    if let Some(mut alloc) = alloc {
        let folder = TrackRequest::new("folder-drums", "鼓组编组", TrackCategory::Folder);
        let child = TrackRequest::new("kick", "底鼓", TrackCategory::Drum)
            .map(|r| r.with_parent("folder-drums"));
        let custom = TrackRequest::new("custom-1", "自定义", TrackCategory::Audio)
            .map(|r| r.with_custom_color(RgbColor::new(90, 90, 90)));

        if let (Ok(f), Ok(c), Ok(cu)) = (folder, child, custom) {
            let fa = alloc.assign_track(&f);
            let ca = alloc.assign_track(&c);
            let cua = alloc.assign_track(&cu);
            assert!(fa.is_ok() && ca.is_ok() && cua.is_ok());
            if let (Ok(fa), Ok(ca), Ok(cua)) = (fa, ca, cua) {
                assert_eq!(ca.swatch_id, fa.swatch_id);
                assert_eq!(ca.reason, "继承父级编组轨道颜色");
                assert_eq!(cua.swatch_id, None);
                assert!(cua.passes_contrast);
            }
        }
    }
}

#[test]
fn batch_allocation_and_audit_report() {
    let alloc = sample_allocator(AllocationStrategy::MaxDistance);
    assert!(alloc.is_some());
    if let Some(mut alloc) = alloc {
        let mut batch = Vec::new();
        for (idx, cat) in [
            TrackCategory::Audio,
            TrackCategory::Midi,
            TrackCategory::Bass,
            TrackCategory::Drum,
            TrackCategory::Vocal,
        ]
        .iter()
        .enumerate()
        {
            if let Ok(req) = TrackRequest::new(&format!("track-{idx}"), cat.label(), *cat) {
                batch.push(req);
            }
        }
        let assigned = alloc.assign_batch(&batch);
        assert!(assigned.is_ok());
        let report = alloc.audit_assignments();
        assert_eq!(report.total_tracks, 5);
        assert_eq!(report.passing_tracks, 5);
        assert_eq!(report.failing_tracks, 0);
        assert!(report.min_contrast >= ContrastLevel::AaNormal.min_ratio());
        assert!(report.adjacent_collisions.is_empty());
    }
}

#[test]
fn duplicate_reassign_and_release_track() {
    let alloc = sample_allocator(AllocationStrategy::RoundRobin);
    assert!(alloc.is_some());
    if let Some(mut alloc) = alloc
        && let Ok(req) = TrackRequest::new("t1", "轨道一", TrackCategory::Audio)
    {
        assert!(alloc.assign_track(&req).is_ok());
        assert_eq!(
            alloc.assign_track(&req),
            Err(PaletteError::DuplicateTrackId("t1".to_string()))
        );
        let pinned = req.clone().with_pinned_swatch("bass-indigo");
        let reassigned = alloc.reassign_track(&pinned);
        assert!(reassigned.is_ok());
        if let Ok(item) = reassigned {
            assert_eq!(item.swatch_id.as_deref(), Some("bass-indigo"));
        }
        assert!(alloc.release_track("t1"));
        assert!(!alloc.release_track("t1"));
    }
}

#[test]
fn deterministic_hash_is_repeatable() {
    let a1 = sample_allocator(AllocationStrategy::DeterministicHash);
    let a2 = sample_allocator(AllocationStrategy::DeterministicHash);
    assert!(a1.is_some() && a2.is_some());
    if let (Some(mut a1), Some(mut a2)) = (a1, a2)
        && let Ok(req) = TrackRequest::new("stable-track", "稳定轨", TrackCategory::Guitar)
    {
        let r1 = a1.assign_track(&req).ok().map(|v| v.swatch_id);
        let r2 = a2.assign_track(&req).ok().map(|v| v.swatch_id);
        assert_eq!(r1, r2);
    }
    assert_eq!(
        deterministic_fnv1a(42, "track-a"),
        deterministic_fnv1a(42, "track-a")
    );
    assert_ne!(
        deterministic_fnv1a(42, "track-a"),
        deterministic_fnv1a(42, "track-b")
    );
}

#[test]
fn fix_failing_contrasts_repairs_manual_entries() {
    let spec = ColorPaletteSpec::default_daw_dark();
    let policy = AllocationPolicy {
        enforce_contrast: false,
        contrast_level: ContrastLevel::AaNormal,
        ..AllocationPolicy::default()
    };
    if let Ok(mut alloc) = AutoPaletteAllocator::new(spec, policy)
        && let Ok(req) = TrackRequest::new("low", "低对比", TrackCategory::Audio)
            .map(|r| r.with_custom_color(RgbColor::new(118, 118, 118)))
    {
        let assigned = alloc.assign_track(&req);
        assert!(assigned.is_ok());
        let fixed = alloc.fix_failing_contrasts();
        assert!(fixed.is_ok());
        let report = alloc.audit_assignments();
        assert_eq!(report.failing_tracks, 0);
    }
}

#[test]
fn error_messages_are_chinese() {
    let err = PaletteError::EmptyPalette.to_string();
    assert!(err.contains("色板"));
    let err = PaletteError::UnknownTrackId("x".to_string()).to_string();
    assert!(err.contains("轨道"));
    let err = PaletteError::InvalidHexColor("bad".to_string()).to_string();
    assert!(err.contains("颜色"));
    assert_eq!(TrackCategory::Master.label(), "主输出轨");
    assert!(TrackCategory::Master.is_structural());
    assert!(!TrackCategory::Vocal.is_structural());
}
