use std::collections::BTreeMap;

use super::{
    AudioClipPayload, AudioClipRecord, AutoCreatePolicy, AutomationCurveKind, AutomationLaneId,
    AutomationMergePolicy, AutomationPoint, AutomationSegmentPayload, AutomationSegmentRecord,
    ClipId, ClipboardPackage, ClipboardTrackEntry, ContentKind, LockedTrackPolicy, MidiClipPayload,
    MidiClipRecord, MidiNoteEvent, PackageId, ParameterId, PasteArbitrationMode, PasteOptions,
    PasteRemapError, RemapAction, SampleRange, TimelineState, TrackId, TrackKind, TrackMatchMode,
    UndoJournal, build_paste_plan, execute_paste, rollback_last_paste, rollback_to_transaction,
};

fn sample_range(start: u64, length: u64) -> SampleRange {
    match SampleRange::new(start, length) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "构造合法采样区间失败: {e}");
            SampleRange {
                start: 0,
                length: 1,
            }
        }
    }
}

fn build_mixed_package() -> ClipboardPackage {
    let audio_entry = ClipboardTrackEntry {
        slot_index: 0,
        source_track_id: TrackId(10),
        source_track_name: "主唱单声道".to_string(),
        source_track_kind: TrackKind::AudioMono,
        audio_clips: vec![AudioClipPayload {
            source_clip_id: ClipId(100),
            asset_key: "vocal_take_1.wav".to_string(),
            channels: 1,
            sample_rate_hz: 48_000,
            relative_range: sample_range(0, 48_000),
            gain_milli_db: -300,
            fade_in_samples: 256,
            fade_out_samples: 512,
        }],
        midi_clips: Vec::new(),
        automation_segments: vec![AutomationSegmentPayload {
            source_lane_id: AutomationLaneId(1),
            parameter_id: ParameterId(7),
            parameter_name: "音量".to_string(),
            relative_range: sample_range(0, 48_000),
            points: vec![
                AutomationPoint {
                    offset_samples: 0,
                    value_milli: 0,
                    curve_kind: AutomationCurveKind::Linear,
                },
                AutomationPoint {
                    offset_samples: 24_000,
                    value_milli: 500,
                    curve_kind: AutomationCurveKind::Smooth,
                },
            ],
        }],
    };
    let midi_entry = ClipboardTrackEntry {
        slot_index: 1,
        source_track_id: TrackId(11),
        source_track_name: "合成器主奏".to_string(),
        source_track_kind: TrackKind::MidiInstrument,
        audio_clips: Vec::new(),
        midi_clips: vec![MidiClipPayload {
            source_clip_id: ClipId(200),
            relative_range: sample_range(0, 48_000),
            transpose_semitones: 0,
            notes: vec![MidiNoteEvent {
                offset_samples: 0,
                duration_samples: 12_000,
                pitch: 60,
                velocity: 100,
                channel: 0,
            }],
        }],
        automation_segments: Vec::new(),
    };
    match ClipboardPackage::build(PackageId(1), 48_000, 0, vec![audio_entry, midi_entry]) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "构建混合剪贴板包失败: {e}");
            ClipboardPackage {
                package_id: PackageId(0),
                origin_sample_rate_hz: 48_000,
                anchor_sample: 0,
                entries: Vec::new(),
                checksum_fnv64: 0,
            }
        }
    }
}

#[test]
fn test_mixed_package_checksum_and_validation() {
    let mut pkg = build_mixed_package();
    assert_eq!(pkg.entries.len(), 2);
    assert!(pkg.verify_checksum().is_ok());
    assert_eq!(pkg.total_span(), Ok(48_000));

    let mut kinds = pkg.entries[0].content_kinds();
    assert!(kinds.contains(&ContentKind::Audio));
    assert!(kinds.contains(&ContentKind::Automation));
    assert!(!kinds.contains(&ContentKind::Midi));
    kinds = pkg.entries[1].content_kinds();
    assert!(kinds.contains(&ContentKind::Midi));

    pkg.entries[0].audio_clips[0].gain_milli_db = 999;
    let err = pkg.verify_checksum();
    assert!(matches!(err, Err(PasteRemapError::ChecksumMismatch { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("校验和"));
    }

    let empty = ClipboardPackage::build(PackageId(2), 48_000, 0, Vec::new());
    assert_eq!(empty, Err(PasteRemapError::EmptyPackage));
}

#[test]
fn test_compatible_remap_and_auto_create_missing_track() {
    let Ok(mut timeline) = TimelineState::new(48_000) else {
        assert!(false, "初始化时间轴失败");
        return;
    };
    let Ok(stereo_tid) = timeline.add_track("目标立体声轨".to_string(), TrackKind::AudioStereo)
    else {
        assert!(false, "添加目标立体声轨失败");
        return;
    };
    let pkg = build_mixed_package();

    let mut opts = PasteOptions::default_at(stereo_tid, 10_000);
    opts.match_mode = TrackMatchMode::StrictKindOnly;
    opts.auto_create = AutoCreatePolicy::Forbid;
    let strict_err = build_paste_plan(&timeline, &pkg, &opts);
    assert!(matches!(
        strict_err,
        Err(PasteRemapError::NoMatchingTrackAutoCreateForbidden { .. })
    ));

    opts.match_mode = TrackMatchMode::CompatibleFallback;
    opts.auto_create = AutoCreatePolicy::CreateMissingOnly;
    let Ok(plan) = build_paste_plan(&timeline, &pkg, &opts) else {
        assert!(false, "构建兼容重映射计划失败");
        return;
    };
    assert_eq!(plan.new_tracks_needed, 1);
    assert!(matches!(
        &plan.track_mappings[0].action,
        RemapAction::MatchedExisting {
            target_track_id,
            compatible_conversion: true,
            ..
        } if *target_track_id == stereo_tid
    ));
    assert!(matches!(
        &plan.track_mappings[1].action,
        RemapAction::CreateNew {
            planned_kind: TrackKind::MidiInstrument,
            ..
        }
    ));
    assert!(!plan.warnings_zh.is_empty());

    let mut journal = UndoJournal::new(16);
    let Ok(report) = execute_paste(&mut timeline, &pkg, &opts, &mut journal) else {
        assert!(false, "执行混合粘贴失败");
        return;
    };
    assert_eq!(report.created_track_ids.len(), 1);
    assert_eq!(report.inserted_audio_clips, 1);
    assert_eq!(report.inserted_midi_clips, 1);
    assert_eq!(report.inserted_automation_segments, 1);
    assert_eq!(timeline.track_order.len(), 2);
}

#[test]
fn test_locked_track_policies() {
    let Ok(mut timeline) = TimelineState::new(48_000) else {
        assert!(false, "初始化时间轴失败");
        return;
    };
    let Ok(t_audio) = timeline.add_track("锁定音频轨".to_string(), TrackKind::AudioMono)
    else {
        assert!(false, "添加音频轨失败");
        return;
    };
    if let Some(t) = timeline.tracks.get_mut(&t_audio) {
        t.locked = true;
    }
    let Ok(t_midi) = timeline.add_track("MIDI轨".to_string(), TrackKind::MidiInstrument) else {
        assert!(false, "添加 MIDI 轨失败");
        return;
    };
    let pkg = build_mixed_package();

    let mut opts = PasteOptions::default_at(t_audio, 0);
    opts.explicit_remap = BTreeMap::from([(TrackId(10), t_audio), (TrackId(11), t_midi)]);
    opts.locked_policy = LockedTrackPolicy::ErrorOnLocked;
    assert!(matches!(
        build_paste_plan(&timeline, &pkg, &opts),
        Err(PasteRemapError::TargetTrackLocked { .. })
    ));

    opts.locked_policy = LockedTrackPolicy::SkipLockedEntry;
    let Ok(skip_plan) = build_paste_plan(&timeline, &pkg, &opts) else {
        assert!(false, "跳过锁定策略规划失败");
        return;
    };
    assert!(matches!(
        skip_plan.track_mappings[0].action,
        RemapAction::SkippedLocked { .. }
    ));

    opts.locked_policy = LockedTrackPolicy::RedirectToNewTrack;
    let Ok(redir_plan) = build_paste_plan(&timeline, &pkg, &opts) else {
        assert!(false, "重定向锁定策略规划失败");
        return;
    };
    assert_eq!(redir_plan.new_tracks_needed, 1);
    assert!(matches!(
        redir_plan.track_mappings[0].action,
        RemapAction::CreateNew { .. }
    ));
}

#[test]
fn test_overwrite_split_arbitration_and_rollback() {
    let Ok(mut timeline) = TimelineState::new(48_000) else {
        assert!(false, "初始化时间轴失败");
        return;
    };
    let Ok(t_audio) = timeline.add_track("主唱".to_string(), TrackKind::AudioMono) else {
        assert!(false, "添加轨道失败");
        return;
    };
    let Ok(t_midi) = timeline.add_track("合成器".to_string(), TrackKind::MidiInstrument) else {
        assert!(false, "添加 MIDI 轨失败");
        return;
    };
    let Ok(existing_cid) = timeline.allocate_clip_id() else {
        assert!(false, "分配片段 ID 失败");
        return;
    };
    if let Some(t) = timeline.tracks.get_mut(&t_audio) {
        t.audio_clips.insert(
            existing_cid,
            AudioClipRecord {
                id: existing_cid,
                asset_key: "base_bg.wav".to_string(),
                channels: 1,
                sample_rate_hz: 48_000,
                range: sample_range(0, 120_000),
                gain_milli_db: 0,
                fade_in_samples: 100,
                fade_out_samples: 100,
            },
        );
    }
    let before_fp = timeline.fingerprint();

    let pkg = build_mixed_package();
    let mut opts = PasteOptions::default_at(t_audio, 24_000);
    opts.explicit_remap = BTreeMap::from([(TrackId(10), t_audio), (TrackId(11), t_midi)]);
    opts.arbitration = PasteArbitrationMode::Overwrite;

    let mut journal = UndoJournal::new(10);
    let Ok(report) = execute_paste(&mut timeline, &pkg, &opts, &mut journal) else {
        assert!(false, "执行覆盖粘贴失败");
        return;
    };
    assert_eq!(report.before_fingerprint, before_fp);
    assert_ne!(report.after_fingerprint, before_fp);
    assert!(!report.conflicts.is_empty());

    if let Some(t) = timeline.tracks.get(&t_audio) {
        assert_eq!(t.audio_clips.len(), 3);
    }

    let Ok(rolled_tx) = rollback_last_paste(&mut timeline, &mut journal) else {
        assert!(false, "回滚粘贴事务失败");
        return;
    };
    assert_eq!(rolled_tx, report.tx_id);
    assert_eq!(timeline.fingerprint(), before_fp);
    assert!(journal.is_empty());
}

#[test]
fn test_insert_ripple_and_blend_merge_arbitration() {
    let Ok(mut timeline) = TimelineState::new(48_000) else {
        assert!(false, "初始化时间轴失败");
        return;
    };
    let Ok(t_audio) = timeline.add_track("主唱".to_string(), TrackKind::AudioMono) else {
        assert!(false, "添加音频轨失败");
        return;
    };
    let Ok(t_midi) = timeline.add_track("合成器".to_string(), TrackKind::MidiInstrument) else {
        assert!(false, "添加 MIDI 轨失败");
        return;
    };
    let Ok(cid_a) = timeline.allocate_clip_id() else {
        assert!(false, "分配片段失败");
        return;
    };
    let Ok(cid_m) = timeline.allocate_clip_id() else {
        assert!(false, "分配 MIDI 片段失败");
        return;
    };
    let Ok(lid_a) = timeline.allocate_lane_id() else {
        assert!(false, "分配自动化泳道失败");
        return;
    };
    if let Some(t) = timeline.tracks.get_mut(&t_audio) {
        t.audio_clips.insert(
            cid_a,
            AudioClipRecord {
                id: cid_a,
                asset_key: "after.wav".to_string(),
                channels: 1,
                sample_rate_hz: 48_000,
                range: sample_range(24_000, 10_000),
                gain_milli_db: 0,
                fade_in_samples: 0,
                fade_out_samples: 0,
            },
        );
        t.automation_segments.insert(
            lid_a,
            AutomationSegmentRecord {
                id: lid_a,
                parameter_id: ParameterId(7),
                parameter_name: "音量".to_string(),
                range: sample_range(0, 48_000),
                points: vec![
                    AutomationPoint {
                        offset_samples: 0,
                        value_milli: 200,
                        curve_kind: AutomationCurveKind::Step,
                    },
                    AutomationPoint {
                        offset_samples: 12_000,
                        value_milli: 300,
                        curve_kind: AutomationCurveKind::Linear,
                    },
                ],
            },
        );
    }
    if let Some(t) = timeline.tracks.get_mut(&t_midi) {
        t.midi_clips.insert(
            cid_m,
            MidiClipRecord {
                id: cid_m,
                range: sample_range(24_000, 12_000),
                transpose_semitones: 0,
                notes: Vec::new(),
            },
        );
    }

    let fp0 = timeline.fingerprint();
    let pkg = build_mixed_package();
    let mut journal = UndoJournal::new(10);

    let mut ripple_opts = PasteOptions::default_at(t_audio, 0);
    ripple_opts.explicit_remap = BTreeMap::from([(TrackId(10), t_audio), (TrackId(11), t_midi)]);
    ripple_opts.arbitration = PasteArbitrationMode::InsertRipple;
    let Ok(r1) = execute_paste(&mut timeline, &pkg, &ripple_opts, &mut journal) else {
        assert!(false, "执行波纹插入失败");
        return;
    };
    if let Some(t) = timeline.tracks.get(&t_audio) {
        let shifted = t.audio_clips.get(&cid_a);
        assert_eq!(shifted.map(|c| c.range.start), Some(72_000));
    }
    if let Some(t) = timeline.tracks.get(&t_midi) {
        let shifted = t.midi_clips.get(&cid_m);
        assert_eq!(shifted.map(|c| c.range.start), Some(72_000));
    }

    let mut blend_opts = PasteOptions::default_at(t_audio, 0);
    blend_opts.explicit_remap = BTreeMap::from([(TrackId(10), t_audio), (TrackId(11), t_midi)]);
    blend_opts.arbitration = PasteArbitrationMode::BlendMerge;
    blend_opts.automation_merge = AutomationMergePolicy::PreferIncomingOnSameOffset;
    let Ok(r2) = execute_paste(&mut timeline, &pkg, &blend_opts, &mut journal) else {
        assert!(false, "执行混合合并失败");
        return;
    };
    assert_eq!(journal.len(), 2);
    assert_ne!(r1.tx_id, r2.tx_id);

    let Ok(steps) = rollback_to_transaction(&mut timeline, &mut journal, r1.tx_id) else {
        assert!(false, "批量回滚失败");
        return;
    };
    assert_eq!(steps, 2);
    assert_eq!(timeline.fingerprint(), fp0);
    assert_eq!(
        rollback_last_paste(&mut timeline, &mut journal),
        Err(PasteRemapError::UndoStackEmpty)
    );
}
