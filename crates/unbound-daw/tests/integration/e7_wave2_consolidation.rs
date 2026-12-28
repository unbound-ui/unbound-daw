use serde_json::json;
use unbound_app::prelude::{AppKey, Modifiers};
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, TransportState, UiEngineBridge, UiEngineCommand};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::shortcuts::NativeFocusEvent;
use unbound_daw::views::{KEY_PROJECT_TITLE_INPUT, KEY_TEMPO_BPM_INPUT, track_rename_input_key};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{AudioClipId, ClipId};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli, TempoCurve};
use unbound_daw_core::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature};

#[test]
fn bridge_tempo_time_signature_stretch_and_export_summary_work() {
    let mut bridge = ShellEngineBridge::new().expect("bridge init");
    assert!(bridge.last_export_summary().is_none());

    let bpm = BpmMilli::new(138_000).expect("valid bpm");
    let _ = bridge
        .apply_tempo_write_op(
            TempoWriteOp::UpsertPoint {
                tick: Tick::new(1920),
                bpm_milli: bpm,
                curve: TempoCurve::Linear,
            },
            Actor::Human,
        )
        .expect("add tempo point");
    assert!(
        bridge
            .active_project()
            .tempo_map
            .as_ref()
            .map_or(0, |m| m.tempo_points.len())
            >= 2
    );

    let ts = TimeSignature::new(3, BeatUnit::Quarter).expect("valid 3/4");
    let _ = bridge
        .apply_time_signature_write_op(
            TimeSignatureWriteOp::UpsertPoint {
                tick: Tick::new(3840),
                time_signature: ts,
            },
            Actor::Human,
        )
        .expect("add time signature");
    assert!(
        bridge
            .active_project()
            .tempo_map
            .as_ref()
            .map_or(0, |m| m.time_signature_points.len())
            >= 2
    );

    let tmp_dir = std::env::temp_dir().join(format!(
        "unbound_daw_e7_wave2_bridge_{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let _ = bridge
        .dispatch(UiEngineCommand::ExportWav {
            output_dir: tmp_dir.clone(),
            file_name: "wave2-bridge-test.wav".to_string(),
        })
        .expect("export wav");

    let summary = bridge
        .last_export_summary()
        .expect("export acoustic summary must be populated");
    assert!(summary.integrated_lufs.is_finite());
    assert!(summary.true_peak_dbtp.is_finite());

    let track_id = *bridge
        .active_project()
        .tracks
        .keys()
        .next()
        .expect("at least one track");
    let wav_path = tmp_dir.join("wave2-bridge-test.wav");
    let imported = bridge
        .import_audio_clip_wav(track_id, &wav_path, 0)
        .expect("import wav as audio clip");
    let ratio = StretchRatioMilli::new(1250).expect("valid ratio");
    let _ = bridge
        .set_audio_clip_stretch_mode(
            track_id,
            ClipId::new(imported.clip_id),
            AudioStretchMode::TransientPhaseVocoder,
            Some(ratio),
            Actor::Human,
        )
        .expect("set stretch mode");

    let project = bridge.active_project();
    let clip = project
        .tracks
        .get(&track_id)
        .and_then(|t| t.audio_clips.get(&AudioClipId::new(imported.clip_id)))
        .expect("imported audio clip");
    assert_eq!(clip.stretch_mode, AudioStretchMode::TransientPhaseVocoder);
    assert_eq!(clip.stretch_ratio_milli, ratio);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn app_native_focus_isolation_blocks_space_and_restores_on_commit_cancel() {
    let mut app = DawApp::new(LaunchConfig::default()).expect("daw app init");
    let mut state = unbound_daw::app::DawAppState {
        snapshot: app.bridge_snapshot(),
        theme: app.initial_theme(),
        export_dir: std::env::temp_dir(),
        notice_message: None,
    };

    let focus_outcome = app.apply_native_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_TEMPO_BPM_INPUT,
    });
    assert!(focus_outcome.text_input_focused);
    assert_eq!(
        app.inspect_summary(&state)
            .active_text_input_field
            .as_deref(),
        Some("param_numeric")
    );

    let _ = app.handle_key_shortcut(&mut state, AppKey::Space, Modifiers::default());
    assert_eq!(state.snapshot.transport, TransportState::Stopped);

    let commit_outcome = app.apply_native_focus_event(NativeFocusEvent::Commit {
        widget_key: KEY_TEMPO_BPM_INPUT,
    });
    assert!(!commit_outcome.text_input_focused);
    assert!(commit_outcome.should_restore_global_shortcuts);

    let _ = app.handle_key_shortcut(&mut state, AppKey::Space, Modifiers::default());
    let _ = app.execute_control(&mut state, "daw.transport.stop", &json!({}));

    let rename_key = track_rename_input_key(1);
    let _ = app.apply_native_focus_event(NativeFocusEvent::Focus {
        widget_key: rename_key,
    });
    assert_eq!(
        app.inspect_summary(&state)
            .active_text_input_field
            .as_deref(),
        Some("track_rename")
    );
    let cancel_outcome = app.apply_native_focus_event(NativeFocusEvent::Cancel {
        widget_key: rename_key,
    });
    assert!(!cancel_outcome.text_input_focused);

    let _ = app.apply_native_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PROJECT_TITLE_INPUT,
    });
    assert_eq!(
        app.inspect_summary(&state)
            .active_text_input_field
            .as_deref(),
        Some("project_title")
    );
    let outside = app.apply_native_focus_event(NativeFocusEvent::PointerDownOutside);
    assert!(!outside.text_input_focused);
}

#[test]
fn control_plane_e7_tempo_focus_and_export_summary_roundtrip() {
    let tmp_dir =
        std::env::temp_dir().join(format!("unbound_daw_e7_wave2_ctrl_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let cfg = LaunchConfig {
        export_dir: tmp_dir.clone(),
        ..LaunchConfig::default()
    };
    let mut app = DawApp::new(cfg).expect("daw app init");
    let mut state = unbound_daw::app::DawAppState {
        snapshot: app.bridge_snapshot(),
        theme: app.initial_theme(),
        export_dir: tmp_dir.clone(),
        notice_message: None,
    };

    app.execute_control(
        &mut state,
        "daw.tempo_track.toggle",
        &json!({ "expanded": true }),
    )
    .expect("expand tempo track");
    app.execute_control(
        &mut state,
        "daw.tempo.add_point",
        &json!({ "tick": 1920, "bpm": 144.0, "curve": "linear" }),
    )
    .expect("add tempo point");
    app.execute_control(
        &mut state,
        "daw.time_signature.add",
        &json!({ "tick": 3840, "numerator": 6, "denominator": 8 }),
    )
    .expect("add time sig");
    app.execute_control(
        &mut state,
        "daw.clip.stretch_mode",
        &json!({ "mode": "wsola" }),
    )
    .expect("set stretch mode");
    app.execute_control(
        &mut state,
        "daw.focus.native_event",
        &json!({ "event": "focus", "field": "tempo_bpm" }),
    )
    .expect("focus tempo bpm");
    app.execute_control(
        &mut state,
        "daw.export.wav",
        &json!({ "file_name": "e7-ctrl-test.wav" }),
    )
    .expect("export wav");

    let summary = app.inspect_summary(&state);
    assert!(summary.tempo_track_expanded);
    assert!(summary.tempo_point_count >= 2);
    assert!(summary.time_signature_count >= 2);
    assert_eq!(summary.tempo_stretch_mode, "wsola");
    assert!(summary.text_input_focused);
    assert_eq!(
        summary.active_text_input_field.as_deref(),
        Some("param_numeric")
    );
    assert!(summary.export_loudness_badge.is_some());
    assert!(summary.export_gate_passed.is_some());

    app.execute_control(
        &mut state,
        "daw.focus.native_event",
        &json!({ "event": "commit", "field": "tempo_bpm" }),
    )
    .expect("commit focus");
    assert!(!app.inspect_summary(&state).text_input_focused);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
