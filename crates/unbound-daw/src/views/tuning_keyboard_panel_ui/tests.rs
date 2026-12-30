use std::path::{Path, PathBuf};

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::tuning_keyboard_panel_ui::layout::compute_tuning_keyboard_panel_layout;
use crate::views::tuning_keyboard_panel_ui::model::{
    ADAPTIVE_MODE_LABELS_ZH, AUDITION_TIMBRE_LABELS_ZH, REFERENCE_PITCH_PRESETS_HZ,
    TUNING_CATEGORY_LABELS_ZH, TuningKeyboardPanelAction, TuningKeyboardPanelState,
    UI_COPY_CATALOG, parse_pitch_step_input,
};
use crate::views::tuning_keyboard_panel_ui::render::{
    MAX_TUNING_KEYBOARD_PANEL_COMMANDS, render_tuning_keyboard_panel,
};
use crate::views::tuning_keyboard_panel_ui::{
    KEY_TUNING_KEYBOARD_PANEL_CANVAS, KEY_TUNING_KEYBOARD_PANEL_ROOT, build_tuning_keyboard_panel,
    hit_test_tuning_keyboard_panel,
};

#[test]
fn full_load_draw2d_commands_strictly_within_1050_budget() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0, 720.0), (680.0, 520.0)];
    let mut state = TuningKeyboardPanelState::full_load_sample();
    state.apply_action(&TuningKeyboardPanelAction::SelectPreset(
        "edo_31".to_string(),
    ));
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for (w, h) in viewports {
            let cmds = render_tuning_keyboard_panel(&state, tokens, w, h);
            assert!(!cmds.is_empty());
            assert!(
                cmds.len() <= MAX_TUNING_KEYBOARD_PANEL_COMMANDS,
                "theme {:?} viewport {}x{} exceeded 1050 budget: {}",
                theme_id,
                w,
                h,
                cmds.len()
            );
        }
    }
}

#[test]
fn all_four_daw_themes_meet_wcag_contrast_thresholds() {
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let min_ui = theme_id.min_ui_contrast_ratio();

        let body_pairs = [
            (
                "text.primary/surface.canvas",
                tokens.text.primary,
                tokens.surface.canvas,
            ),
            (
                "text.primary/surface.panel",
                tokens.text.primary,
                tokens.surface.panel,
            ),
            (
                "text.primary/surface.card",
                tokens.text.primary,
                tokens.surface.card,
            ),
            (
                "text.primary/surface.overlay",
                tokens.text.primary,
                tokens.surface.overlay,
            ),
            (
                "text.secondary/surface.panel",
                tokens.text.secondary,
                tokens.surface.panel,
            ),
            (
                "text.secondary/surface.card",
                tokens.text.secondary,
                tokens.surface.card,
            ),
            (
                "text.on_accent/accent.primary",
                tokens.text.on_accent,
                tokens.accent.primary,
            ),
            (
                "lcd.primary_digits/lcd.background",
                tokens.lcd.primary_digits,
                tokens.lcd.background,
            ),
        ];
        for (label, fg, bg) in body_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= min_body,
                "theme {:?} pair {label} contrast {ratio:.2} < {min_body:.1}",
                theme_id
            );
        }

        let ui_pairs = [
            (
                "accent.primary/surface.card",
                tokens.accent.primary,
                tokens.surface.card,
            ),
            (
                "border.strong/surface.card",
                tokens.border.strong,
                tokens.surface.card,
            ),
            (
                "border.control_border/surface.card",
                tokens.border.control_border,
                tokens.surface.card,
            ),
            (
                "status.success/surface.overlay",
                tokens.status.success,
                tokens.surface.overlay,
            ),
            (
                "status.warning/surface.overlay",
                tokens.status.warning,
                tokens.surface.overlay,
            ),
            (
                "status.error/surface.overlay",
                tokens.status.error,
                tokens.surface.overlay,
            ),
        ];
        for (label, fg, bg) in ui_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= min_ui,
                "theme {:?} pair {label} contrast {ratio:.2} < {min_ui:.1}",
                theme_id
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("TUNING", "-W"),
        concat!("R", "FC"),
        concat!("Iss", "ue"),
        concat!("A", "DR"),
        concat!("Draw", "2d"),
        concat!("BTree", "Map"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("crates", "/"),
    ];

    let all_copy = UI_COPY_CATALOG
        .iter()
        .copied()
        .chain(TUNING_CATEGORY_LABELS_ZH.iter().copied())
        .chain(ADAPTIVE_MODE_LABELS_ZH.iter().copied())
        .chain(AUDITION_TIMBRE_LABELS_ZH.iter().copied());

    for entry in all_copy {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }

    let state = TuningKeyboardPanelState::full_load_sample();
    for preset in &state.presets {
        for text in [preset.name_zh.as_str(), preset.category_label_zh.as_str()] {
            assert!(
                text.chars()
                    .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
                "preset text must contain Simplified Chinese characters: {text}"
            );
            for token in forbidden {
                assert!(
                    !text.contains(token),
                    "unexpected internal token {token} in preset text: {text}"
                );
            }
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/tuning_keyboard_panel_ui");
    let tok_rgba = concat!("Draw2dColor", "::", "Rgba");
    let tok_raw_block = concat!("un", "safe ");
    let tok_abi = concat!("ext", "ern ");
    let tok_umap = concat!("Hash", "Map");
    let tok_uset = concat!("Hash", "Set");
    let tok_line_comment = concat!("/", "/");
    let tok_block_open = concat!("/", "*");
    let tok_block_close = concat!("*", "/");
    let tok_dark_fn = concat!("is_dark", "_theme");
    let tok_if_dark = concat!("if ", "dark");
    let tok_uw = concat!(".un", "wrap(");
    let tok_ex = concat!(".ex", "pect(");
    let tok_pn = concat!("pan", "ic!(");
    let tok_td = concat!("to", "do!(");
    let tok_ui = concat!("unimplem", "ented!(");

    let entries = std::fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked_files = 0usize;
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            checked_files += 1;
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let content = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(!content.is_empty());
            assert!(
                !content.contains(tok_line_comment),
                "comment token found in {:?}",
                path
            );
            assert!(
                !content.contains(tok_block_open) && !content.contains(tok_block_close),
                "block comment token found in {:?}",
                path
            );
            assert!(
                !content.contains(tok_rgba),
                "hardcoded color literal found in {:?}",
                path
            );
            assert!(
                !content.contains(tok_dark_fn) && !content.contains(tok_if_dark),
                "dark theme branch found in {:?}",
                path
            );
            assert!(
                !content.contains(tok_raw_block),
                "forbidden keyword found in {:?}",
                path
            );
            assert!(
                !content.contains(tok_abi),
                "forbidden abi keyword found in {:?}",
                path
            );
            assert!(
                !content.contains(tok_umap) && !content.contains(tok_uset),
                "forbidden unordered collection found in {:?}",
                path
            );
            if file_name != "tests.rs" {
                assert!(
                    !content.contains(tok_uw)
                        && !content.contains(tok_ex)
                        && !content.contains(tok_pn)
                        && !content.contains(tok_td)
                        && !content.contains(tok_ui),
                    "forbidden panic-prone call found in production file {:?}",
                    path
                );
            }
        }
    }
    assert_eq!(checked_files, 5);
}

#[test]
fn hit_test_and_state_machine_interactions() {
    let mut state = TuningKeyboardPanelState::full_load_sample();
    let w = 1280.0;
    let h = 760.0;
    let layout = compute_tuning_keyboard_panel_layout(&state, w, h);

    let (cat_rect, cat_idx) = layout.category_tab_rects[1];
    let hit = hit_test_tuning_keyboard_panel(
        &state,
        w,
        h,
        cat_rect.origin.x + cat_rect.size.x * 0.5,
        cat_rect.origin.y + cat_rect.size.y * 0.5,
    );
    assert_eq!(
        hit,
        Some(TuningKeyboardPanelAction::SelectCategory(cat_idx))
    );
    if let Some(act) = hit {
        state.apply_action(&act);
    }
    assert_eq!(state.active_category_index, 1);
    assert_eq!(state.filtered_presets().len(), 3);

    let (ref_rect, hz) = layout.reference_preset_rects[1];
    assert!((hz - REFERENCE_PITCH_PRESETS_HZ[1]).abs() < 1e-6);
    let hit_ref = hit_test_tuning_keyboard_panel(
        &state,
        w,
        h,
        ref_rect.origin.x + ref_rect.size.x * 0.5,
        ref_rect.origin.y + ref_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_ref,
        Some(TuningKeyboardPanelAction::SetReferenceHz(432.0))
    );
    if let Some(act) = hit_ref {
        state.apply_action(&act);
    }
    assert!((state.selected_reference_hz - 432.0).abs() < 1e-6);

    let track = layout.adaptive_depth_track_rect;
    let hit_depth = hit_test_tuning_keyboard_panel(
        &state,
        w,
        h,
        track.origin.x + track.size.x * 0.5,
        track.origin.y + track.size.y * 0.5,
    );
    assert!(matches!(
        hit_depth,
        Some(TuningKeyboardPanelAction::SetAdaptiveDepth(v)) if (v - 0.5).abs() < 0.02
    ));
    if let Some(act) = hit_depth {
        state.apply_action(&act);
    }
    assert!((state.adaptive_depth - 0.5).abs() < 0.02);

    let (scl_import_rect, _) = &layout.exchange_button_rects[0];
    let hit_import = hit_test_tuning_keyboard_panel(
        &state,
        w,
        h,
        scl_import_rect.origin.x + scl_import_rect.size.x * 0.5,
        scl_import_rect.origin.y + scl_import_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_import,
        Some(TuningKeyboardPanelAction::RequestImportScl)
    );

    let initial_len = state.step_rows.len();
    state.apply_action(&TuningKeyboardPanelAction::AddScaleStep);
    assert_eq!(state.step_rows.len(), initial_len + 1);
    state.apply_action(&TuningKeyboardPanelAction::UpdateScaleStepInput {
        index: 0,
        value: "5/4".to_string(),
    });
    assert!(state.step_rows[0].is_ratio);
    assert!((state.step_rows[0].resolved_cents - 386.313_713_864_834_8).abs() < 1e-6);

    let parsed_zhonglv = parse_pitch_step_input("177147/131072");
    assert!(parsed_zhonglv.is_some());
    if let Some((cents, is_ratio)) = parsed_zhonglv {
        assert!(is_ratio);
        let expected = 1200.0 * (177_147.0_f64 / 131_072.0_f64).log2();
        assert!((cents - expected).abs() < 1e-9);
    }

    state.apply_action(&TuningKeyboardPanelAction::SortScaleSteps);
    for pair in state.step_rows.windows(2) {
        assert!(pair[0].resolved_cents <= pair[1].resolved_cents);
    }

    let len_before_remove = state.step_rows.len();
    state.apply_action(&TuningKeyboardPanelAction::RemoveScaleStep(0));
    assert_eq!(state.step_rows.len(), len_before_remove - 1);

    state.apply_action(&TuningKeyboardPanelAction::ResetToActivePreset);
    assert_eq!(state.step_rows.len(), 12);
}

struct TuningKeyboardPanelTestApp {
    state: TuningKeyboardPanelState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
}

impl TuningKeyboardPanelTestApp {
    fn new(theme_id: DawThemeId, width: f32, height: f32) -> Self {
        Self {
            state: TuningKeyboardPanelState::full_load_sample(),
            theme_id,
            width,
            height,
        }
    }
}

impl Application for TuningKeyboardPanelTestApp {
    type State = TuningKeyboardPanelState;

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
        build_tuning_keyboard_panel(state, self.theme_id, self.width, self.height, builder);
    }
}

#[test]
fn tuning_keyboard_panel_offscreen_render_dark_light_two_viewports_and_capture() {
    let capture_dir = std::env::var_os("TUNING_KEYBOARD_PANEL_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        let _ = std::fs::create_dir_all(dir);
    }

    let cases = [
        (
            "tuning_keyboard_panel_dark_1280x800",
            DawThemeId::Dark,
            1280u32,
            800u32,
        ),
        (
            "tuning_keyboard_panel_light_1280x800",
            DawThemeId::Light,
            1280u32,
            800u32,
        ),
        (
            "tuning_keyboard_panel_dark_1024x720",
            DawThemeId::Dark,
            1024u32,
            720u32,
        ),
        (
            "tuning_keyboard_panel_light_1024x720",
            DawThemeId::Light,
            1024u32,
            720u32,
        ),
    ];

    let mut rendered_1280 = Vec::new();
    for (name, theme_id, width, height) in cases {
        let app = TuningKeyboardPanelTestApp::new(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render tuning keyboard panel frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TUNING_KEYBOARD_PANEL_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TUNING_KEYBOARD_PANEL_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save tuning keyboard panel png");
        }
        if width == 1280 {
            rendered_1280.push(img);
        }
    }

    if rendered_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[1], full_rect, 4) > 0.15);
    }
}
