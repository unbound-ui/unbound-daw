use super::{
    AutomationMode, CoalesceOutcome, CoalescePolicy, GestureCoalesceError, GestureEvent,
    GestureSource, GestureUndoStack, fnv1a_64_digest, validate_event, validate_policy,
};

fn make_event(
    event_id: u64,
    lane_id: &str,
    mode: AutomationMode,
    source: GestureSource,
    gesture_active: bool,
    timestamp_ms: u64,
    tick: u64,
    previous_value: f64,
    new_value: f64,
) -> GestureEvent {
    GestureEvent {
        event_id,
        lane_id: lane_id.to_string(),
        mode,
        source,
        gesture_active,
        timestamp_ms,
        tick,
        previous_value,
        new_value,
    }
}

#[test]
fn policy_validation_rejects_invalid_thresholds() {
    let mut p = CoalescePolicy::default();
    assert!(validate_policy(&p).is_ok());

    p.merge_window_ms = 0;
    assert_eq!(
        validate_policy(&p),
        Err(GestureCoalesceError::ZeroMergeWindow)
    );

    p = CoalescePolicy {
        merge_window_ms: 500,
        max_gesture_duration_ms: 400,
        ..CoalescePolicy::default()
    };
    assert_eq!(
        validate_policy(&p),
        Err(GestureCoalesceError::DurationShorterThanWindow)
    );

    p = CoalescePolicy {
        max_merged_entries: 0,
        ..CoalescePolicy::default()
    };
    assert_eq!(
        validate_policy(&p),
        Err(GestureCoalesceError::ZeroMaxMergedEntries)
    );

    p = CoalescePolicy {
        min_value_delta: f64::NAN,
        ..CoalescePolicy::default()
    };
    assert_eq!(
        validate_policy(&p),
        Err(GestureCoalesceError::InvalidMinValueDelta)
    );
}

#[test]
fn event_validation_reports_chinese_errors() {
    let empty_lane = make_event(
        1,
        "   ",
        AutomationMode::Touch,
        GestureSource::MouseDrag,
        true,
        10,
        100,
        0.0,
        0.5,
    );
    let err = validate_event(&empty_lane).err();
    assert_eq!(err, Some(GestureCoalesceError::EmptyLaneId));
    assert!(err.is_some_and(|e| e.to_string().contains("不能为空")));

    let read_mode = make_event(
        2,
        "track-1/gain",
        AutomationMode::Read,
        GestureSource::MouseDrag,
        true,
        10,
        100,
        0.0,
        0.5,
    );
    let err2 = validate_event(&read_mode).err();
    assert_eq!(
        err2,
        Some(GestureCoalesceError::ModeNotRecordable(
            AutomationMode::Read
        ))
    );
    assert!(err2.is_some_and(|e| e.to_string().contains("读取")));

    let nan_val = make_event(
        3,
        "track-1/gain",
        AutomationMode::Write,
        GestureSource::MotorFader,
        true,
        10,
        100,
        0.0,
        f64::INFINITY,
    );
    assert_eq!(
        validate_event(&nan_val),
        Err(GestureCoalesceError::NonFiniteValue)
    );
}

#[test]
fn coalesce_within_window_and_split_outside() {
    let policy = CoalescePolicy {
        merge_window_ms: 200,
        max_gesture_duration_ms: 1000,
        max_merged_entries: 16,
        min_value_delta: 0.001,
        ..CoalescePolicy::default()
    };
    let mut stack = match GestureUndoStack::new(policy) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建撤销栈失败: {e}");
            return;
        }
    };

    let o1 = stack.record(make_event(
        1,
        "tr1/vol",
        AutomationMode::Touch,
        GestureSource::MouseDrag,
        true,
        100,
        10,
        0.0,
        0.2,
    ));
    assert_eq!(o1, Ok(CoalesceOutcome::OpenedNew(1)));

    let o2 = stack.record(make_event(
        2,
        "tr1/vol",
        AutomationMode::Touch,
        GestureSource::MouseDrag,
        true,
        250,
        25,
        0.2,
        0.6,
    ));
    assert_eq!(o2, Ok(CoalesceOutcome::MergedInto(1)));

    let o3 = stack.record(make_event(
        3,
        "tr1/vol",
        AutomationMode::Touch,
        GestureSource::MouseDrag,
        true,
        500,
        50,
        0.6,
        0.9,
    ));
    assert_eq!(o3, Ok(CoalesceOutcome::SplitAndOpened(2)));
    assert_eq!(stack.undo_len(), 2);
    assert_eq!(stack.undo_entries()[0].before_value, 0.0);
    assert_eq!(stack.undo_entries()[0].after_value, 0.6);
    assert_eq!(stack.undo_entries()[0].merged_count, 2);
    assert_eq!(stack.undo_entries()[1].before_value, 0.6);
    assert_eq!(stack.undo_entries()[1].after_value, 0.9);
}

#[test]
fn break_on_lane_mode_source_and_end_gesture() {
    let mut stack = match GestureUndoStack::new(CoalescePolicy::default()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建撤销栈失败: {e}");
            return;
        }
    };
    assert_eq!(
        stack.record(make_event(
            1,
            "tr1/pan",
            AutomationMode::Touch,
            GestureSource::MouseDrag,
            true,
            100,
            10,
            0.0,
            0.3,
        )),
        Ok(CoalesceOutcome::OpenedNew(1))
    );
    assert_eq!(
        stack.record(make_event(
            2,
            "tr2/pan",
            AutomationMode::Touch,
            GestureSource::MouseDrag,
            true,
            120,
            12,
            0.0,
            0.4,
        )),
        Ok(CoalesceOutcome::SplitAndOpened(2))
    );
    assert_eq!(
        stack.record(make_event(
            3,
            "tr2/pan",
            AutomationMode::Latch,
            GestureSource::MouseDrag,
            true,
            140,
            14,
            0.4,
            0.5,
        )),
        Ok(CoalesceOutcome::SplitAndOpened(3))
    );
    assert_eq!(
        stack.record(make_event(
            4,
            "tr2/pan",
            AutomationMode::Latch,
            GestureSource::MidiCc,
            false,
            160,
            16,
            0.5,
            0.7,
        )),
        Ok(CoalesceOutcome::SplitAndOpened(4))
    );
    assert_eq!(
        stack.record(make_event(
            5,
            "tr2/pan",
            AutomationMode::Latch,
            GestureSource::MidiCc,
            true,
            180,
            18,
            0.7,
            0.9,
        )),
        Ok(CoalesceOutcome::OpenedNew(5))
    );
    assert!(stack.end_active_gesture());
    assert!(!stack.end_active_gesture());
}

#[test]
fn skip_below_threshold_and_reject_regression() {
    let policy = CoalescePolicy {
        min_value_delta: 0.05,
        ..CoalescePolicy::default()
    };
    let mut stack = match GestureUndoStack::new(policy) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建撤销栈失败: {e}");
            return;
        }
    };
    assert_eq!(
        stack.record(make_event(
            1,
            "tr1/send",
            AutomationMode::Write,
            GestureSource::OscControl,
            true,
            200,
            20,
            0.5,
            0.51,
        )),
        Ok(CoalesceOutcome::SkippedBelowThreshold)
    );
    assert_eq!(stack.undo_len(), 0);
    assert_eq!(
        stack.record(make_event(
            2,
            "tr1/send",
            AutomationMode::Write,
            GestureSource::OscControl,
            true,
            150,
            15,
            0.5,
            0.9,
        )),
        Err(GestureCoalesceError::TimestampRegression {
            previous_ms: 200,
            current_ms: 150,
        })
    );
}

#[test]
fn undo_redo_and_summary_digest() {
    let mut stack = match GestureUndoStack::new(CoalescePolicy::default()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建撤销栈失败: {e}");
            return;
        }
    };
    assert_eq!(stack.undo(), Err(GestureCoalesceError::NothingToUndo));
    assert_eq!(stack.redo(), Err(GestureCoalesceError::NothingToRedo));

    let _ = stack.record(make_event(
        1,
        "tr1/gain",
        AutomationMode::Trim,
        GestureSource::MotorFader,
        true,
        10,
        1,
        0.0,
        0.4,
    ));
    let _ = stack.record(make_event(
        2,
        "tr1/gain",
        AutomationMode::Trim,
        GestureSource::MotorFader,
        false,
        20,
        2,
        0.4,
        0.8,
    ));
    let digest_before = fnv1a_64_digest(stack.undo_entries());
    let summary = stack.summary();
    assert_eq!(summary.undo_count, 1);
    assert_eq!(summary.redo_count, 0);
    assert_eq!(summary.total_merged_events, 2);
    assert_eq!(summary.lane_counts.get("tr1/gain"), Some(&1));
    assert_eq!(summary.digest_fnv1a64, digest_before);

    assert!(stack.undo().is_ok());
    assert_eq!(stack.undo_len(), 0);
    assert_eq!(stack.redo_len(), 1);
    assert!(stack.redo().is_ok());
    assert_eq!(stack.undo_len(), 1);
    assert_eq!(stack.redo_len(), 0);
}
