use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::rtpc_transition_panel_ui::copy::{
    COPY_SYNC_NEXT_BAR, UI_COPY_CATALOG, format_diag_badge, format_ducking_readout,
    format_percent_norm, next_sync_label,
};
use crate::views::rtpc_transition_panel_ui::{
    ADAPTIVE_STUDIO_COMBINED_MAX_PRIMITIVES, KEY_RTPC_PANEL_CANVAS, KEY_RTPC_PANEL_ROOT,
    REGION_A_MAX_PRIMITIVES, REGION_B_MAX_PRIMITIVES, REGION_C_MAX_PRIMITIVES,
    RTPC_PANEL_UI_MAX_PRIMITIVES, RtpcPanelColors, RtpcTransitionPanelAction,
    RtpcTransitionPanelState, RtpcTransitionPanelView, apply_rtpc_panel_action,
    build_rtpc_transition_panel_commands, build_rtpc_transition_panel_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct RtpcPanelTestApp {
    state: RtpcTransitionPanelState,
    width: f32,
    height: f32,
}

impl RtpcPanelTestApp {
    fn new(state: RtpcTransitionPanelState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for RtpcPanelTestApp {
    type State = RtpcTransitionPanelState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<RtpcTransitionPanelAction>(ctx) {
            apply_rtpc_panel_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ =
            build_rtpc_transition_panel_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("rtpc_transition_panel_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read panel dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
    assert_eq!(files.len(), 9);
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
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden kw u found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden kw e found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in {file_name}"
            );
            assert!(!content.contains(panic_macro), "panic found in {file_name}");
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "ADAPTIVE-W1",
        "ADAPTIVE-W2",
        "ADAPTIVE-W3",
        "ADAPTIVE-W4",
        "ADAPTIVE-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "CSV",
        "DSP",
        "RTPC",
        "OffscreenTestHarness",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());

    assert_eq!(format_diag_badge(0), "拓扑正常");
    assert_eq!(format_diag_badge(3), "告警 3 项");
    assert_eq!(format_ducking_readout(0.0), "闪避 0.0 dB");
    assert_eq!(format_ducking_readout(-3.5), "闪避 -3.5 dB");
    assert_eq!(format_ducking_readout(f32::NAN), "闪避 0.0 dB");
    assert_eq!(format_percent_norm(0.78), "78%");
    assert_eq!(format_percent_norm(f32::NAN), "0%");
    assert_eq!(next_sync_label(COPY_SYNC_NEXT_BAR), "进入点");
}

#[test]
fn rtpc_panel_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = RtpcPanelColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);

        let mut distinct = BTreeSet::new();
        for c in [
            colors.fader_target_cursor,
            colors.fader_smooth_cursor,
            colors.stinger_queued,
        ] {
            distinct.insert((c.r, c.g, c.b));
        }
        assert!(distinct.len() >= 2);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = RtpcPanelColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn rtpc_panel_full_load_primitive_budget_four_themes_dual_res() {
    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = RtpcTransitionPanelState::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = RtpcTransitionPanelView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.region_a_primitives <= REGION_A_MAX_PRIMITIVES);
            assert!(stats.region_b_primitives <= REGION_B_MAX_PRIMITIVES);
            assert!(stats.region_c_primitives <= REGION_C_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= RTPC_PANEL_UI_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.total_primitives + 1350 <= ADAPTIVE_STUDIO_COMBINED_MAX_PRIMITIVES);

            let via_fn = build_rtpc_transition_panel_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn rtpc_panel_actions_update_state_deterministically() {
    let mut state = RtpcTransitionPanelState::demo_full_load(DawThemeId::Dark);
    apply_rtpc_panel_action(
        &mut state,
        &RtpcTransitionPanelAction::SetRtpcNorm {
            rtpc_id: 1,
            value_norm: 0.95,
        },
    );
    assert_eq!(state.faders[0].formatted_value, "95%");

    apply_rtpc_panel_action(
        &mut state,
        &RtpcTransitionPanelAction::SelectState {
            group_id: 1,
            value_id: 4,
        },
    );
    let active_states: Vec<_> = state
        .state_switch_buttons
        .iter()
        .filter(|b| !b.is_switch && b.is_active)
        .collect();
    assert_eq!(active_states.len(), 1);
    assert_eq!(active_states[0].value_name_zh, "首领战");

    apply_rtpc_panel_action(
        &mut state,
        &RtpcTransitionPanelAction::SelectSwitch {
            group_id: 2,
            value_id: 4,
        },
    );
    let active_switches: Vec<_> = state
        .state_switch_buttons
        .iter()
        .filter(|b| b.is_switch && b.is_active)
        .collect();
    assert_eq!(active_switches.len(), 1);
    assert_eq!(active_switches[0].value_name_zh, "水下");

    apply_rtpc_panel_action(&mut state, &RtpcTransitionPanelAction::TriggerStinger(3));
    assert!(state.stingers[2].is_queued);

    apply_rtpc_panel_action(&mut state, &RtpcTransitionPanelAction::SelectRuleRow(104));
    assert!(
        state
            .rule_rows
            .iter()
            .any(|r| r.rule_id == 104 && r.selected)
    );

    let prev_sync = state.rule_rows[3].sync_label_zh.clone();
    apply_rtpc_panel_action(
        &mut state,
        &RtpcTransitionPanelAction::CycleRuleSyncPolicy(104),
    );
    assert_ne!(state.rule_rows[3].sync_label_zh, prev_sync);

    let prev_replay = state.scenario_replaying;
    apply_rtpc_panel_action(&mut state, &RtpcTransitionPanelAction::ToggleScenarioReplay);
    assert_eq!(state.scenario_replaying, !prev_replay);

    apply_rtpc_panel_action(&mut state, &RtpcTransitionPanelAction::ExportScenarioJson);
    assert!(state.status_summary_zh.contains("导出"));
    apply_rtpc_panel_action(&mut state, &RtpcTransitionPanelAction::ExportScenarioCsv);
    assert!(state.status_summary_zh.contains("表格"));
}

#[test]
fn rtpc_panel_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("RTPC_PANEL_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create rtpc panel capture dir");
    }

    let cases = [
        (
            "rtpc_transition_panel_dark_1280x800",
            DawThemeId::Dark,
            RtpcTransitionPanelState::demo_full_load(DawThemeId::Dark),
            1280u32,
            800u32,
        ),
        (
            "rtpc_transition_panel_light_1280x800",
            DawThemeId::Light,
            RtpcTransitionPanelState::demo_full_load(DawThemeId::Light),
            1280u32,
            800u32,
        ),
        (
            "rtpc_transition_panel_dark_1024x720",
            DawThemeId::Dark,
            RtpcTransitionPanelState::demo_with_warnings(DawThemeId::Dark),
            1024u32,
            720u32,
        ),
        (
            "rtpc_transition_panel_light_1024x720",
            DawThemeId::Light,
            RtpcTransitionPanelState::demo_with_warnings(DawThemeId::Light),
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = RtpcPanelTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render rtpc transition panel frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_RTPC_PANEL_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_RTPC_PANEL_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save rtpc panel png");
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
