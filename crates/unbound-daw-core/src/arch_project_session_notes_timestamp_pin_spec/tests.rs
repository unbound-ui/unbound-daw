use std::collections::BTreeSet;

use super::{
    AnchorKind, DiffChangeKind, DiffSubject, NewAnnotationRequest, NewPinRequest, NewTodoRequest,
    NotebookFilter, PinCategory, PinSeverity, SessionNotesError, SessionNotesNotebook,
    TimestampAnchor, TodoPriority, TodoStatus,
};

fn tags_of(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn tracks_of(items: &[u64]) -> BTreeSet<u64> {
    items.iter().copied().collect()
}

#[test]
fn anchor_constructors_and_timecode_formatting() -> Result<(), SessionNotesError> {
    let single = TimestampAnchor::at_sample(4_006_848, 48_000)?;
    assert_eq!(single.kind, AnchorKind::SampleFrame);
    assert_eq!(single.position_ms(), 83_476);
    assert_eq!(single.duration_ms(), 0);
    assert_eq!(single.format_mmss_ms(), "01:23.476");

    let range = TimestampAnchor::sample_range(48_000, 192_000, 48_000)?;
    assert_eq!(range.kind, AnchorKind::TimecodeRange);
    assert_eq!(range.duration_samples(), 144_000);
    assert_eq!(range.duration_ms(), 3_000);

    let bar_beat = TimestampAnchor::at_bar_beat(96_000, 48_000, 5, 2, 480)?;
    assert_eq!(bar_beat.kind, AnchorKind::BarBeatTick);
    assert_eq!(bar_beat.bar, Some(5));
    assert_eq!(bar_beat.beat, Some(2));
    assert_eq!(bar_beat.tick, Some(480));

    let shifted = range.relocate_by_offset(48_000)?;
    assert_eq!(shifted.sample_frame, 96_000);
    assert_eq!(shifted.end_sample_frame, Some(240_000));
    assert!(range.overlaps(&shifted));

    let underflow = TimestampAnchor::at_sample(100, 48_000)?.relocate_by_offset(-200);
    assert_eq!(underflow, Err(SessionNotesError::SamplePositionOverflow));
    Ok(())
}

#[test]
fn anchor_validation_rejects_invalid_inputs() {
    assert_eq!(
        TimestampAnchor::at_sample(0, 4_000),
        Err(SessionNotesError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    );
    assert_eq!(
        TimestampAnchor::sample_range(200, 100, 48_000),
        Err(SessionNotesError::InvalidRange {
            start_sample: 200,
            end_sample: 100
        })
    );
    assert!(matches!(
        TimestampAnchor::at_bar_beat(0, 48_000, 0, 1, 0),
        Err(SessionNotesError::InvalidBeatPosition { .. })
    ));
    assert!(matches!(
        TimestampAnchor::at_bar_beat(0, 48_000, 1, 0, 0),
        Err(SessionNotesError::InvalidBeatPosition { .. })
    ));
    assert!(matches!(
        TimestampAnchor::at_bar_beat(0, 48_000, 1, 1, 960),
        Err(SessionNotesError::InvalidBeatPosition { .. })
    ));
}

#[test]
fn pin_lifecycle_and_timeline_ordering() -> Result<(), SessionNotesError> {
    let mut nb = SessionNotesNotebook::new("夜航母带工程")?;
    assert_eq!(nb.project_name(), "夜航母带工程");

    nb.add_pin(NewPinRequest {
        id: 2,
        title: "副歌高频毛刺".to_string(),
        body: "3.2kHz 需要动态衰减".to_string(),
        author: "林工".to_string(),
        anchor: TimestampAnchor::at_sample(240_000, 48_000)?,
        track_ids: tracks_of(&[10, 12]),
        category: PinCategory::MixIssue,
        severity: PinSeverity::Major,
        tags: tags_of(&["人声", "齿音"]),
        created_at_epoch_sec: 1_700_000_010,
    })?;
    nb.add_pin(NewPinRequest {
        id: 1,
        title: "前奏底噪检查".to_string(),
        body: "开头一秒有轻微信噪".to_string(),
        author: "陈工".to_string(),
        anchor: TimestampAnchor::at_sample(48_000, 48_000)?,
        track_ids: tracks_of(&[10]),
        category: PinCategory::VocalEdit,
        severity: PinSeverity::Minor,
        tags: tags_of(&["底噪"]),
        created_at_epoch_sec: 1_700_000_005,
    })?;
    nb.add_pin(NewPinRequest {
        id: 3,
        title: "已归档旧锚点".to_string(),
        body: "确认无需处理".to_string(),
        author: "林工".to_string(),
        anchor: TimestampAnchor::at_sample(96_000, 48_000)?,
        track_ids: tracks_of(&[20]),
        category: PinCategory::Reference,
        severity: PinSeverity::Info,
        tags: BTreeSet::new(),
        created_at_epoch_sec: 1_700_000_020,
    })?;

    assert_eq!(
        nb.add_pin(NewPinRequest {
            id: 2,
            title: "重复".to_string(),
            body: String::new(),
            author: "林工".to_string(),
            anchor: TimestampAnchor::at_sample(0, 48_000)?,
            track_ids: BTreeSet::new(),
            category: PinCategory::MixIssue,
            severity: PinSeverity::Info,
            tags: BTreeSet::new(),
            created_at_epoch_sec: 1_700_000_030,
        }),
        Err(SessionNotesError::DuplicatePinId { pin_id: 2 })
    );

    nb.archive_pin(3, 1_700_000_040)?;
    nb.resolve_pin(1, true, 1_700_000_045)?;
    nb.update_pin_anchor(
        2,
        TimestampAnchor::at_sample(288_000, 48_000)?,
        1_700_000_050,
    )?;

    let updated = nb.get_pin(2);
    assert!(matches!(updated, Some(p) if p.revision == 2 && p.anchor.position_ms() == 6_000));

    let timeline = nb.build_timeline();
    assert_eq!(timeline.len(), 2);
    assert_eq!(timeline[0].pin_id, 1);
    assert_eq!(timeline[1].pin_id, 2);

    let in_range = nb.pins_in_time_range(1_500, 6_500, false);
    assert_eq!(in_range.len(), 1);
    assert_eq!(in_range[0].id, 2);

    let filtered = nb.search_pins(&NotebookFilter {
        category: Some(PinCategory::MixIssue),
        min_severity: Some(PinSeverity::Major),
        track_id: Some(10),
        required_tags: tags_of(&["齿音"]),
        include_resolved: false,
        include_archived: false,
    });
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, 2);
    Ok(())
}

#[test]
fn todo_dependencies_cycle_detection_and_status_machine() -> Result<(), SessionNotesError> {
    let mut nb = SessionNotesNotebook::new("混音待办测试")?;
    nb.add_pin(NewPinRequest {
        id: 10,
        title: "低频浑浊".to_string(),
        body: "贝斯与底鼓 80Hz 冲突".to_string(),
        author: "张工".to_string(),
        anchor: TimestampAnchor::sample_range(0, 144_000, 48_000)?,
        track_ids: tracks_of(&[1, 2]),
        category: PinCategory::MixIssue,
        severity: PinSeverity::Blocker,
        tags: tags_of(&["低频"]),
        created_at_epoch_sec: 100,
    })?;

    nb.add_todo(NewTodoRequest {
        id: 101,
        title: "高通清理吉他低频".to_string(),
        detail: "100Hz 12dB/oct".to_string(),
        assignee: Some("小李".to_string()),
        pin_id: Some(10),
        track_ids: tracks_of(&[3]),
        depends_on: BTreeSet::new(),
        priority: TodoPriority::High,
        tags: tags_of(&["均衡"]),
        due_epoch_sec: Some(500),
        created_at_epoch_sec: 110,
    })?;
    nb.add_todo(NewTodoRequest {
        id: 102,
        title: "设置贝斯侧链压缩".to_string(),
        detail: "由底鼓触发 -3dB".to_string(),
        assignee: Some("张工".to_string()),
        pin_id: Some(10),
        track_ids: tracks_of(&[1, 2]),
        depends_on: tracks_of(&[101]),
        priority: TodoPriority::Critical,
        tags: tags_of(&["压缩"]),
        due_epoch_sec: Some(600),
        created_at_epoch_sec: 120,
    })?;

    assert_eq!(
        nb.add_todo_dependency(101, 102, 130),
        Err(SessionNotesError::DependencyCycle {
            todo_id: 101,
            depends_on: 102
        })
    );
    assert_eq!(
        nb.add_todo_dependency(101, 101, 130),
        Err(SessionNotesError::SelfDependency { todo_id: 101 })
    );

    let ready_before = nb.ready_todos();
    assert_eq!(ready_before.len(), 1);
    assert_eq!(ready_before[0].id, 101);

    assert_eq!(
        nb.transition_todo_status(102, TodoStatus::Done, 140),
        Err(SessionNotesError::BlockedByOpenDependencies {
            todo_id: 102,
            blockers: tracks_of(&[101])
        })
    );

    nb.transition_todo_status(101, TodoStatus::InProgress, 150)?;
    nb.transition_todo_status(101, TodoStatus::Done, 160)?;

    let ready_after = nb.ready_todos();
    assert_eq!(ready_after.len(), 1);
    assert_eq!(ready_after[0].id, 102);

    nb.transition_todo_status(102, TodoStatus::Done, 170)?;
    assert_eq!(
        nb.transition_todo_status(102, TodoStatus::InProgress, 180),
        Err(SessionNotesError::InvalidStatusTransition {
            todo_id: 102,
            from: TodoStatus::Done,
            to: TodoStatus::InProgress
        })
    );
    assert_eq!(nb.todos_by_status(TodoStatus::Done).len(), 2);
    assert_eq!(nb.todos_for_pin(10).len(), 2);
    Ok(())
}

#[test]
fn version_diff_annotations_and_summary_report() -> Result<(), SessionNotesError> {
    let mut nb = SessionNotesNotebook::new("母带迭代对比")?;
    nb.add_pin(NewPinRequest {
        id: 1,
        title: "母带响度核对".to_string(),
        body: "目标 -9.5 LUFS".to_string(),
        author: "王工".to_string(),
        anchor: TimestampAnchor::at_sample(48_000, 48_000)?,
        track_ids: tracks_of(&[99]),
        category: PinCategory::Mastering,
        severity: PinSeverity::Major,
        tags: tags_of(&["响度"]),
        created_at_epoch_sec: 10,
    })?;
    nb.add_todo(NewTodoRequest {
        id: 1,
        title: "复听限制器真峰值".to_string(),
        detail: "确保低于 -1.0 dBTP".to_string(),
        assignee: None,
        pin_id: Some(1),
        track_ids: tracks_of(&[99]),
        depends_on: BTreeSet::new(),
        priority: TodoPriority::Normal,
        tags: BTreeSet::new(),
        due_epoch_sec: None,
        created_at_epoch_sec: 15,
    })?;

    assert_eq!(
        nb.add_diff_annotation(NewAnnotationRequest {
            id: 1,
            base_version: 3,
            target_version: 3,
            subject: DiffSubject::MasterBus,
            change_kind: DiffChangeKind::Modified,
            target_label: "限制器".to_string(),
            before_summary: None,
            after_summary: None,
            rationale: "非法版本对".to_string(),
            author: "王工".to_string(),
            pin_id: None,
            linked_todo_ids: BTreeSet::new(),
            created_at_epoch_sec: 20,
        }),
        Err(SessionNotesError::InvalidSnapshotPair {
            base_version: 3,
            target_version: 3
        })
    );

    nb.add_diff_annotation(NewAnnotationRequest {
        id: 1,
        base_version: 2,
        target_version: 3,
        subject: DiffSubject::MasterBus,
        change_kind: DiffChangeKind::Modified,
        target_label: "母带限制器上限".to_string(),
        before_summary: Some("-0.3 dBTP".to_string()),
        after_summary: Some("-1.0 dBTP".to_string()),
        rationale: "满足流媒体转码余量".to_string(),
        author: "王工".to_string(),
        pin_id: Some(1),
        linked_todo_ids: tracks_of(&[1]),
        created_at_epoch_sec: 25,
    })?;
    nb.add_diff_annotation(NewAnnotationRequest {
        id: 2,
        base_version: 2,
        target_version: 3,
        subject: DiffSubject::TrackGain,
        change_kind: DiffChangeKind::Reverted,
        target_label: "主唱轨推子".to_string(),
        before_summary: Some("+1.5 dB".to_string()),
        after_summary: Some("0.0 dB".to_string()),
        rationale: "回退至平衡点".to_string(),
        author: "王工".to_string(),
        pin_id: None,
        linked_todo_ids: BTreeSet::new(),
        created_at_epoch_sec: 30,
    })?;

    assert_eq!(nb.unacknowledged_annotations().len(), 2);
    nb.acknowledge_annotation(1, true)?;
    assert_eq!(nb.unacknowledged_annotations().len(), 1);

    let report = nb.build_diff_report(2, 3)?;
    assert_eq!(report.total_annotations, 2);
    assert_eq!(report.unacknowledged_count, 1);
    assert_eq!(report.by_subject.get(&DiffSubject::MasterBus), Some(&1));
    assert_eq!(
        report.by_change_kind.get(&DiffChangeKind::Reverted),
        Some(&1)
    );
    assert_eq!(report.annotation_ids, vec![1, 2]);

    nb.transition_todo_status(1, TodoStatus::Done, 40)?;
    let summary = nb.build_summary();
    assert_eq!(summary.total_pins, 1);
    assert_eq!(summary.open_pins, 1);
    assert_eq!(summary.todo_completion_bps, 10_000);
    assert_eq!(summary.total_annotations, 2);
    assert_eq!(summary.unacknowledged_annotations, 1);
    Ok(())
}

#[test]
fn error_messages_and_tag_validation() {
    let err = SessionNotesNotebook::new("   ");
    assert_eq!(
        err,
        Err(SessionNotesError::EmptyField {
            field: "工程名称"
        })
    );
    if let Err(e) = err {
        assert_eq!(e.to_string(), "字段“工程名称”不能为空");
    }

    let mut nb = match SessionNotesNotebook::new("校验工程") {
        Ok(n) => n,
        Err(_) => return,
    };
    let anchor = match TimestampAnchor::at_sample(0, 48_000) {
        Ok(a) => a,
        Err(_) => return,
    };
    let bad_tag = nb.add_pin(NewPinRequest {
        id: 1,
        title: "标签校验".to_string(),
        body: String::new(),
        author: "测试员".to_string(),
        anchor,
        track_ids: BTreeSet::new(),
        category: PinCategory::Arrangement,
        severity: PinSeverity::Info,
        tags: tags_of(&["含 空格"]),
        created_at_epoch_sec: 1,
    });
    assert!(matches!(bad_tag, Err(SessionNotesError::InvalidTag { .. })));
}
