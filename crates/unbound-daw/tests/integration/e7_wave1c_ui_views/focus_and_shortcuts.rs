use unbound_daw::views::shortcuts::{
    NativeFocusEvent, ShortcutCommand, ShortcutContext, ShortcutKey, ShortcutModifiers,
    TextInputFieldKind, TextInputFocusTracker, build_shortcut_context, resolve_global_shortcut,
};
use unbound_daw::views::{
    KEY_PARAM_NUMERIC_INPUT, KEY_PLAY_BTN, KEY_PROJECT_TITLE_INPUT, KEY_TEMPO_BPM_INPUT,
    is_track_rename_input_key, resolve_text_input_field_kind, track_rename_input_key,
};

#[test]
fn native_focus_reducer_covers_all_three_field_kinds_and_stale_blur_idempotency() {
    let track_key = track_rename_input_key(7);
    assert!(is_track_rename_input_key(track_key));
    assert!(!is_track_rename_input_key(KEY_PLAY_BTN));
    assert_eq!(
        resolve_text_input_field_kind(track_key),
        Some(TextInputFieldKind::TrackRename)
    );
    assert_eq!(
        resolve_text_input_field_kind(KEY_PROJECT_TITLE_INPUT),
        Some(TextInputFieldKind::ProjectTitle)
    );
    assert_eq!(
        resolve_text_input_field_kind(KEY_PARAM_NUMERIC_INPUT),
        Some(TextInputFieldKind::ParamNumericInput)
    );
    assert_eq!(
        resolve_text_input_field_kind(KEY_TEMPO_BPM_INPUT),
        Some(TextInputFieldKind::ParamNumericInput)
    );
    assert_eq!(resolve_text_input_field_kind(KEY_PLAY_BTN), None);

    let mut tracker = TextInputFocusTracker::default();

    let out_focus = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: track_key,
    });
    assert!(out_focus.changed);
    assert!(out_focus.text_input_focused);
    assert_eq!(
        out_focus.active_field_kind,
        Some(TextInputFieldKind::TrackRename)
    );
    assert!(!out_focus.should_restore_global_shortcuts);

    let ctx_focused = build_shortcut_context(&tracker, true, false, false);
    assert!(ctx_focused.text_input_focused);
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, ctx_focused),
        None
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyR, ShortcutModifiers::NONE, ctx_focused),
        None
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyS, ShortcutModifiers::PRIMARY, ctx_focused),
        Some(ShortcutCommand::SaveProjectDialog)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, ctx_focused),
        Some(ShortcutCommand::CancelActiveEdit)
    );

    let out_switch = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PROJECT_TITLE_INPUT,
    });
    assert!(out_switch.changed);
    assert!(out_switch.text_input_focused);
    assert_eq!(
        out_switch.active_field_kind,
        Some(TextInputFieldKind::ProjectTitle)
    );
    assert!(!out_switch.should_restore_global_shortcuts);

    let out_stale_blur = tracker.reduce_daw_focus_event(NativeFocusEvent::Blur {
        widget_key: track_key,
    });
    assert!(!out_stale_blur.changed);
    assert!(out_stale_blur.text_input_focused);
    assert_eq!(
        out_stale_blur.active_field_kind,
        Some(TextInputFieldKind::ProjectTitle)
    );
    assert!(!out_stale_blur.should_restore_global_shortcuts);

    let out_commit = tracker.reduce_daw_focus_event(NativeFocusEvent::Commit {
        widget_key: KEY_PROJECT_TITLE_INPUT,
    });
    assert!(out_commit.changed);
    assert!(!out_commit.text_input_focused);
    assert_eq!(out_commit.active_field_kind, None);
    assert!(out_commit.should_restore_global_shortcuts);

    let out_dup_blur = tracker.reduce_daw_focus_event(NativeFocusEvent::Blur {
        widget_key: KEY_PROJECT_TITLE_INPUT,
    });
    assert!(!out_dup_blur.changed);
    assert!(!out_dup_blur.should_restore_global_shortcuts);

    let ctx_restored = build_shortcut_context(&tracker, false, false, false);
    assert!(!ctx_restored.text_input_focused);
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, ctx_restored),
        Some(ShortcutCommand::TogglePlayStop)
    );

    let _ = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_TEMPO_BPM_INPUT,
    });
    let out_cancel = tracker.reduce_daw_focus_event(NativeFocusEvent::Cancel {
        widget_key: KEY_TEMPO_BPM_INPUT,
    });
    assert!(out_cancel.changed);
    assert!(!out_cancel.text_input_focused);
    assert!(out_cancel.should_restore_global_shortcuts);

    let _ = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PARAM_NUMERIC_INPUT,
    });
    let out_outside = tracker.reduce_daw_focus_event(NativeFocusEvent::PointerDownOutside);
    assert!(out_outside.changed);
    assert!(!out_outside.text_input_focused);
    assert!(out_outside.should_restore_global_shortcuts);

    let _ = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PARAM_NUMERIC_INPUT,
    });
    let out_non_text = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PLAY_BTN,
    });
    assert!(out_non_text.changed);
    assert!(!out_non_text.text_input_focused);
    assert!(out_non_text.should_restore_global_shortcuts);
}

#[test]
fn shortcuts_baseline_bindings_and_contextual_rules_remain_intact() {
    assert_eq!(
        ShortcutModifiers::from_platform(true, false, false, false),
        ShortcutModifiers::PRIMARY
    );
    assert_eq!(
        ShortcutModifiers::from_platform(false, true, false, false),
        ShortcutModifiers::PRIMARY
    );
    let ctx = ShortcutContext::default();
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::Undo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY_SHIFT, ctx),
        Some(ShortcutCommand::Redo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyY, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::Redo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Plus, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::ZoomInTimeline)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Minus, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::ZoomOutTimeline)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Digit4, ShortcutModifiers::NONE, ctx),
        Some(ShortcutCommand::SelectDrawerTab(3))
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Delete, ShortcutModifiers::NONE, ctx),
        None
    );
    let with_clip = ShortcutContext {
        has_selected_clip: true,
        ..ShortcutContext::default()
    };
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Delete, ShortcutModifiers::NONE, with_clip),
        Some(ShortcutCommand::DeleteSelection)
    );
    let recording = ShortcutContext {
        recording_active: true,
        ..ShortcutContext::default()
    };
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, recording),
        Some(ShortcutCommand::StopTransport)
    );
}
