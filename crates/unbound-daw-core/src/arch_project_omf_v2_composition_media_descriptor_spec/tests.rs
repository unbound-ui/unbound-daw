use super::{
    OmfClipFades, OmfCompositionSpec, OmfEditRate, OmfFadeCurveKind, OmfFadeSpec,
    OmfMediaDescriptor, OmfMediaKind, OmfSourceClip, OmfTrackSpec, OmfV2Error, RoundingMode,
    build_audit_digest, evaluate_fade_gain, import_omf_v2_composition,
};
use std::collections::BTreeMap;

fn sample_descriptor(
    mob_id: &str,
    sample_rate_hz: u32,
    total_samples: u64,
    is_embedded: bool,
) -> OmfMediaDescriptor {
    OmfMediaDescriptor {
        mob_id: mob_id.to_string(),
        media_kind: if is_embedded {
            OmfMediaKind::Wav
        } else {
            OmfMediaKind::ExternalReference
        },
        sample_rate_hz,
        bit_depth: 24,
        channels: 2,
        total_samples,
        origin_timecode_units: 0,
        locator_hint: if is_embedded {
            String::new()
        } else {
            "media/external_take_01.wav".to_string()
        },
        is_embedded,
    }
}

fn base_composition() -> OmfCompositionSpec {
    let mut fades = BTreeMap::new();
    fades.insert(
        "clip-a".to_string(),
        OmfClipFades {
            fade_in: Some(OmfFadeSpec {
                kind: OmfFadeCurveKind::EqualPower,
                duration_units: 2,
                curve_tension_bp: 5_000,
            }),
            fade_out: Some(OmfFadeSpec {
                kind: OmfFadeCurveKind::Linear,
                duration_units: 3,
                curve_tension_bp: 5_000,
            }),
        },
    );

    OmfCompositionSpec {
        version_major: 2,
        version_minor: 1,
        composition_name: "主场景对白工程".to_string(),
        edit_rate: OmfEditRate {
            numerator: 24,
            denominator: 1,
        },
        target_sample_rate_hz: 48_000,
        rounding: RoundingMode::NearestHalfUp,
        descriptors: vec![
            sample_descriptor("mob-001", 48_000, 480_000, true),
            sample_descriptor("mob-002", 44_100, 441_000, false),
        ],
        tracks: vec![OmfTrackSpec {
            track_index: 1,
            track_name: "对白轨 1".to_string(),
            channel_count: 2,
            clips: vec![
                OmfSourceClip {
                    clip_id: "clip-a".to_string(),
                    mob_id: "mob-001".to_string(),
                    source_offset_units: 12,
                    length_units: 24,
                    timeline_start_units: 0,
                    slot_index: 0,
                    gain_db_tenths: -30,
                },
                OmfSourceClip {
                    clip_id: "clip-b".to_string(),
                    mob_id: "mob-002".to_string(),
                    source_offset_units: 0,
                    length_units: 48,
                    timeline_start_units: 20,
                    slot_index: 1,
                    gain_db_tenths: 0,
                },
            ],
            fades,
        }],
    }
}

#[test]
fn import_valid_composition_and_crossfade() {
    let spec = base_composition();
    let plan = match import_omf_v2_composition(&spec) {
        Ok(plan) => plan,
        Err(err) => {
            assert!(false, "预期导入成功，但收到错误：{err}");
            return;
        }
    };
    assert_eq!(plan.total_clip_count, 2);
    assert_eq!(plan.total_duration_samples, 136_000);
    assert!(plan.embedded_mob_ids.contains("mob-001"));
    assert!(plan.external_mob_ids.contains("mob-002"));
    assert_eq!(plan.crossfade_pairs.len(), 1);
    let pair = &plan.crossfade_pairs[0];
    assert_eq!(pair.outgoing_clip_id, "clip-a");
    assert_eq!(pair.incoming_clip_id, "clip-b");
    assert_eq!(pair.overlap_samples, 8_000);
    let track = match plan.tracks.get(&1) {
        Some(t) => t,
        None => {
            assert!(false, "缺少轨道 1");
            return;
        }
    };
    assert_eq!(track.clips[0].source_offset_samples, 24_000);
    assert!(!track.clips[0].needs_resample);
    assert!(track.clips[1].needs_resample);
    let digest = build_audit_digest(&plan);
    assert_eq!(digest.get(&1), Some(&2));
}

#[test]
fn reject_unsupported_version() {
    let mut spec = base_composition();
    spec.version_major = 1;
    let err = import_omf_v2_composition(&spec).err();
    assert_eq!(
        err,
        Some(OmfV2Error::UnsupportedVersion { major: 1, minor: 1 })
    );
}

#[test]
fn reject_source_offset_out_of_bounds() {
    let mut spec = base_composition();
    spec.tracks[0].clips[0].source_offset_units = 230;
    let err = import_omf_v2_composition(&spec).err();
    assert!(matches!(
        err,
        Some(OmfV2Error::SourceOffsetOutOfBounds { .. })
    ));
}

#[test]
fn reject_fade_exceeding_clip_length() {
    let mut spec = base_composition();
    spec.tracks[0].fades.insert(
        "clip-a".to_string(),
        OmfClipFades {
            fade_in: Some(OmfFadeSpec {
                kind: OmfFadeCurveKind::SCurve,
                duration_units: 15,
                curve_tension_bp: 5_000,
            }),
            fade_out: Some(OmfFadeSpec {
                kind: OmfFadeCurveKind::CosineHalf,
                duration_units: 12,
                curve_tension_bp: 5_000,
            }),
        },
    );
    let err = import_omf_v2_composition(&spec).err();
    assert!(matches!(
        err,
        Some(OmfV2Error::FadeExceedsClipLength { .. })
    ));
}

#[test]
fn reject_unknown_mob_reference_and_duplicate_clip() {
    let mut spec = base_composition();
    spec.tracks[0].clips[0].mob_id = "mob-missing".to_string();
    assert!(matches!(
        import_omf_v2_composition(&spec).err(),
        Some(OmfV2Error::UnknownMobId { .. })
    ));

    let mut dup_spec = base_composition();
    dup_spec.tracks[0].clips[1].clip_id = "clip-a".to_string();
    assert!(matches!(
        import_omf_v2_composition(&dup_spec).err(),
        Some(OmfV2Error::DuplicateClipId { .. })
    ));
}

#[test]
fn reject_invalid_edit_rate_and_overflow() {
    let bad = OmfEditRate {
        numerator: 0,
        denominator: 1,
    };
    assert!(matches!(
        bad.units_to_samples(10, 48_000, RoundingMode::Floor).err(),
        Some(OmfV2Error::InvalidEditRate { .. })
    ));

    let huge = OmfEditRate {
        numerator: 1,
        denominator: u64::MAX,
    };
    assert!(matches!(
        huge.units_to_samples(u64::MAX, 48_000, RoundingMode::Ceil)
            .err(),
        Some(OmfV2Error::ArithmeticOverflow { .. })
    ));
}

#[test]
fn fade_curves_boundaries_and_monotonicity() {
    let kinds = [
        OmfFadeCurveKind::Linear,
        OmfFadeCurveKind::EqualPower,
        OmfFadeCurveKind::ExponentialIn,
        OmfFadeCurveKind::ExponentialOut,
        OmfFadeCurveKind::SCurve,
        OmfFadeCurveKind::Logarithmic,
        OmfFadeCurveKind::CosineHalf,
    ];
    for kind in kinds {
        let start = evaluate_fade_gain(kind, 0.0, 5_000, false).ok();
        let mid = evaluate_fade_gain(kind, 0.5, 5_000, false).ok();
        let end = evaluate_fade_gain(kind, 1.0, 5_000, false).ok();
        assert_eq!(start, Some(0.0));
        assert_eq!(end, Some(1.0));
        assert!(mid.is_some());
        if let Some(m) = mid {
            assert!(m > 0.0 && m < 1.0);
        }
        let out_start = evaluate_fade_gain(kind, 0.0, 5_000, true).ok();
        let out_end = evaluate_fade_gain(kind, 1.0, 5_000, true).ok();
        assert_eq!(out_start, Some(1.0));
        assert_eq!(out_end, Some(0.0));
    }

    assert!(matches!(
        evaluate_fade_gain(OmfFadeCurveKind::Linear, f64::NAN, 5_000, false).err(),
        Some(OmfV2Error::InvalidFadeNormalizedPos { .. })
    ));
    assert!(matches!(
        evaluate_fade_gain(OmfFadeCurveKind::Linear, 0.5, 10_001, false).err(),
        Some(OmfV2Error::InvalidFadeTension { .. })
    ));
}

#[test]
fn edit_rate_rounding_modes() {
    let rate = OmfEditRate {
        numerator: 3,
        denominator: 1,
    };
    assert_eq!(
        rate.units_to_samples(1, 10_000, RoundingMode::Floor).ok(),
        Some(3_333)
    );
    assert_eq!(
        rate.units_to_samples(1, 10_000, RoundingMode::Ceil).ok(),
        Some(3_334)
    );
    assert_eq!(
        rate.units_to_samples(2, 10_000, RoundingMode::NearestHalfUp)
            .ok(),
        Some(6_667)
    );
}
