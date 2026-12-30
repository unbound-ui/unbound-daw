use std::fs;
use std::path::PathBuf;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ThemeKind,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};
use crate::views::tuning_wheel_ui::layout::{TuningWheelLayout, hit_test_tuning_wheel};
use crate::views::tuning_wheel_ui::model::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_CHART_TITLE, COPY_CHART_UNIT, COPY_EMPTY_DEGREES,
    COPY_HEADER_SUBTITLE, COPY_HEADER_TITLE, COPY_HINT_FOOTER, COPY_LEGEND_ACTIVE,
    COPY_LEGEND_NEGATIVE, COPY_LEGEND_POSITIVE, COPY_LEGEND_PULL, COPY_NO_CHORD, COPY_PURITY_FAIR,
    COPY_PURITY_HIGH, COPY_PURITY_TENSE, COPY_TOGGLE_GHOST_TICKS, COPY_TOGGLE_PULL_OVERLAY,
    KEY_TUNING_WHEEL_CANVAS, KEY_TUNING_WHEEL_ROOT, MAX_TUNING_WHEEL_PRIMITIVES, TuningWheelAction,
    TuningWheelViewState,
};
use crate::views::tuning_wheel_ui::render::{
    build_tuning_wheel_view, render_tuning_wheel_canvas, tuning_wheel_contrast_pairs,
};

struct TuningWheelHarnessApp {
    state: TuningWheelViewState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
}

impl TuningWheelHarnessApp {
    fn new(state: TuningWheelViewState, theme_id: DawThemeId, width: f32, height: f32) -> Self {
        Self {
            state,
            theme_id,
            width,
            height,
        }
    }
}

impl Application for TuningWheelHarnessApp {
    type State = TuningWheelViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<TuningWheelAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let tokens = tokens_for(self.theme_id);
        build_tuning_wheel_view(state, tokens, self.width, self.height, view);
    }
}

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("tuning_wheel_ui")
}

#[test]
fn edo31_full_load_stays_within_primitive_budget() {
    let state = TuningWheelViewState::sample_edo31_full_load();
    assert_eq!(state.degrees.len(), 31);
    assert_eq!(state.chord_links.len(), 15);
    for theme in DawThemeId::ALL {
        let tokens = tokens_for(theme);
        let cmds = render_tuning_wheel_canvas(&state, tokens, 1280.0, 800.0);
        assert!(
            !cmds.is_empty() && cmds.len() <= MAX_TUNING_WHEEL_PRIMITIVES,
            "theme {:?} emitted {} primitives (budget {})",
            theme,
            cmds.len(),
            MAX_TUNING_WHEEL_PRIMITIVES
        );
    }
}

#[test]
fn hit_test_covers_degree_nodes_toggles_and_bars() {
    let state = TuningWheelViewState::sample_just_intonation();
    let layout = TuningWheelLayout::compute(1280.0, 800.0);

    let ghost_cx = layout.toggle_ghost_rect.origin.x + layout.toggle_ghost_rect.width() * 0.5;
    let ghost_cy = layout.toggle_ghost_rect.origin.y + layout.toggle_ghost_rect.height() * 0.5;
    assert_eq!(
        hit_test_tuning_wheel(&state, 1280.0, 800.0, ghost_cx, ghost_cy),
        Some(TuningWheelAction::Toggle12TetGhostTicks)
    );

    let pull_cx = layout.toggle_pull_rect.origin.x + layout.toggle_pull_rect.width() * 0.5;
    let pull_cy = layout.toggle_pull_rect.origin.y + layout.toggle_pull_rect.height() * 0.5;
    assert_eq!(
        hit_test_tuning_wheel(&state, 1280.0, 800.0, pull_cx, pull_cy),
        Some(TuningWheelAction::ToggleAdaptivePullOverlay)
    );

    let node_pos =
        layout.degree_node_position(state.degrees[4].cents_in_period, state.period_cents);
    assert_eq!(
        hit_test_tuning_wheel(&state, 1280.0, 800.0, node_pos.x, node_pos.y),
        Some(TuningWheelAction::AuditionDegree(4))
    );

    let bar_row = layout.bar_row_rect(7, state.degrees.len());
    assert_eq!(
        hit_test_tuning_wheel(
            &state,
            1280.0,
            800.0,
            bar_row.origin.x + bar_row.width() * 0.5,
            bar_row.origin.y + bar_row.height() * 0.5
        ),
        Some(TuningWheelAction::SelectDegree(7))
    );

    assert_eq!(hit_test_tuning_wheel(&state, 1280.0, 800.0, 2.0, 2.0), None);
}

#[test]
fn state_apply_action_updates_selection_and_overlays() {
    let mut state = TuningWheelViewState::sample_just_intonation();
    assert!(state.show_12tet_ghost_ticks);
    assert!(state.apply_action(TuningWheelAction::Toggle12TetGhostTicks));
    assert!(!state.show_12tet_ghost_ticks);

    assert!(state.show_adaptive_pull_overlay);
    assert!(state.apply_action(TuningWheelAction::ToggleAdaptivePullOverlay));
    assert!(!state.show_adaptive_pull_overlay);

    assert!(state.apply_action(TuningWheelAction::SelectDegree(2)));
    assert_eq!(state.selected_degree, Some(2));

    assert!(state.apply_action(TuningWheelAction::AuditionDegree(5)));
    assert!(state.degrees[5].is_active);
    assert!(state.apply_action(TuningWheelAction::ReleaseAuditionDegree(5)));
    assert!(!state.degrees[5].is_active);
}

#[test]
fn all_four_themes_pass_contrast_checks() {
    for theme in DawThemeId::ALL {
        let tokens = tokens_for(theme);
        let min_body = theme.min_body_contrast_ratio();
        let min_ui = theme.min_ui_contrast_ratio();
        for (slot, fg, bg, is_text) in tuning_wheel_contrast_pairs(tokens) {
            let ratio = contrast_ratio(fg, bg);
            let required = if is_text { min_body } else { min_ui };
            assert!(
                ratio >= required,
                "theme {:?} slot {} contrast {:.2} < {:.2}",
                theme,
                slot,
                ratio,
                required
            );
        }
    }
}

#[test]
fn source_guard_enforces_purity_comments_theme_and_copy_rules() {
    let dir = module_dir();
    let files = ["mod.rs", "model.rs", "layout.rs", "render.rs", "tests.rs"];
    let forbidden_comment_tokens = [concat!("/", "/"), concat!("/", "*")];
    let forbidden_prod_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("un", "implemented!("),
        concat!("is_", "dark"),
        concat!("Draw2dColor::", "Rgba"),
    ];

    for file in files {
        let src = fs::read_to_string(dir.join(file)).expect("read module source");
        for tok in forbidden_comment_tokens {
            assert!(!src.contains(tok), "comment token found in {file}");
        }
        if file != "tests.rs" {
            for tok in forbidden_prod_tokens {
                assert!(!src.contains(tok), "forbidden token {tok} found in {file}");
            }
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let all_copy = [
        COPY_HEADER_TITLE,
        COPY_HEADER_SUBTITLE,
        COPY_CHART_TITLE,
        COPY_CHART_UNIT,
        COPY_TOGGLE_GHOST_TICKS,
        COPY_TOGGLE_PULL_OVERLAY,
        COPY_LEGEND_ACTIVE,
        COPY_LEGEND_POSITIVE,
        COPY_LEGEND_NEGATIVE,
        COPY_LEGEND_PULL,
        COPY_EMPTY_DEGREES,
        COPY_HINT_FOOTER,
        COPY_PURITY_HIGH,
        COPY_PURITY_FAIR,
        COPY_PURITY_TENSE,
        COPY_NO_CHORD,
        COPY_ACC_ROOT,
        COPY_ACC_CANVAS,
    ];
    let banned = [
        "TODO",
        "FIXME",
        "RFC",
        "Issue",
        "TUNING-W4",
        "ViewBuilder",
        "Draw2d",
        "OffscreenTestHarness",
        "debug",
    ];
    for text in all_copy {
        assert!(!text.trim().is_empty());
        for word in banned {
            assert!(!text.contains(word), "jargon {word} in {text}");
        }
    }
}

#[test]
fn offscreen_renders_dark_and_light_two_viewports() {
    let out_dir = std::env::var_os("UNBOUND_TUNING_WHEEL_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [("1280x800", 1280u32, 800u32), ("1024x720", 1024u32, 720u32)];

    for (vp_slug, width, height) in viewports {
        let mut samples = Vec::new();
        for (theme_id, theme_slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = TuningWheelViewState::sample_edo31_full_load();
            let app = TuningWheelHarnessApp::new(state, theme_id, width as f32, height as f32);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            let kind: ThemeKind = theme_id.theme_kind();
            harness.runtime_mut().set_theme(kind);
            let img = harness
                .render_frame(0.0)
                .expect("render tuning wheel frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_TUNING_WHEEL_ROOT)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_TUNING_WHEEL_CANVAS)
                    .is_some()
            );
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("tuning-wheel-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save tuning wheel png");
            }

            let mut grid = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    grid.push(img.pixel(px, py));
                }
            }
            samples.push(grid);
        }
        if samples.len() == 2 {
            assert_ne!(
                samples[0], samples[1],
                "dark and light renders must differ for {vp_slug}"
            );
        }
    }
}
