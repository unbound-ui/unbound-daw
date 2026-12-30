use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::arrangement_ergonomics::{
    CrossfadeCurveKind, RippleEditMode, snapshot_project,
};
use unbound_daw_core::model::Project;
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use super::{
    ArrangementErgonomicsAction, ArrangementErgonomicsTab, ArrangementErgonomicsViewState,
    ArrangementErgonomicsViewportMetrics, MAX_ARRANGEMENT_CANVAS_PRIMITIVES, UI_COPY_CATALOG,
    build_arrangement_ergonomics_panel, build_arranger_chain_commands,
    build_crossfade_curve_commands, build_ripple_timeline_commands, sample_demo_workspace,
};

struct ArrangementErgonomicsHarnessApp {
    project: Project,
    state: ArrangementErgonomicsViewState,
    metrics: ArrangementErgonomicsViewportMetrics,
}

impl ArrangementErgonomicsHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32) -> Self {
        let (project, state) = sample_demo_workspace(theme);
        Self {
            project,
            state,
            metrics: ArrangementErgonomicsViewportMetrics::from_viewport(width, height, 1.0),
        }
    }
}

impl Application for ArrangementErgonomicsHarnessApp {
    type State = ArrangementErgonomicsViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ArrangementErgonomicsAction>(ctx) {
            state.apply_action(&mut self.project, action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_arrangement_ergonomics_panel(&self.project, state, self.metrics, builder);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "WF-E3",
        "Ripple",
        "Crossfade",
        "Arranger",
        "Flatten",
        "Undo",
        "Redo",
        "Tick",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "PPQ",
        "ViewBuilder",
        "Draw2d",
        "AudioClip",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI 文案应包含自然中文: {entry}"
        );
        for banned in forbidden {
            assert!(
                !entry.contains(banned),
                "UI 文案不得包含内部黑话或英文缩写 {banned}: {entry}"
            );
        }
    }
}

#[test]
fn view_actions_update_ripple_crossfade_chain_and_undo_cleanly() {
    let (mut project, mut state) = sample_demo_workspace(ThemeKind::Dark);
    let initial_snap = snapshot_project(&project).expect("initial snap");

    state.apply_action(
        &mut project,
        ArrangementErgonomicsAction::SelectTab(ArrangementErgonomicsTab::AutoCrossfade),
    );
    assert_eq!(state.active_tab, ArrangementErgonomicsTab::AutoCrossfade);

    state.apply_action(
        &mut project,
        ArrangementErgonomicsAction::SetRippleMode(RippleEditMode::SingleTrack),
    );
    assert_eq!(state.ripple_config.mode, RippleEditMode::SingleTrack);

    state.apply_action(
        &mut project,
        ArrangementErgonomicsAction::SetCrossfadeCurve(CrossfadeCurveKind::SCurve),
    );
    assert_eq!(
        state.crossfade_config.default_curve,
        CrossfadeCurveKind::SCurve
    );

    state.apply_action(
        &mut project,
        ArrangementErgonomicsAction::SetCrossfadeCenterBias(0.35),
    );
    assert!((state.crossfade_center_bias - 0.35).abs() < 1e-6);

    state.apply_action(
        &mut project,
        ArrangementErgonomicsAction::ApplyRippleInsertTwoBars,
    );
    assert!(state.history.can_undo());

    state.apply_action(&mut project, ArrangementErgonomicsAction::Undo);
    let restored = snapshot_project(&project).expect("restored");
    assert_eq!(restored.project_json, initial_snap.project_json);

    let first_entry = state.chain_plan.entries[0].id;
    state.apply_action(
        &mut project,
        ArrangementErgonomicsAction::IncrementChainRepeat(first_entry),
    );
    assert_eq!(state.chain_plan.entries[0].repeat_count, 2);

    state.apply_action(
        &mut project,
        ArrangementErgonomicsAction::FlattenArrangerChain,
    );
    assert!(state.last_flatten_report.is_some());
}

#[test]
fn canvas_primitives_stay_within_budget() {
    let (project, state) = sample_demo_workspace(ThemeKind::Dark);
    let ripple_cmds = build_ripple_timeline_commands(&project, &state, 1200.0, 156.0);
    let fade_cmds = build_crossfade_curve_commands(&state, 580.0, 196.0);
    let chain_cmds = build_arranger_chain_commands(&project, &state, 580.0, 76.0);

    assert!(!ripple_cmds.is_empty());
    assert!(!fade_cmds.is_empty());
    assert!(!chain_cmds.is_empty());
    assert!(ripple_cmds.len() <= MAX_ARRANGEMENT_CANVAS_PRIMITIVES);
    assert!(fade_cmds.len() <= MAX_ARRANGEMENT_CANVAS_PRIMITIVES);
    assert!(chain_cmds.len() <= MAX_ARRANGEMENT_CANVAS_PRIMITIVES);
}

#[test]
fn offscreen_vulkan_dark_light_render_and_capture() {
    let specs = [
        (
            ThemeKind::Dark,
            1280u32,
            800u32,
            "arrangement_ergonomics_dark_1280x800.png",
        ),
        (
            ThemeKind::Light,
            1280u32,
            800u32,
            "arrangement_ergonomics_light_1280x800.png",
        ),
        (
            ThemeKind::Dark,
            1024u32,
            720u32,
            "arrangement_ergonomics_dark_1024x720.png",
        ),
        (
            ThemeKind::Light,
            1024u32,
            720u32,
            "arrangement_ergonomics_light_1024x720.png",
        ),
    ];

    let mut dark_1280 = None;
    let mut light_1280 = None;

    for (theme, w, h, filename) in specs {
        let app = ArrangementErgonomicsHarnessApp::new(theme, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");
        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Ok(out_dir) = std::env::var("ARRANGEMENT_ERGONOMICS_CAPTURE_DIR") {
            let dir = PathBuf::from(out_dir);
            std::fs::create_dir_all(&dir).expect("create capture dir");
            img.save_png(dir.join(filename)).expect("save png");
        }

        if w == 1280 && h == 800 {
            if theme == ThemeKind::Dark {
                dark_1280 = Some(img);
            } else {
                light_1280 = Some(img);
            }
        }
    }

    if let (Some(dark_img), Some(light_img)) = (dark_1280, light_1280) {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(light_img.diff_region_ratio(&dark_img, full_rect, 4) > 0.05);
    }
}
