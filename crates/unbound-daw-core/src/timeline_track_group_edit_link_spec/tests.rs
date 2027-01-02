use std::collections::{BTreeMap, BTreeSet};

use super::{
    ClipId, ClipTrimWindow, EditLinkFeature, EditLinkRegistry, EditLinkSpecError, GroupTrimRequest,
    PhaseLockMode, TrackEditGroupSpec, TrackGroupId, TrackGroupMember, TrackId, TrimEdge,
    compute_phase_drift, is_phase_locked, plan_group_trim, validate_clip_window,
    validate_group_spec,
};

fn build_drum_group() -> TrackEditGroupSpec {
    let mut linked_features = BTreeSet::new();
    linked_features.insert(EditLinkFeature::Selection);
    linked_features.insert(EditLinkFeature::Trim);
    linked_features.insert(EditLinkFeature::PhaseLock);

    let mut members = BTreeMap::new();
    members.insert(
        TrackId(1),
        TrackGroupMember {
            track_id: TrackId(1),
            is_guide: true,
            phase_offset_samples: 0,
            mute_locked: true,
        },
    );
    members.insert(
        TrackId(2),
        TrackGroupMember {
            track_id: TrackId(2),
            is_guide: false,
            phase_offset_samples: 12,
            mute_locked: true,
        },
    );

    TrackEditGroupSpec {
        group_id: TrackGroupId(10),
        name: String::from("鼓组录音编组"),
        enabled: true,
        phase_lock: PhaseLockMode::TransientAligned,
        max_phase_drift_samples: 4,
        linked_features,
        members,
    }
}

fn build_clips(track2_phase_offset: i64) -> BTreeMap<TrackId, ClipTrimWindow> {
    let mut clips = BTreeMap::new();
    clips.insert(
        TrackId(1),
        ClipTrimWindow {
            clip_id: ClipId(101),
            track_id: TrackId(1),
            start_sample: 1000,
            end_sample: 5000,
            source_length_samples: 10_000,
            source_offset_samples: 500,
            fade_in_samples: 100,
            fade_out_samples: 100,
            phase_offset_samples: 0,
        },
    );
    clips.insert(
        TrackId(2),
        ClipTrimWindow {
            clip_id: ClipId(102),
            track_id: TrackId(2),
            start_sample: 1000,
            end_sample: 5000,
            source_length_samples: 10_000,
            source_offset_samples: 500,
            fade_in_samples: 100,
            fade_out_samples: 100,
            phase_offset_samples: track2_phase_offset,
        },
    );
    clips
}

#[test]
fn validate_group_accepts_valid_transient_aligned_spec() {
    let spec = build_drum_group();
    assert!(validate_group_spec(&spec).is_ok());
    assert!(is_phase_locked(&spec));
}

#[test]
fn validate_group_rejects_empty_name_and_few_members() {
    let mut spec = build_drum_group();
    spec.name = String::from("   ");
    assert_eq!(
        validate_group_spec(&spec),
        Err(EditLinkSpecError::EmptyGroupName {
            group_id: TrackGroupId(10),
        })
    );

    let mut small = build_drum_group();
    small.members.remove(&TrackId(2));
    assert_eq!(
        validate_group_spec(&small),
        Err(EditLinkSpecError::InsufficientMembers {
            group_id: TrackGroupId(10),
            count: 1,
        })
    );
}

#[test]
fn validate_group_rejects_missing_or_multiple_guide_tracks() {
    let mut missing = build_drum_group();
    if let Some(m) = missing.members.get_mut(&TrackId(1)) {
        m.is_guide = false;
    }
    assert_eq!(
        validate_group_spec(&missing),
        Err(EditLinkSpecError::MissingGuideTrack {
            group_id: TrackGroupId(10),
        })
    );

    let mut multi = build_drum_group();
    if let Some(m) = multi.members.get_mut(&TrackId(2)) {
        m.is_guide = true;
    }
    assert_eq!(
        validate_group_spec(&multi),
        Err(EditLinkSpecError::MultipleGuideTracks {
            group_id: TrackGroupId(10),
        })
    );
}

#[test]
fn validate_group_rejects_key_mismatch_and_drift_limit() {
    let mut mismatch = build_drum_group();
    if let Some(m) = mismatch.members.get_mut(&TrackId(2)) {
        m.track_id = TrackId(99);
    }
    assert_eq!(
        validate_group_spec(&mismatch),
        Err(EditLinkSpecError::MemberKeyMismatch {
            group_id: TrackGroupId(10),
            key: TrackId(2),
            actual: TrackId(99),
        })
    );

    let mut excessive = build_drum_group();
    excessive.phase_lock = PhaseLockMode::SampleAccurate;
    excessive.max_phase_drift_samples = 48_001;
    assert_eq!(
        validate_group_spec(&excessive),
        Err(EditLinkSpecError::ExcessivePhaseDriftLimit {
            group_id: TrackGroupId(10),
            limit: 48_001,
        })
    );
}

#[test]
fn validate_clip_checks_bounds_and_fades() {
    let bad_window = ClipTrimWindow {
        clip_id: ClipId(1),
        track_id: TrackId(1),
        start_sample: 200,
        end_sample: 200,
        source_length_samples: 1000,
        source_offset_samples: 0,
        fade_in_samples: 0,
        fade_out_samples: 0,
        phase_offset_samples: 0,
    };
    assert_eq!(
        validate_clip_window(&bad_window),
        Err(EditLinkSpecError::InvalidClipWindow {
            clip_id: ClipId(1),
            start: 200,
            end: 200,
        })
    );

    let over_src = ClipTrimWindow {
        clip_id: ClipId(2),
        track_id: TrackId(1),
        start_sample: 0,
        end_sample: 800,
        source_length_samples: 1000,
        source_offset_samples: 300,
        fade_in_samples: 0,
        fade_out_samples: 0,
        phase_offset_samples: 0,
    };
    assert_eq!(
        validate_clip_window(&over_src),
        Err(EditLinkSpecError::SourceBoundsExceeded {
            clip_id: ClipId(2),
            needed: 1100,
            available: 1000,
        })
    );

    let over_fade = ClipTrimWindow {
        clip_id: ClipId(3),
        track_id: TrackId(1),
        start_sample: 0,
        end_sample: 100,
        source_length_samples: 1000,
        source_offset_samples: 0,
        fade_in_samples: 60,
        fade_out_samples: 50,
        phase_offset_samples: 0,
    };
    assert_eq!(
        validate_clip_window(&over_fade),
        Err(EditLinkSpecError::FadeExceedsClipLength {
            clip_id: ClipId(3),
            fade_total: 110,
            length: 100,
        })
    );
}

#[test]
fn plan_group_trim_left_and_right_with_phase_lock() {
    let spec = build_drum_group();
    let clips = build_clips(15);
    let left_req = GroupTrimRequest {
        group_id: TrackGroupId(10),
        anchor_track_id: TrackId(1),
        edge: TrimEdge::Left,
        delta_samples: 200,
        bypass_link: false,
    };
    let left_plan = plan_group_trim(&spec, &left_req, &clips);
    assert!(left_plan.is_ok());
    if let Ok(plan) = left_plan {
        assert!(plan.phase_locked);
        assert_eq!(plan.entries.len(), 2);
        assert_eq!(plan.entries[0].next_start_sample, 1200);
        assert_eq!(plan.entries[0].next_source_offset_samples, 700);
        assert_eq!(plan.entries[1].phase_drift_samples, 3);
    }

    let right_req = GroupTrimRequest {
        group_id: TrackGroupId(10),
        anchor_track_id: TrackId(1),
        edge: TrimEdge::Right,
        delta_samples: -500,
        bypass_link: false,
    };
    let right_plan = plan_group_trim(&spec, &right_req, &clips);
    assert!(right_plan.is_ok());
    if let Ok(plan) = right_plan {
        assert_eq!(plan.entries[0].next_end_sample, 4500);
        assert_eq!(plan.entries[1].next_end_sample, 4500);
    }
}

#[test]
fn plan_group_trim_rejects_excessive_phase_drift() {
    let spec = build_drum_group();
    let clips = build_clips(30);
    let req = GroupTrimRequest {
        group_id: TrackGroupId(10),
        anchor_track_id: TrackId(1),
        edge: TrimEdge::Left,
        delta_samples: 100,
        bypass_link: false,
    };
    assert_eq!(
        plan_group_trim(&spec, &req, &clips),
        Err(EditLinkSpecError::PhaseLockDriftExceeded {
            group_id: TrackGroupId(10),
            track_id: TrackId(2),
            drift: 18,
            limit: 4,
        })
    );
}

#[test]
fn bypass_link_edits_only_anchor_track() {
    let spec = build_drum_group();
    let clips = build_clips(30);
    let req = GroupTrimRequest {
        group_id: TrackGroupId(10),
        anchor_track_id: TrackId(1),
        edge: TrimEdge::Right,
        delta_samples: 250,
        bypass_link: true,
    };
    let plan = plan_group_trim(&spec, &req, &clips);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(!p.phase_locked);
        assert_eq!(p.entries.len(), 1);
        assert_eq!(p.entries[0].track_id, TrackId(1));
        assert_eq!(p.entries[0].next_end_sample, 5250);
    }
}

#[test]
fn registry_register_lookup_and_error_text_in_chinese() {
    let mut registry = EditLinkRegistry::new();
    let spec = build_drum_group();
    assert!(registry.register(spec.clone()).is_ok());
    assert_eq!(registry.groups().len(), 1);
    assert_eq!(
        registry.groups_for_track(TrackId(2)),
        vec![TrackGroupId(10)]
    );
    assert!(registry.get(TrackGroupId(10)).is_some());

    let clips = build_clips(12);
    let req = GroupTrimRequest {
        group_id: TrackGroupId(10),
        anchor_track_id: TrackId(1),
        edge: TrimEdge::Left,
        delta_samples: -100,
        bypass_link: false,
    };
    assert!(registry.plan_trim(&req, &clips).is_ok());

    let removed = registry.remove(TrackGroupId(10));
    assert_eq!(removed, Some(spec));
    assert_eq!(compute_phase_drift(10, 25, 12), Some(3));

    let err_text = EditLinkSpecError::PhaseLockDriftExceeded {
        group_id: TrackGroupId(10),
        track_id: TrackId(2),
        drift: 8,
        limit: 4,
    }
    .to_string();
    assert!(err_text.contains("相位偏移"));
}
