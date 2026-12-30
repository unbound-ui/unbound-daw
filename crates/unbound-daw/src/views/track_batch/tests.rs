use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_core::model::{GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::track_batch::{
    DARK_THEME_SURFACE_RGBA, LIGHT_THEME_SURFACE_RGBA, MIN_THEME_CONTRAST_RATIO, SequenceStyle,
    TRACK_BATCH_PALETTE, contrast_ratio,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::track_batch::copy::UI_COPY_CATALOG;
use crate::views::track_batch::state::TrackBatchPanelState;
use crate::views::track_batch::types::{
    KEY_TRACK_BATCH_ROOT, TrackBatchAction, TrackBatchTab, TrackBatchViewportMetrics,
};
use crate::views::track_batch::view::{
    build_gradient_preview_commands, build_pan_spread_commands, build_track_batch_panel,
};

fn fixture_project() -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("演示工程").expect("project name"),
        timebase,
    );
    let names = ["主鼓组", "低音贝斯", "电钢琴", "主唱人声"];
    for name in names {
        let id = project.id_allocator.allocate_track().expect("track id");
        let node_id = project.id_allocator.allocate_patch_node().expect("node id");
        project.tracks.insert(
            id,
            Track {
                id,
                name: NonEmptyString::new(name).expect("track name"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: 0,
                output_target: Default::default(),
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch: PatchGraph::new(PatchNode {
                    id: node_id,
                    kind: NodeKindId::new("audio.pass").expect("kind"),
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                }),
                clips: BTreeMap::new(),
                audio_clips: BTreeMap::new(),
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    project
}

struct TrackBatchHarnessApp {
    project: Project,
    state: TrackBatchPanelState,
    metrics: TrackBatchViewportMetrics,
}

impl Application for TrackBatchHarnessApp {
    type State = (Project, TrackBatchPanelState);

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        (self.project.clone(), self.state.clone())
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<TrackBatchAction>(ctx) {
            let _ = state.1.apply_action(&mut state.0, action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_track_batch_panel(&state.1, &state.0, self.metrics, builder);
    }
}

#[test]
fn ui_copy_catalog_is_pure_chinese_without_internal_jargon() {
    let forbidden = [
        "ADR-",
        "Issue",
        "PR ",
        "TODO",
        "FIXME",
        "M9-W3",
        "Scope Lock",
        "Dry-Run",
        "Track Preset",
        "Pan Spread",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy entry must contain Chinese text: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "copy entry must not leak internal token {token}: {entry}"
            );
        }
    }
}

#[test]
fn palette_all_16_swatches_meet_dark_and_light_contrast() {
    assert_eq!(TRACK_BATCH_PALETTE.len(), 16);
    for (idx, swatch) in TRACK_BATCH_PALETTE.iter().enumerate() {
        assert_eq!(usize::from(swatch.index), idx);
        let dark_ratio = contrast_ratio(swatch.dark_rgba, DARK_THEME_SURFACE_RGBA);
        let light_ratio = contrast_ratio(swatch.light_rgba, LIGHT_THEME_SURFACE_RGBA);
        assert!(
            dark_ratio >= MIN_THEME_CONTRAST_RATIO,
            "dark contrast failed for index {idx}: {dark_ratio}"
        );
        assert!(
            light_ratio >= MIN_THEME_CONTRAST_RATIO,
            "light contrast failed for index {idx}: {light_ratio}"
        );
    }
}

#[test]
fn panel_builds_all_tabs_in_dark_and_light_themes() {
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for tab in [
            TrackBatchTab::BatchRename,
            TrackBatchTab::ColorAndMix,
            TrackBatchTab::VisibilityFilter,
            TrackBatchTab::TrackPresets,
        ] {
            let project = fixture_project();
            let mut panel_state = TrackBatchPanelState::new(theme);
            panel_state.sync_from_project(&project);
            panel_state.active_tab = tab;

            let app = TrackBatchHarnessApp {
                project,
                state: panel_state,
                metrics: TrackBatchViewportMetrics::from_viewport(1160.0, 680.0, 1.0),
            };
            let mut runtime = AppRuntime::new(app, Vec2::new(1160.0, 680.0));
            runtime.set_theme(theme);
            let frame = runtime.frame(0.0);
            assert!(frame.primitives > 0);
            let root = runtime
                .widget_rect(KEY_TRACK_BATCH_ROOT)
                .expect("panel root rect");
            assert!(root.size.x >= 600.0 && root.size.y >= 400.0);

            let grad_cmds = build_gradient_preview_commands(&runtime.state().1, 800.0, 34.0);
            assert!(grad_cmds.len() >= 5);
            let pan_cmds = build_pan_spread_commands(&runtime.state().1, 800.0, 64.0);
            assert!(pan_cmds.len() >= 6);
        }
    }
}

#[test]
fn panel_state_rename_and_undo_redo_cycle() {
    let mut project = fixture_project();
    let mut state = TrackBatchPanelState::new(ThemeKind::Dark);
    state.sync_from_project(&project);

    state
        .apply_action(
            &mut project,
            TrackBatchAction::SetRenamePrefix("混音_".to_string()),
        )
        .expect("set prefix");
    state
        .apply_action(
            &mut project,
            TrackBatchAction::SetRenameSequenceStyle(Some(SequenceStyle::ZeroPaddedTwoDigits)),
        )
        .expect("set sequence");
    state
        .apply_action(&mut project, TrackBatchAction::ApplyBatchRename)
        .expect("apply rename");
    assert!(
        project
            .tracks
            .values()
            .all(|t| t.name.as_str().starts_with("混音_"))
    );

    state
        .apply_action(&mut project, TrackBatchAction::Undo)
        .expect("undo rename");
    assert!(
        project
            .tracks
            .values()
            .all(|t| !t.name.as_str().starts_with("混音_"))
    );

    state
        .apply_action(&mut project, TrackBatchAction::Redo)
        .expect("redo rename");
    assert!(
        project
            .tracks
            .values()
            .all(|t| t.name.as_str().starts_with("混音_"))
    );
}
