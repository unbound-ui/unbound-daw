use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::vocal_harmony_model::{
    PRESET_ID_EIGHT_VOICE_WIDE_CHOIR, VocalHarmonyStudioState,
};
use unbound_daw_dsp::vocal_harmony_engine_dsp::VocalHarmonyTelemetrySnapshot;
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_choir_stage_ui::copy::UI_COPY_CATALOG;
use crate::views::vocal_choir_stage_ui::render::{
    KEY_VOCAL_CHOIR_STAGE_CANVAS, KEY_VOCAL_CHOIR_STAGE_ROOT,
    build_vocal_choir_stage_commands_with_stats, build_vocal_choir_stage_view,
    handle_pointer_event,
};
use crate::views::vocal_choir_stage_ui::state::{
    FORMANT_CURVE_MAX_PRIMITIVES, PROTECTION_PANEL_MAX_PRIMITIVES, STAGE_DISC_MAX_PRIMITIVES,
    VOCAL_CHOIR_STAGE_MAX_PRIMITIVES, VocalChoirStageAction, VocalChoirStageLayout,
    VocalChoirStageUiState, apply_stage_action,
};
use crate::views::vocal_choir_stage_ui::theme_bridge::VocalChoirStageColors;

struct VocalChoirStageTestApp {
    state: VocalChoirStageUiState,
    width: f32,
    height: f32,
}

impl VocalChoirStageTestApp {
    fn new(state: VocalChoirStageUiState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for VocalChoirStageTestApp {
    type State = VocalChoirStageUiState;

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
        build_vocal_choir_stage_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/vocal_choir_stage_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read vocal_choir_stage_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = source_files();
    assert_eq!(files.len(), 8);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source file");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden low-level keyword in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden ffi linkage keyword in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map type in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set type in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "forbidden unchecked unwrap in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "forbidden unchecked expect in {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "forbidden abort macro in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "TODO",
        "FIXME",
        "VOCALHARM",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "LPC",
        "PSOLA",
        "STFT",
        "Antares",
        "iZotope",
        concat!("un", "wrap"),
        concat!("pa", "nic"),
        concat!("Hash", "Map"),
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden jargon {token} found in copy entry: {entry}"
            );
        }
    }
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme_id in themes {
        let colors = VocalChoirStageColors::for_theme(theme_id);
        let primary_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let primary_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let secondary_on_panel = contrast_ratio(colors.text_secondary, colors.panel_bg);
        assert!(
            primary_on_card >= 4.5,
            "primary text on card failed contrast for {theme_id:?}: {primary_on_card}"
        );
        assert!(
            primary_on_panel >= 4.5,
            "primary text on panel failed contrast for {theme_id:?}: {primary_on_panel}"
        );
        assert!(
            secondary_on_panel >= 3.0,
            "secondary text on panel failed contrast for {theme_id:?}: {secondary_on_panel}"
        );
    }
}

#[test]
fn layout_states_and_primitive_budget_four_themes_two_resolutions() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in themes {
        let states = [
            VocalChoirStageUiState::empty_stage(theme_id),
            VocalChoirStageUiState::satb_quartet_showcase(theme_id),
            VocalChoirStageUiState::eight_voice_choir_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let layout = VocalChoirStageLayout::compute(viewport);
                for voice in &state.voices {
                    let pt = layout.stage_point_for_voice(voice.pan_norm, voice.depth_norm);
                    let dx = pt.x - layout.stage_disc_center.x;
                    let dy = pt.y - layout.stage_disc_center.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    assert!(
                        dist <= layout.stage_disc_radius,
                        "voice {} escaped stage disc: dist={dist}, r={}",
                        voice.slot,
                        layout.stage_disc_radius
                    );
                }

                let (cmds, stats) =
                    build_vocal_choir_stage_commands_with_stats(state, viewport, theme_id);
                assert!(stats.stage_primitives <= STAGE_DISC_MAX_PRIMITIVES);
                assert!(stats.formant_primitives <= FORMANT_CURVE_MAX_PRIMITIVES);
                assert!(stats.protection_primitives <= PROTECTION_PANEL_MAX_PRIMITIVES);
                assert!(stats.total_primitives <= VOCAL_CHOIR_STAGE_MAX_PRIMITIVES);
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(stats.total_primitives >= 80);
            }
        }
    }
}

#[test]
fn studio_state_bridge_and_pointer_interaction() {
    let mut studio = VocalHarmonyStudioState::default();
    studio
        .apply_builtin_preset(PRESET_ID_EIGHT_VOICE_WIDE_CHOIR)
        .expect("apply eight voice preset");
    let mut telemetry = VocalHarmonyTelemetrySnapshot {
        sibilance_bypass_active: 0.64,
        ..Default::default()
    };
    telemetry.voice_rms_db[0] = -8.5;
    telemetry.dry_formant_env[12] = 0.78;
    telemetry.shifted_formant_env[16] = 0.85;

    let mut state = VocalChoirStageUiState::from_studio_state_and_telemetry(
        DawThemeId::Dark,
        &studio,
        &telemetry,
        Some(0),
    );
    assert_eq!(state.enabled_voice_count(), 8);
    assert_eq!(state.selected_voice_slot, Some(0));

    let viewport = Vec2::new(1280.0, 800.0);
    let layout = VocalChoirStageLayout::compute(viewport);

    let v2 = &state.voices[2];
    let v2_pos = layout.stage_point_for_voice(v2.pan_norm, v2.depth_norm);
    let hit_select = handle_pointer_event(&state, viewport, v2_pos);
    assert_eq!(hit_select, Some(VocalChoirStageAction::SelectVoice(2)));
    apply_stage_action(&mut state, &VocalChoirStageAction::SelectVoice(2));
    assert_eq!(state.selected_voice_slot, Some(2));

    let toggle_center = Vec2::new(
        layout.protection_toggle_rect.origin.x + 12.0,
        layout.protection_toggle_rect.origin.y + 10.0,
    );
    let hit_toggle = handle_pointer_event(&state, viewport, toggle_center);
    assert_eq!(
        hit_toggle,
        Some(VocalChoirStageAction::ToggleBreathProtection)
    );
    let before_enabled = state.protection.enabled;
    apply_stage_action(&mut state, &VocalChoirStageAction::ToggleBreathProtection);
    assert_eq!(state.protection.enabled, !before_enabled);

    let drag_target = Vec2::new(
        layout.stage_disc_center.x + 28.0,
        layout.stage_disc_center.y - 18.0,
    );
    let hit_move = handle_pointer_event(&state, viewport, drag_target);
    assert!(matches!(
        hit_move,
        Some(VocalChoirStageAction::MoveVoiceStage { slot: 2, .. })
    ));
    if let Some(action) = hit_move {
        apply_stage_action(&mut state, &action);
    }

    let lead_pos = layout.lead_center_pos();
    let hit_lead = handle_pointer_event(&state, viewport, lead_pos);
    assert_eq!(hit_lead, Some(VocalChoirStageAction::SelectLeadCenter));
    apply_stage_action(&mut state, &VocalChoirStageAction::SelectLeadCenter);
    assert_eq!(state.selected_voice_slot, None);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("VOCAL_CHOIR_STAGE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocal choir stage capture dir");
    }

    let dark_1280 = VocalChoirStageUiState::eight_voice_choir_showcase(DawThemeId::Dark);
    let mut light_1280 = VocalChoirStageUiState::eight_voice_choir_showcase(DawThemeId::Light);
    light_1280.selected_voice_slot = Some(3);
    light_1280.refresh_shifted_envelope_from_selection();
    light_1280.protection.sibilance_bypass_active = 0.24;

    let mut dark_1024 = VocalChoirStageUiState::satb_quartet_showcase(DawThemeId::Dark);
    dark_1024.voices[1].soloed = true;
    dark_1024.protection.sibilance_bypass_active = 0.82;

    let mut light_1024 = VocalChoirStageUiState::satb_quartet_showcase(DawThemeId::Light);
    light_1024.selected_voice_slot = Some(2);
    light_1024.refresh_shifted_envelope_from_selection();

    let cases = [
        (
            "vocal_choir_stage_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "vocal_choir_stage_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "vocal_choir_stage_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "vocal_choir_stage_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = VocalChoirStageTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocal choir stage frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_CHOIR_STAGE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_CHOIR_STAGE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save vocal choir stage png");
        }
        if width == 1280 {
            pair_1280.push(img);
        }
    }

    if pair_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(pair_1280[0].diff_region_ratio(&pair_1280[1], full_rect, 4) > 0.15);
    }
}
