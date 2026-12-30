use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use unbound_app::prelude::OffscreenTestHarness;
use unbound_daw::bridge::harmony_studio_bridge::{
    HarmonyAnalysisRequest, HarmonyOfflineAnalysisBridge, HarmonyPadAuditionRouter,
    PendingHarmonyPadTrigger, apply_analysis_snapshot_to_states, sync_harmony_views_from_core,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge, UiEngineCommand};
use unbound_daw::control::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::harmony_workbench_ui::{
    COPY_WORKBENCH_ACC_CIRCLE_ZH, COPY_WORKBENCH_ACC_HEADER_ZH, COPY_WORKBENCH_ACC_PADS_ZH,
    COPY_WORKBENCH_ACC_PREVIEW_ZH, COPY_WORKBENCH_ACC_ROOT_ZH, COPY_WORKBENCH_SUBTITLE_ZH,
    COPY_WORKBENCH_TITLE_ZH, HARMONY_WORKBENCH_HARD_CEILING, HARMONY_WORKBENCH_TARGET_BUDGET,
    HarmonyWorkbenchHarnessApp, HarmonyWorkbenchWorkspaceState, KEY_HARMONY_WORKBENCH_BODY,
    KEY_HARMONY_WORKBENCH_CIRCLE_CANVAS, KEY_HARMONY_WORKBENCH_HEADER,
    KEY_HARMONY_WORKBENCH_PADS_CANVAS, KEY_HARMONY_WORKBENCH_PREVIEW_CANVAS,
    KEY_HARMONY_WORKBENCH_ROOT, measure_harmony_workbench_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::timeline_clip_ops::{
    ClipBatchCommit, ClipRef, ContextMenuActionId, TimelineClipOpsState, build_context_menu_items,
    dispatch_context_menu_action, open_context_menu,
};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::audio_clip::AudioClip;
use unbound_daw_core::harmony_studio_bridge::{
    export_harmony_to_chord_track_v1, import_chord_track_v1_into_harmony,
    showcase_harmony_assistant_state,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_daw_dsp::audio_to_harmony::HarmonyRecognitionConfig;
use unbound_daw_dsp::audio_to_midi::{AudioToMidiConfig, AudioToMidiMode};
use unbound_ui::math::{Rect, Vec2};

fn synthesize_triad_progression(sample_rate_hz: u32) -> Vec<f32> {
    let seg_len = sample_rate_hz as usize;
    let mut out = Vec::with_capacity(seg_len * 2);
    let chords: [&[f32]; 2] = [&[261.63, 329.63, 392.00], &[196.00, 246.94, 293.66]];
    for freqs in chords {
        for i in 0..seg_len {
            let t = i as f32 / sample_rate_hz as f32;
            let env = (t * 25.0).min(1.0) * ((1.0 - t) * 20.0).clamp(0.0, 1.0);
            let mut sum = 0.0_f32;
            for &f in freqs {
                sum += (TAU * f * t).sin() + 0.35 * (TAU * f * 2.0 * t).sin();
            }
            out.push((sum / freqs.len() as f32) * 0.42 * env);
        }
    }
    out
}

#[test]
fn w2_harmony_workbench_core_bridge_dsp_async_ui_and_undo_redo_e2e() {
    let mut engine_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let showcase = showcase_harmony_assistant_state();

    let _ = engine_bridge
        .harmony_studio_commit("写入和声与转谱初始编配", Some(showcase.clone()))
        .expect("commit harmony state");

    let health = engine_bridge.harmony_studio_health_check();
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.timeline_event_count, showcase.timeline_chords.len());

    let loaded = engine_bridge
        .harmony_studio_load()
        .expect("load harmony state")
        .expect("harmony state present");
    assert_eq!(loaded, showcase);

    let router = HarmonyPadAuditionRouter::new();
    let trigger = PendingHarmonyPadTrigger {
        pad_index: 0,
        velocity_u7: 108,
        track_index: 0,
    };
    router.post_pad_trigger(trigger);
    let taken = router.take_pad_trigger().expect("pending pad trigger");
    assert_eq!(taken, trigger);
    assert!(router.take_pad_trigger().is_none());
    assert_eq!(router.trigger_count(), 1);

    let cmds = HarmonyPadAuditionRouter::build_live_audition_commands(&loaded, taken);
    assert!(cmds.len() >= 3);
    assert!(
        cmds.iter()
            .all(|c| matches!(c, UiEngineCommand::LiveNoteOn { .. }))
    );

    let audition_count = engine_bridge
        .harmony_studio_audition_pad(0, 108, 0)
        .expect("audition harmony pad");
    assert!(audition_count >= 3);

    let mut project = (*engine_bridge.active_project()).clone();
    let exported =
        export_harmony_to_chord_track_v1(&mut project, &loaded).expect("export to chord_track_v1");
    assert_eq!(exported, loaded.timeline_chords.len());
    let imported = import_chord_track_v1_into_harmony(&project)
        .expect("import chord_track_v1")
        .expect("chord_track_v1 present");
    assert_eq!(imported.len(), loaded.timeline_chords.len());

    let mut workbench = HarmonyWorkbenchWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let analysis_bridge = HarmonyOfflineAnalysisBridge::new();
    let samples = synthesize_triad_progression(22_050);
    let generation = analysis_bridge.submit_async(HarmonyAnalysisRequest {
        clip_name: "电钢琴和弦伴奏".to_string(),
        samples_mono: samples,
        sample_rate_hz: 22_050,
        midi_config: AudioToMidiConfig {
            mode: AudioToMidiMode::Harmony,
            target_bpm_milli: 120_000,
            ..AudioToMidiConfig::default()
        },
        harmony_config: HarmonyRecognitionConfig::for_sample_rate(22_050).expect("harmony config"),
        run_chord_recognition: true,
    });
    assert_eq!(generation, 1);

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut snapshot = None;
    while Instant::now() < deadline {
        if let Some(done) = analysis_bridge.poll_latest_snapshot() {
            snapshot = Some(done);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let snapshot = snapshot.expect("async offline harmony analysis completed");
    assert_eq!(snapshot.generation, 1);
    assert!(snapshot.error_message.is_none());
    assert!(snapshot.midi_result.is_some());
    assert!(snapshot.harmony_result.is_some());
    assert!(!snapshot.waveform_columns.is_empty());

    apply_analysis_snapshot_to_states(
        &snapshot,
        &mut workbench.core_state,
        &mut workbench.preview_state,
    );
    sync_harmony_views_from_core(
        &workbench.core_state,
        &mut workbench.harmony_studio,
        &mut workbench.preview_state,
    );
    assert!(!workbench.preview_state.waveform.is_empty());

    let _ = engine_bridge
        .harmony_studio_undo()
        .expect("undo harmony state");
    assert!(
        engine_bridge
            .harmony_studio_load()
            .expect("load after undo")
            .is_none()
    );
    let _ = engine_bridge
        .harmony_studio_redo()
        .expect("redo harmony state");
    assert_eq!(
        engine_bridge
            .harmony_studio_load()
            .expect("load after redo"),
        Some(showcase)
    );
}

#[test]
fn w2_harmony_workbench_audio_clip_context_menu_and_shell_drawer_e2e() {
    let bridge_seed = ShellEngineBridge::new().expect("seed bridge");
    let mut project = (*bridge_seed.active_project()).clone();
    let track_id = project
        .tracks
        .keys()
        .next()
        .copied()
        .expect("seed project has at least one track");
    let audio_clip_id = AudioClipId::new(10);
    let audio_clip = AudioClip {
        id: audio_clip_id,
        asset_id: AudioAssetId::new(100),
        name: NonEmptyString::new("主歌和弦伴奏").expect("clip name"),
        start: Tick::new(0),
        duration: TickDuration::new(PPQ * 4).expect("dur"),
        source_offset_frames: 0,
        gain_db: unbound_daw_core::model::GainDb::new(0.0).expect("clip gain"),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: unbound_daw_core::AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: std::collections::BTreeMap::new(),
    };
    project
        .tracks
        .get_mut(&track_id)
        .expect("seed track")
        .audio_clips
        .insert(audio_clip_id, audio_clip);

    let audio_ref = ClipRef::Audio {
        track_id,
        audio_clip_id,
    };
    let items = build_context_menu_items(&project, &[audio_ref], PPQ);
    let expected_actions = [
        ContextMenuActionId::ConvertAudioToMidiDrums,
        ContextMenuActionId::ConvertAudioToMidiMelody,
        ContextMenuActionId::ConvertAudioToMidiHarmony,
        ContextMenuActionId::AnalyzeAudioClipHarmony,
    ];
    for action_id in expected_actions {
        let item = items
            .iter()
            .find(|i| i.id == action_id)
            .expect("harmony menu item present");
        assert!(item.enabled);
    }

    let mut ops_state = TimelineClipOpsState::default();
    assert!(open_context_menu(
        &mut ops_state,
        &project,
        audio_ref,
        Vec2::new(240.0, 180.0),
        PPQ,
        1600.0,
        960.0,
    ));
    let commit = dispatch_context_menu_action(
        &mut ops_state,
        &project,
        ContextMenuActionId::ConvertAudioToMidiHarmony,
        PPQ,
    )
    .expect("dispatch convert harmony");
    assert_eq!(
        commit,
        ClipBatchCommit::ConvertAudioToMidiHarmony {
            clips: vec![audio_ref],
        }
    );

    let mut workspace = WorkspaceViewState::default();
    workspace.layout.select_harmony_workbench_tab();
    assert!(workspace.layout.harmony_workbench_drawer_active);
    assert!(workspace.layout.bottom_drawer_open);

    let shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = shell_bridge.snapshot();
    let telemetry = shell_bridge.workspace_telemetry();
    let collab = shell_bridge.collab_status();
    let active_project = shell_bridge.active_project();
    let summary = ControlInspectSummary::from_workspace(
        &snapshot,
        &active_project,
        unbound_app::prelude::ThemeKind::Dark,
        &workspace,
        &telemetry,
        &collab,
        None,
        0,
    );
    assert!(summary.harmony_workbench_drawer_active);
    assert_eq!(summary.active_drawer_tab, "harmony_workbench");

    let viewport = Vec2::new(1600.0, 960.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let showcase = HarmonyWorkbenchWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_harmony_workbench_render_stats(&showcase, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= HARMONY_WORKBENCH_TARGET_BUDGET);
        assert!(stats.total_primitives <= HARMONY_WORKBENCH_HARD_CEILING);
    }
}

#[test]
fn w2_harmony_workbench_four_theme_offscreen_visual_acceptance() {
    let width = 1600_u32;
    let height = 960_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let capture_dir = std::env::var("HARMONY_WORKBENCH_CAPTURE_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("harmony_workbench_dark_1600x960", DawThemeId::Dark),
        ("harmony_workbench_light_1600x960", DawThemeId::Light),
        (
            "harmony_workbench_warm_analog_1600x960",
            DawThemeId::WarmAnalog,
        ),
        (
            "harmony_workbench_high_contrast_1600x960",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = HarmonyWorkbenchWorkspaceState::showcase_for_theme(theme_id);
        let app = HarmonyWorkbenchHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render harmony workbench composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_WORKBENCH_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_WORKBENCH_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_WORKBENCH_BODY)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_WORKBENCH_PADS_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_WORKBENCH_CIRCLE_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_WORKBENCH_PREVIEW_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save harmony workbench png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_harmony_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let w2_files = [
        "crates/unbound-daw-core/src/harmony_studio_bridge/mod.rs",
        "crates/unbound-daw/src/bridge/harmony_studio_bridge.rs",
        "crates/unbound-daw/src/bridge/harmony_studio_ops.rs",
        "crates/unbound-daw/src/views/harmony_workbench_ui/mod.rs",
    ];

    for rel in w2_files {
        let full = workspace_root.join(rel);
        let src = fs::read_to_string(&full).expect("read w2 harmony source file");
        assert!(!src.contains("//"), "line comment forbidden in {rel}");
        assert!(!src.contains("/*"), "block comment forbidden in {rel}");
        assert!(!src.contains("unsafe"), "unsafe forbidden in {rel}");
        assert!(!src.contains("extern "), "extern forbidden in {rel}");
        assert!(!src.contains("HashMap"), "HashMap forbidden in {rel}");
        assert!(!src.contains("HashSet"), "HashSet forbidden in {rel}");
        assert!(
            !src.contains("Draw2dColor::Rgba"),
            "hardcoded Draw2dColor::Rgba forbidden in {rel}"
        );
        assert!(
            !src.contains(".unwrap("),
            "production unwrap() forbidden in {rel}"
        );
        assert!(
            !src.contains(".expect("),
            "production expect() forbidden in {rel}"
        );
        assert!(
            !src.contains("panic!("),
            "production panic!() forbidden in {rel}"
        );
        assert!(
            !src.contains("todo!("),
            "production todo!() forbidden in {rel}"
        );
        assert!(
            !src.contains("unimplemented!("),
            "production unimplemented!() forbidden in {rel}"
        );
    }

    let copy_strings = [
        COPY_WORKBENCH_TITLE_ZH,
        COPY_WORKBENCH_SUBTITLE_ZH,
        COPY_WORKBENCH_ACC_ROOT_ZH,
        COPY_WORKBENCH_ACC_HEADER_ZH,
        COPY_WORKBENCH_ACC_PADS_ZH,
        COPY_WORKBENCH_ACC_CIRCLE_ZH,
        COPY_WORKBENCH_ACC_PREVIEW_ZH,
    ];
    let forbidden_jargon = [
        "CQT", "HMM", "Viterbi", "ZCR", "BTreeMap", "Draw2d", "JSON", "RFC", "Rgba", "FNV", "DSP",
    ];
    for text in copy_strings {
        for jargon in forbidden_jargon {
            assert!(
                !text.contains(jargon),
                "internal jargon `{jargon}` leaked into UI copy `{text}`"
            );
        }
    }
}
