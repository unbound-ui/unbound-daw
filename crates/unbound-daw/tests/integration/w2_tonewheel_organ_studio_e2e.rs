use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::bridge::UiEngineBridge;
use unbound_daw::bridge::tonewheel_organ_studio_bridge::{
    TonewheelOrganStudioLockFreeBridge, dispatch_canvas_action_bridged,
    dispatch_console_action_bridged, feed_telemetry_to_canvas,
};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::organ_drawbar_rotary_canvas_ui::OrganCanvasAction;
use unbound_daw::views::organ_drawbar_rotary_canvas_ui::copy::UI_COPY_CATALOG as CANVAS_UI_COPY_CATALOG;
use unbound_daw::views::organ_register_console_ui::OrganConsoleAction;
use unbound_daw::views::organ_register_console_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_CONSOLE_TITLE, COPY_KNOB_CONSOLE_TITLE, COPY_MANUAL_NAMES,
    COPY_PERCUSSION_TITLE, COPY_PRESET_CATEGORIES, COPY_PRESET_NAMES, COPY_ROTARY_TITLE,
    COPY_SCANNER_TITLE, COPY_TONEWHEEL_MODELS,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::tonewheel_organ_studio_ui::{
    KEY_TONEWHEEL_ORGAN_STUDIO_BODY, KEY_TONEWHEEL_ORGAN_STUDIO_HEADER,
    KEY_TONEWHEEL_ORGAN_STUDIO_ROOT, ORGAN_STUDIO_COMBINED_MAX_PRIMITIVES,
    ORGAN_STUDIO_HARD_CEILING_PRIMITIVES, TonewheelOrganStudioWorkspaceState,
    UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG, build_tonewheel_organ_studio_view,
    measure_tonewheel_organ_studio_render_stats,
};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::tonewheel_organ_model::{
    AbSlot, ORGAN_EXTRA_FIELD_KEY, RotarySpeedMode, ScannerVibratoMode,
};
use unbound_daw_core::tonewheel_organ_studio_bridge::{
    load_project_organ_studio_state, organ_studio_health_check, save_project_organ_studio_state,
};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::tonewheel_organ_studio::{
    OrganMidiEvent, TonewheelOrganStudioProcessor,
};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("TonewheelOrganStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(116_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct TonewheelOrganStudioHarnessApp {
    state: TonewheelOrganStudioWorkspaceState,
    viewport: Vec2,
}

impl TonewheelOrganStudioHarnessApp {
    fn new(state: TonewheelOrganStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for TonewheelOrganStudioHarnessApp {
    type State = TonewheelOrganStudioWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_tonewheel_organ_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut ws_state = TonewheelOrganStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = TonewheelOrganStudioLockFreeBridge::new();

    let fp0 = save_project_organ_studio_state(&mut project, &ws_state.core_state)
        .expect("persist organ studio state");
    assert_ne!(fp0, 0);
    assert!(project.extra_fields.contains_key(ORGAN_EXTRA_FIELD_KEY));

    let reloaded = load_project_organ_studio_state(&project).expect("reload organ studio state");
    assert_eq!(reloaded, ws_state.core_state);

    let health = organ_studio_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fingerprint_fnv1a64, fp0);

    let fp_w4 = dispatch_canvas_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        &OrganCanvasAction::SetDrawbarStep { index: 3, step: 7 },
    )
    .expect("dispatch W4 drawbar step");
    assert_ne!(fp_w4, 0);
    assert_eq!(ws_state.core_state.active_engine().upper_drawbars[3], 7);
    assert_eq!(ws_state.canvas_state.drawbar_steps[3], 7);

    let fp_w5 = dispatch_console_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        &OrganConsoleAction::SelectScannerMode(6),
    )
    .expect("dispatch W5 scanner mode");
    assert_ne!(fp_w5, 0);
    assert_eq!(
        ws_state.core_state.active_engine().scanner_mode,
        ScannerVibratoMode::Chorus3
    );

    let _ = dispatch_console_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        &OrganConsoleAction::SwitchAbSlot(1),
    )
    .expect("switch to slot B");
    assert_eq!(ws_state.core_state.active_slot, AbSlot::SlotB);

    let _ = dispatch_console_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        &OrganConsoleAction::SwitchAbSlot(0),
    )
    .expect("switch back to slot A");
    assert_eq!(ws_state.core_state.active_slot, AbSlot::SlotA);

    let _ = dispatch_console_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        &OrganConsoleAction::SetRotarySpeed(2),
    )
    .expect("set rotary fast");
    assert_eq!(
        ws_state.core_state.active_engine().rotary.speed_mode,
        RotarySpeedMode::TremoloFast
    );

    let mut rt_proc =
        TonewheelOrganStudioProcessor::from_core_state(48_000.0, &ws_state.core_state);
    assert!(bridge.apply_pending_params_rt(&mut rt_proc));
    let mut off_proc = rt_proc.clone();

    let total_frames = BLOCK_FRAMES * 8;
    let events = [
        OrganMidiEvent::NoteOn {
            frame_offset: 0,
            midi_note: 60,
            velocity: 0.9,
        },
        OrganMidiEvent::NoteOn {
            frame_offset: 0,
            midi_note: 64,
            velocity: 0.85,
        },
        OrganMidiEvent::NoteOn {
            frame_offset: 0,
            midi_note: 67,
            velocity: 0.85,
        },
        OrganMidiEvent::ControlChange {
            frame_offset: BLOCK_FRAMES * 4,
            controller: 11,
            value_u7: 102,
        },
    ];

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    for chunk in 0..(total_frames / BLOCK_FRAMES) {
        let s = chunk * BLOCK_FRAMES;
        let e = s + BLOCK_FRAMES;
        for ev in &events {
            match *ev {
                OrganMidiEvent::NoteOn {
                    frame_offset,
                    midi_note,
                    velocity,
                } if frame_offset == s => {
                    rt_proc.note_on(midi_note, f64::from(velocity));
                }
                OrganMidiEvent::ControlChange {
                    frame_offset,
                    controller,
                    value_u7,
                } if frame_offset == s => {
                    rt_proc.control_change(controller, value_u7);
                }
                _ => {}
            }
        }
        let tel = rt_proc.process_block_stereo(&mut rt_l[s..e], &mut rt_r[s..e]);
        bridge.push_dsp_telemetry_rt(&tel);
    }

    let snapped = bridge.pull_ui_telemetry();
    feed_telemetry_to_canvas(&snapped, &mut ws_state.canvas_state);
    assert!(bridge.telemetry_generation() >= 8);
    assert!(ws_state.canvas_state.output_peak_l.is_finite());

    let offline = off_proc.render_offline_stereo(&events, total_frames);
    let mut max_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        max_diff = max_diff
            .max((rt_l[i] - offline.left[i]).abs())
            .max((rt_r[i] - offline.right[i]).abs());
    }
    assert!(
        max_diff <= 1.0e-6,
        "RT vs offline organ diff exceeded 1e-6: {max_diff}"
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.tonewheel_organ_studio_drawer_active);
    ws.layout.select_tonewheel_organ_studio_tab();
    assert!(ws.layout.tonewheel_organ_studio_drawer_active);
    assert!(ws.layout.bottom_drawer_open);

    let shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = shell_bridge.snapshot();
    let telemetry = shell_bridge.workspace_telemetry();
    let collab = shell_bridge.collab_status();
    let summary = ControlInspectSummary::from_workspace(
        &snapshot,
        &make_test_project(),
        unbound_app::prelude::ThemeKind::Dark,
        &ws,
        &telemetry,
        &collab,
        None,
        0,
    );
    assert!(summary.tonewheel_organ_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "tonewheel_organ_studio");

    let viewport = Vec2::new(1280.0, 1020.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = TonewheelOrganStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_tonewheel_organ_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= ORGAN_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= ORGAN_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "Wave-1",
        "Wave-2",
        "RFC",
        "DSP",
        "JSON",
        "API",
        "TODO",
        "FIXME",
        "W4",
        "W5",
        "M12",
        "ORGAN",
        "RPM",
        "BPM",
        "extra_fields",
        "struct",
        "enum",
    ];
    let console_singles = [
        COPY_CONSOLE_TITLE,
        COPY_ROTARY_TITLE,
        COPY_PERCUSSION_TITLE,
        COPY_SCANNER_TITLE,
        COPY_KNOB_CONSOLE_TITLE,
        COPY_ACC_ROOT,
        COPY_ACC_CANVAS,
    ];
    let slices: [&[&str]; 7] = [
        STUDIO_UI_COPY_CATALOG,
        CANVAS_UI_COPY_CATALOG,
        &console_singles,
        &COPY_PRESET_CATEGORIES,
        &COPY_PRESET_NAMES,
        &COPY_TONEWHEEL_MODELS,
        &COPY_MANUAL_NAMES,
    ];
    for catalog in slices {
        for &entry in catalog {
            assert!(!entry.trim().is_empty(), "empty UI copy entry");
            for term in forbidden {
                assert!(
                    !entry.contains(term),
                    "forbidden internal jargon '{term}' found in UI copy '{entry}'"
                );
            }
        }
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("TONEWHEEL_ORGAN_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create tonewheel organ studio capture dir");
    }

    let width = 1280_u32;
    let height = 1020_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("tonewheel_organ_studio_dark_1280x1020", DawThemeId::Dark),
        ("tonewheel_organ_studio_light_1280x1020", DawThemeId::Light),
        (
            "tonewheel_organ_studio_warm_analog_1280x1020",
            DawThemeId::WarmAnalog,
        ),
        (
            "tonewheel_organ_studio_high_contrast_1280x1020",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = TonewheelOrganStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_tonewheel_organ_studio_render_stats(
            &state,
            Vec2::new(width as f32, height as f32),
            theme_id,
        );
        assert!(stats.total_primitives <= ORGAN_STUDIO_COMBINED_MAX_PRIMITIVES);

        let app = TonewheelOrganStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render tonewheel organ studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TONEWHEEL_ORGAN_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TONEWHEEL_ORGAN_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TONEWHEEL_ORGAN_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save tonewheel organ studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_organ_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/tonewheel_organ_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_tonewheel_organ_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/tonewheel_organ_studio.rs",
        "crates/unbound-daw-audio/src/tonewheel_organ_rt.rs",
        "crates/unbound-daw/src/bridge/tonewheel_organ_studio_bridge.rs",
        "crates/unbound-daw/src/views/tonewheel_organ_studio_ui/mod.rs",
    ];

    let forbidden_comment = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern"].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_todo = ["to", "do!("].concat();
    let forbidden_unimplemented = ["un", "implemented!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 organ source file");
        assert!(
            !src.contains(&forbidden_comment),
            "line comment found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_block),
            "block comment found in {rel}"
        );
        assert!(!src.contains(&forbidden_unsafe), "unsafe found in {rel}");
        assert!(!src.contains(&forbidden_extern), "extern found in {rel}");
        assert!(!src.contains(&forbidden_hashmap), "HashMap found in {rel}");
        assert!(!src.contains(&forbidden_hashset), "HashSet found in {rel}");
        assert!(!src.contains(&forbidden_unwrap), "unwrap found in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect found in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic found in {rel}");
        assert!(!src.contains(&forbidden_todo), "todo found in {rel}");
        assert!(
            !src.contains(&forbidden_unimplemented),
            "unimplemented found in {rel}"
        );
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
        assert!(
            !src.contains(&forbidden_rgba8),
            "hardcoded Rgba8::new in {rel}"
        );
    }
}
