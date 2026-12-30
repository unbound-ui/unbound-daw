use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::adaptive_music_graph_ui::copy::UI_COPY_CATALOG;
use crate::views::adaptive_music_graph_ui::render::{
    KEY_ADAPTIVE_GRAPH_CANVAS, KEY_ADAPTIVE_GRAPH_ROOT,
    build_adaptive_music_graph_commands_with_stats, build_adaptive_music_graph_view,
    handle_pointer_event,
};
use crate::views::adaptive_music_graph_ui::state::{
    ADAPTIVE_GRAPH_CANVAS_MAX_PRIMITIVES, ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES,
    ADAPTIVE_TRANSITION_PREVIEW_MAX_PRIMITIVES, AdaptiveMusicGraphAction, AdaptiveMusicGraphLayout,
    AdaptiveMusicGraphUiState, SegmentNodeVm, TransitionEdgeVm, VerticalLayerMeterVm,
    apply_graph_action,
};
use crate::views::adaptive_music_graph_ui::theme_bridge::AdaptiveGraphColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct AdaptiveGraphTestApp {
    state: AdaptiveMusicGraphUiState,
    width: f32,
    height: f32,
}

impl AdaptiveGraphTestApp {
    fn new(state: AdaptiveMusicGraphUiState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for AdaptiveGraphTestApp {
    type State = AdaptiveMusicGraphUiState;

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
        build_adaptive_music_graph_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/adaptive_music_graph_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read adaptive_music_graph_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn build_stress_state(theme_id: DawThemeId) -> AdaptiveMusicGraphUiState {
    let mut nodes = Vec::new();
    for i in 0..16u32 {
        let col = i % 4;
        let row = i / 4;
        nodes.push(SegmentNodeVm {
            segment_id: i + 1,
            name_zh: format!("音乐段落 {}", i + 1),
            bpm_label: format!("{} BPM · 4/4", 96 + i * 4),
            pos_norm: [col as f32 / 3.0, row as f32 / 3.0],
            is_active: i == 2,
            is_pending_dest: i == 5,
            is_selected: i == 2,
            has_diagnostic_warning: i % 5 == 0,
            play_progress_norm: 0.72,
        });
    }

    let mut edges = Vec::new();
    for i in 0..18u32 {
        edges.push(TransitionEdgeVm {
            rule_id: 200 + i,
            from_segment_id: (i % 12) + 1,
            to_segment_id: ((i + 3) % 12) + 1,
            sync_label_zh: "退出标记".to_string(),
            has_bridge_segment: i % 2 == 0,
            is_active_transition: i == 0,
        });
    }

    let mut layers = Vec::new();
    for i in 0..16u32 {
        layers.push(VerticalLayerMeterVm {
            layer_id: i + 1,
            name_zh: format!("分层轨道 {}", i + 1),
            rms_norm: 0.25 + ((i * 13) % 70) as f32 / 100.0,
            effective_gain_db: -12.0 + i as f32 * 0.9,
            muted: i % 7 == 0,
            soloed: i == 2,
        });
    }

    AdaptiveMusicGraphUiState {
        theme_id,
        nodes,
        edges,
        layers,
        preview_entry_cue_norm: 0.15,
        preview_exit_cue_norm: 0.68,
        preview_playhead_norm: 0.55,
        preview_crossfade_norm: Some(0.62),
        selected_segment_id: Some(3),
        selected_rule_id: Some(200),
    }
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
        "ADAPTIVE-W",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "RTPC",
        "Wwise",
        "FMOD",
        concat!("un", "wrap"),
        concat!("pa", "nic"),
        concat!("Hash", "Map"),
        "Pre-Entry",
        "Post-Exit",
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
        let colors = AdaptiveGraphColors::for_theme(theme_id);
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
fn full_load_primitive_budget_four_themes_two_resolutions() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in themes {
        let state = build_stress_state(theme_id);
        for viewport in viewports {
            let (cmds, stats) =
                build_adaptive_music_graph_commands_with_stats(&state, viewport, theme_id);
            assert!(stats.graph_primitives <= ADAPTIVE_GRAPH_CANVAS_MAX_PRIMITIVES);
            assert!(stats.preview_primitives <= ADAPTIVE_TRANSITION_PREVIEW_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.total_primitives > 100);
        }
    }
}

#[test]
fn pointer_interaction_and_state_actions() {
    let viewport = Vec2::new(1280.0, 800.0);
    let mut state = AdaptiveMusicGraphUiState::demo_showcase(DawThemeId::Dark);
    let layout = AdaptiveMusicGraphLayout::compute(viewport);

    let first_node_rect = layout.node_rect(state.nodes[0].pos_norm);
    let hit_node = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(
            first_node_rect.origin.x + 20.0,
            first_node_rect.origin.y + 20.0,
        ),
    );
    assert_eq!(hit_node, Some(AdaptiveMusicGraphAction::SelectSegment(1)));
    apply_graph_action(&mut state, &AdaptiveMusicGraphAction::SelectSegment(1));
    assert_eq!(state.selected_segment_id, Some(1));

    let row0 = layout.layer_row_rect(0);
    let mute0 = layout.layer_mute_rect(row0);
    let hit_mute = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(mute0.origin.x + 4.0, mute0.origin.y + 4.0),
    );
    assert_eq!(
        hit_mute,
        Some(AdaptiveMusicGraphAction::ToggleVerticalLayerMute(1))
    );
    apply_graph_action(
        &mut state,
        &AdaptiveMusicGraphAction::ToggleVerticalLayerMute(1),
    );
    assert!(state.layers[0].muted);

    let solo0 = layout.layer_solo_rect(row0);
    let hit_solo = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(solo0.origin.x + 4.0, solo0.origin.y + 4.0),
    );
    assert_eq!(
        hit_solo,
        Some(AdaptiveMusicGraphAction::ToggleVerticalLayerSolo(1))
    );
    apply_graph_action(
        &mut state,
        &AdaptiveMusicGraphAction::ToggleVerticalLayerSolo(1),
    );
    assert!(state.layers[0].soloed);

    let track = layout.timeline_track_rect();
    let hit_cue = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(
            track.origin.x + track.size.x * 0.80,
            track.origin.y + track.size.y * 0.5,
        ),
    );
    assert!(matches!(
        hit_cue,
        Some(AdaptiveMusicGraphAction::DragCueMarker {
            is_exit_cue: true,
            ..
        })
    ));
    apply_graph_action(
        &mut state,
        &AdaptiveMusicGraphAction::DragCueMarker {
            is_exit_cue: true,
            norm_pos: 0.82,
        },
    );
    assert!((state.preview_exit_cue_norm - 0.82).abs() < 0.001);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("ADAPTIVE_GRAPH_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create adaptive graph capture dir");
    }

    let dark_1280 = AdaptiveMusicGraphUiState::demo_showcase(DawThemeId::Dark);
    let mut light_1280 = AdaptiveMusicGraphUiState::demo_showcase(DawThemeId::Light);
    light_1280.preview_entry_cue_norm = 0.22;
    light_1280.preview_exit_cue_norm = 0.72;
    light_1280.preview_crossfade_norm = Some(0.45);

    let mut dark_1024 = AdaptiveMusicGraphUiState::demo_showcase(DawThemeId::Dark);
    dark_1024.preview_playhead_norm = 0.74;
    dark_1024.preview_crossfade_norm = Some(0.84);

    let light_1024 = AdaptiveMusicGraphUiState::demo_showcase(DawThemeId::Light);

    let cases = [
        (
            "adaptive_music_graph_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "adaptive_music_graph_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "adaptive_music_graph_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "adaptive_music_graph_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = AdaptiveGraphTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render adaptive music graph frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ADAPTIVE_GRAPH_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ADAPTIVE_GRAPH_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save adaptive graph png");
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
