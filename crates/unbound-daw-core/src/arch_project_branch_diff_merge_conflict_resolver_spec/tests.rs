use std::collections::BTreeMap;

use super::{
    AutomationPoint, ClipState, ConflictKind, ConflictResolutionLedger, CurveKind, DiffKind,
    EntityKind, MarkerState, MergeOutcome, MergePolicy, MergeSpecError, PluginSlotState,
    ProjectMeta, ProjectSnapshot, ResolutionChoice, ResolutionStrategy, TrackState,
    apply_resolutions_and_merge, compute_project_diff, three_way_merge,
};

fn sample_base() -> ProjectSnapshot {
    let mut tracks = BTreeMap::new();
    tracks.insert(
        String::from("trk_1"),
        TrackState {
            track_id: String::from("trk_1"),
            name: String::from("主唱"),
            order_index: 0,
            gain_mb: 0,
            pan_permille: 0,
            muted: false,
            solo: false,
            frozen: false,
            armed: false,
            bus_target: Some(String::from("bus_vocal")),
            color_rgb: 0x3366ff,
        },
    );
    tracks.insert(
        String::from("trk_2"),
        TrackState {
            track_id: String::from("trk_2"),
            name: String::from("鼓组"),
            order_index: 1,
            gain_mb: -300,
            pan_permille: 0,
            muted: false,
            solo: false,
            frozen: false,
            armed: false,
            bus_target: None,
            color_rgb: 0xff6633,
        },
    );

    let mut clips = BTreeMap::new();
    clips.insert(
        String::from("clip_1"),
        ClipState {
            clip_id: String::from("clip_1"),
            track_id: String::from("trk_1"),
            name: String::from("主歌人声"),
            start_tick: 0,
            length_tick: 960,
            source_offset_tick: 0,
            gain_mb: 0,
            muted: false,
            media_ref: String::from("audio/vocal_verse.wav"),
            fade_in_tick: 24,
            fade_out_tick: 24,
            pitch_semitones_milli: 0,
        },
    );

    let mut automation_points = BTreeMap::new();
    automation_points.insert(
        String::from("auto_1"),
        AutomationPoint {
            point_id: String::from("auto_1"),
            track_id: String::from("trk_1"),
            param_key: String::from("volume"),
            tick: 480,
            value_micro: 1_000_000,
            curve_kind: CurveKind::Linear,
        },
    );

    let mut markers = BTreeMap::new();
    markers.insert(
        String::from("mk_1"),
        MarkerState {
            marker_id: String::from("mk_1"),
            label: String::from("副歌"),
            tick: 1920,
            color_rgb: 0x00cc88,
            is_loop_bound: false,
        },
    );

    let mut plugin_slots = BTreeMap::new();
    plugin_slots.insert(
        String::from("ps_1"),
        PluginSlotState {
            slot_id: String::from("ps_1"),
            track_id: String::from("trk_1"),
            slot_index: 0,
            plugin_uri: String::from("plugin:eq:pro"),
            bypassed: false,
            preset_hash: 1001,
            param_blob_hash: 2001,
        },
    );

    ProjectSnapshot {
        meta: ProjectMeta {
            project_id: String::from("proj_w252"),
            title: String::from("测试工程"),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            bpm_milli: 120_000,
            time_sig_num: 4,
            time_sig_den: 4,
            author: String::from("测试作者"),
        },
        tracks,
        clips,
        automation_points,
        markers,
        plugin_slots,
    }
}

#[test]
fn diff_detects_added_removed_modified_entities() {
    let base = sample_base();
    let mut target = base.clone();
    target.meta.bpm_milli = 128_000;
    target.tracks.remove("trk_2");
    target.markers.insert(
        String::from("mk_2"),
        MarkerState {
            marker_id: String::from("mk_2"),
            label: String::from("尾奏"),
            tick: 3840,
            color_rgb: 0xffffff,
            is_loop_bound: false,
        },
    );

    let diff = compute_project_diff(&base, &target);
    assert_eq!(diff.stats.added_count, 1);
    assert_eq!(diff.stats.removed_count, 1);
    assert_eq!(diff.stats.modified_count, 1);
    assert!(
        diff.entries
            .iter()
            .any(|e| e.entity_kind == EntityKind::Meta && e.diff_kind == DiffKind::Modified)
    );
    assert!(
        diff.entries
            .iter()
            .any(|e| e.entity_kind == EntityKind::Track
                && e.entity_id == "trk_2"
                && e.diff_kind == DiffKind::Removed)
    );
    assert!(
        diff.entries
            .iter()
            .any(|e| e.entity_kind == EntityKind::Marker
                && e.entity_id == "mk_2"
                && e.diff_kind == DiffKind::Added)
    );
    assert!(diff.format_summary_zh().contains("共检测到 3 项差异"));
}

#[test]
fn three_way_merge_combines_non_overlapping_field_edits_cleanly() {
    let base = sample_base();
    let mut ours = base.clone();
    let mut theirs = base.clone();

    if let Some(t) = ours.tracks.get_mut("trk_1") {
        t.gain_mb = 200;
    }
    if let Some(t) = theirs.tracks.get_mut("trk_1") {
        t.pan_permille = -250;
    }
    theirs.meta.title = String::from("测试工程-修订版");

    let report = match three_way_merge(&base, &ours, &theirs, &MergePolicy::default()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(report.outcome, MergeOutcome::Clean);
    assert_eq!(report.unresolved_count, 0);
    let merged = match report.merged {
        Some(m) => m,
        None => return assert!(false, "期望产出合并快照"),
    };
    assert_eq!(merged.meta.title, "测试工程-修订版");
    let trk = match merged.tracks.get("trk_1") {
        Some(t) => t,
        None => return assert!(false, "期望保留 trk_1"),
    };
    assert_eq!(trk.gain_mb, 200);
    assert_eq!(trk.pan_permille, -250);
}

#[test]
fn three_way_merge_reports_blocking_conflict_and_resolves_with_ledger() {
    let base = sample_base();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    ours.meta.bpm_milli = 124_000;
    theirs.meta.bpm_milli = 132_000;

    let halted = match three_way_merge(&base, &ours, &theirs, &MergePolicy::default()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(halted.outcome, MergeOutcome::HaltedWithConflicts);
    assert_eq!(halted.unresolved_count, 1);
    assert!(halted.merged.is_none());
    assert_eq!(
        halted.conflicts[0].kind,
        ConflictKind::BothModifiedSameField
    );

    let mut ledger = ConflictResolutionLedger::new();
    ledger.record(
        halted.conflicts[0].conflict_id.clone(),
        ResolutionChoice::NumericAverage,
    );

    let resolved = match apply_resolutions_and_merge(
        &base,
        &ours,
        &theirs,
        &MergePolicy::default(),
        &ledger,
    ) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(resolved.outcome, MergeOutcome::MergedWithResolutions);
    assert_eq!(resolved.manual_resolved_count, 1);
    let merged = match resolved.merged {
        Some(m) => m,
        None => return assert!(false, "期望产出消解后快照"),
    };
    assert_eq!(merged.meta.bpm_milli, 128_000);
}

#[test]
fn keep_both_renamed_resolves_dual_added_clip_conflict() {
    let base = sample_base();
    let mut ours = base.clone();
    let mut theirs = base.clone();

    ours.clips.insert(
        String::from("clip_new"),
        ClipState {
            clip_id: String::from("clip_new"),
            track_id: String::from("trk_1"),
            name: String::from("我方和声"),
            start_tick: 1000,
            length_tick: 480,
            source_offset_tick: 0,
            gain_mb: 0,
            muted: false,
            media_ref: String::from("audio/harmony_a.wav"),
            fade_in_tick: 0,
            fade_out_tick: 0,
            pitch_semitones_milli: 0,
        },
    );
    theirs.clips.insert(
        String::from("clip_new"),
        ClipState {
            clip_id: String::from("clip_new"),
            track_id: String::from("trk_1"),
            name: String::from("对方和声"),
            start_tick: 1600,
            length_tick: 480,
            source_offset_tick: 0,
            gain_mb: -100,
            muted: false,
            media_ref: String::from("audio/harmony_b.wav"),
            fade_in_tick: 0,
            fade_out_tick: 0,
            pitch_semitones_milli: 0,
        },
    );

    let policy = MergePolicy {
        default_strategy: ResolutionStrategy::KeepBothWithRename,
        ..MergePolicy::default()
    };

    let report = match three_way_merge(&base, &ours, &theirs, &policy) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(report.outcome, MergeOutcome::AutoMerged);
    let merged = match report.merged {
        Some(m) => m,
        None => return assert!(false, "期望保留双方片段"),
    };
    assert!(merged.clips.contains_key("clip_new"));
    assert!(merged.clips.contains_key("clip_new_theirs"));
}

#[test]
fn detects_clip_overlap_and_plugin_slot_collision() {
    let base = sample_base();
    let mut ours = base.clone();
    let mut theirs = base.clone();

    ours.clips.insert(
        String::from("clip_a"),
        ClipState {
            clip_id: String::from("clip_a"),
            track_id: String::from("trk_2"),
            name: String::from("底鼓A"),
            start_tick: 100,
            length_tick: 400,
            source_offset_tick: 0,
            gain_mb: 0,
            muted: false,
            media_ref: String::from("audio/kick_a.wav"),
            fade_in_tick: 0,
            fade_out_tick: 0,
            pitch_semitones_milli: 0,
        },
    );
    theirs.clips.insert(
        String::from("clip_b"),
        ClipState {
            clip_id: String::from("clip_b"),
            track_id: String::from("trk_2"),
            name: String::from("底鼓B"),
            start_tick: 300,
            length_tick: 400,
            source_offset_tick: 0,
            gain_mb: 0,
            muted: false,
            media_ref: String::from("audio/kick_b.wav"),
            fade_in_tick: 0,
            fade_out_tick: 0,
            pitch_semitones_milli: 0,
        },
    );
    theirs.plugin_slots.insert(
        String::from("ps_2"),
        PluginSlotState {
            slot_id: String::from("ps_2"),
            track_id: String::from("trk_1"),
            slot_index: 0,
            plugin_uri: String::from("plugin:comp:fast"),
            bypassed: false,
            preset_hash: 3003,
            param_blob_hash: 4004,
        },
    );

    let report = match three_way_merge(&base, &ours, &theirs, &MergePolicy::default()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(report.outcome, MergeOutcome::HaltedWithConflicts);
    assert!(
        report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::ClipTimeOverlap)
    );
    assert!(
        report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::PluginSlotCollision)
    );
}

#[test]
fn detects_track_delete_vs_child_edit_conflict() {
    let base = sample_base();
    let mut ours = base.clone();
    let mut theirs = base.clone();

    ours.tracks.remove("trk_2");
    theirs.clips.insert(
        String::from("clip_on_deleted"),
        ClipState {
            clip_id: String::from("clip_on_deleted"),
            track_id: String::from("trk_2"),
            name: String::from("军鼓"),
            start_tick: 0,
            length_tick: 240,
            source_offset_tick: 0,
            gain_mb: 0,
            muted: false,
            media_ref: String::from("audio/snare.wav"),
            fade_in_tick: 0,
            fade_out_tick: 0,
            pitch_semitones_milli: 0,
        },
    );

    let report = match three_way_merge(&base, &ours, &theirs, &MergePolicy::default()) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(report.outcome, MergeOutcome::HaltedWithConflicts);
    assert!(
        report
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::TrackDeleteChildEdit)
    );
}

#[test]
fn validation_rejects_bad_metadata_and_produces_chinese_errors() {
    let mut bad = sample_base();
    bad.meta.sample_rate_hz = 100;
    let err = match bad.validate() {
        Ok(()) => return assert!(false, "期望校验失败"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        MergeSpecError::InvalidSampleRate { rate_hz: 100 }
    ));
    assert!(err.to_string().contains("采样率超出合法范围"));
}
