use super::{
    DiagnosticSeverity, StretchRatioBounds, TimeMappingUnit, WarpAlgorithmProfile, WarpAnchorKind,
    WarpClipRegistry, WarpMapSpec, WarpMarker, WarpOverlimitPolicy, WarpSpecError,
    validate_warp_map, verify_manifest,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn sample_markers(pairs: &[(u64, f64, f64, WarpAnchorKind)]) -> Vec<WarpMarker> {
    pairs
        .iter()
        .map(|&(marker_id, source_pos, target_pos, kind)| WarpMarker {
            marker_id,
            source_pos,
            target_pos,
            kind,
            transient_confidence: 0.9,
            locked: false,
        })
        .collect()
}

fn build_spec(
    clip_id: &str,
    profile: WarpAlgorithmProfile,
    pairs: &[(u64, f64, f64, WarpAnchorKind)],
) -> WarpMapSpec {
    WarpMapSpec {
        clip_id: String::from(clip_id),
        unit: TimeMappingUnit::Beats,
        profile,
        bounds: profile.default_bounds(),
        markers: sample_markers(pairs),
    }
}

#[test]
fn valid_warp_map_round_trips_coordinates() -> Result<(), String> {
    let spec = build_spec(
        "clip_drum_01",
        WarpAlgorithmProfile::TransientBeats,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (2, 2.0, 2.5, WarpAnchorKind::Transient),
            (3, 4.0, 4.5, WarpAnchorKind::ClipEnd),
        ],
    );
    let plan = validate_warp_map(&spec, WarpOverlimitPolicy::Reject).map_err(|e| e.message_zh())?;
    assert_eq!(plan.segments.len(), 2);
    assert_eq!(plan.clamped_segment_count, 0);
    assert!(approx_eq(plan.segments[0].stretch_ratio, 1.25, 1e-9));
    assert!(approx_eq(plan.segments[1].stretch_ratio, 1.0, 1e-9));
    let mapped = plan
        .map_source_to_target(1.0)
        .ok_or_else(|| String::from("源到目标映射失败"))?;
    assert!(approx_eq(mapped, 1.25, 1e-9));
    let back = plan
        .map_target_to_source(mapped)
        .ok_or_else(|| String::from("目标到源映射失败"))?;
    assert!(approx_eq(back, 1.0, 1e-9));
    let local = plan
        .local_stretch_ratio_at_source(3.0)
        .ok_or_else(|| String::from("局部倍率查询失败"))?;
    assert!(approx_eq(local, 1.0, 1e-9));
    Ok(())
}

#[test]
fn rejects_non_monotonic_source_and_target() {
    let bad_src = build_spec(
        "clip_bad_src",
        WarpAlgorithmProfile::TransientBeats,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (2, 3.0, 3.0, WarpAnchorKind::Transient),
            (3, 2.5, 4.0, WarpAnchorKind::ClipEnd),
        ],
    );
    assert!(matches!(
        validate_warp_map(&bad_src, WarpOverlimitPolicy::Reject),
        Err(WarpSpecError::NonMonotonicSource { marker_id: 3, .. })
    ));

    let bad_dst = build_spec(
        "clip_bad_dst",
        WarpAlgorithmProfile::TransientBeats,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (2, 2.0, 3.0, WarpAnchorKind::Transient),
            (3, 4.0, 3.0, WarpAnchorKind::ClipEnd),
        ],
    );
    assert!(matches!(
        validate_warp_map(&bad_dst, WarpOverlimitPolicy::Reject),
        Err(WarpSpecError::NonMonotonicTarget { marker_id: 3, .. })
    ));
}

#[test]
fn rejects_duplicate_id_and_invalid_boundaries() {
    let dup = build_spec(
        "clip_dup",
        WarpAlgorithmProfile::MelodicTones,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (1, 1.0, 1.0, WarpAnchorKind::ClipEnd),
        ],
    );
    assert!(matches!(
        validate_warp_map(&dup, WarpOverlimitPolicy::Reject),
        Err(WarpSpecError::DuplicateMarkerId { marker_id: 1 })
    ));

    let bad_start = build_spec(
        "clip_bad_start",
        WarpAlgorithmProfile::MelodicTones,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::Transient),
            (2, 1.0, 1.0, WarpAnchorKind::ClipEnd),
        ],
    );
    assert!(matches!(
        validate_warp_map(&bad_start, WarpOverlimitPolicy::Reject),
        Err(WarpSpecError::InvalidBoundaryAnchor { .. })
    ));
}

#[test]
fn overlimit_policies_behave_as_specified() -> Result<(), String> {
    let spec = build_spec(
        "clip_over",
        WarpAlgorithmProfile::TransientBeats,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (2, 1.0, 3.5, WarpAnchorKind::Transient),
            (3, 2.0, 4.5, WarpAnchorKind::ClipEnd),
        ],
    );

    assert!(matches!(
        validate_warp_map(&spec, WarpOverlimitPolicy::Reject),
        Err(WarpSpecError::RatioOutOfBounds {
            segment_index: 0,
            ..
        })
    ));

    let clamped = validate_warp_map(&spec, WarpOverlimitPolicy::ClampRatioPreserveStart)
        .map_err(|e| e.message_zh())?;
    assert_eq!(clamped.clamped_segment_count, 1);
    assert!(approx_eq(clamped.segments[0].stretch_ratio, 2.0, 1e-9));
    assert!(approx_eq(clamped.segments[0].target_end, 2.0, 1e-9));
    assert!(approx_eq(clamped.segments[1].target_start, 2.0, 1e-9));
    assert!(approx_eq(clamped.segments[1].target_end, 3.0, 1e-9));

    let kept =
        validate_warp_map(&spec, WarpOverlimitPolicy::FlagAndKeep).map_err(|e| e.message_zh())?;
    assert_eq!(kept.clamped_segment_count, 0);
    assert!(
        kept.diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Critical)
    );
    Ok(())
}

#[test]
fn adjacent_ratio_jump_protection_triggers() {
    let spec = WarpMapSpec {
        clip_id: String::from("clip_jump"),
        unit: TimeMappingUnit::Samples,
        profile: WarpAlgorithmProfile::MelodicTones,
        bounds: StretchRatioBounds {
            min_ratio: 0.5,
            max_ratio: 2.0,
            max_adjacent_jump_ratio: 1.4,
            min_source_span: 10.0,
            min_target_span: 10.0,
            warn_low_ratio: 0.7,
            warn_high_ratio: 1.5,
        },
        markers: sample_markers(&[
            (10, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (11, 100.0, 180.0, WarpAnchorKind::Transient),
            (12, 200.0, 260.0, WarpAnchorKind::ClipEnd),
        ]),
    };
    assert!(matches!(
        validate_warp_map(&spec, WarpOverlimitPolicy::Reject),
        Err(WarpSpecError::AdjacentRatioJumpExceeded {
            segment_index: 1,
            ..
        })
    ));
}

#[test]
fn manifest_export_verify_and_registry_audit() -> Result<(), String> {
    let spec_a = build_spec(
        "clip_a",
        WarpAlgorithmProfile::PolyphonicComplex,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (2, 4.0, 4.0, WarpAnchorKind::ClipEnd),
        ],
    );
    let spec_b = build_spec(
        "clip_b",
        WarpAlgorithmProfile::TextureGranular,
        &[
            (1, 0.0, 0.0, WarpAnchorKind::ClipStart),
            (2, 1.0, 5.0, WarpAnchorKind::ClipEnd),
        ],
    );
    let plan_a =
        validate_warp_map(&spec_a, WarpOverlimitPolicy::Reject).map_err(|e| e.message_zh())?;
    let plan_b =
        validate_warp_map(&spec_b, WarpOverlimitPolicy::FlagAndKeep).map_err(|e| e.message_zh())?;

    let manifest = plan_a.export_manifest();
    let fp = verify_manifest(&manifest).map_err(|e| e.message_zh())?;
    assert_eq!(fp, plan_a.fingerprint_fnv1a64());

    let mut reg = WarpClipRegistry::new();
    reg.register(plan_a.clone()).map_err(|e| e.message_zh())?;
    assert!(matches!(
        reg.register(plan_a),
        Err(WarpSpecError::DuplicateClipRegistration { .. })
    ));
    reg.register(plan_b).map_err(|e| e.message_zh())?;

    let summary = reg.audit_summary();
    assert_eq!(summary.clip_count, 2);
    assert_eq!(summary.total_segment_count, 2);
    assert!(summary.critical_clips.contains("clip_b"));

    let removed = reg.remove("clip_a").map_err(|e| e.message_zh())?;
    assert_eq!(removed.clip_id, "clip_a");
    assert!(reg.get("clip_a").is_none());
    Ok(())
}
