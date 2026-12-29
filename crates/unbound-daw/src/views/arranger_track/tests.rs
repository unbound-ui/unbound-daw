use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_core::arranger_track::{ArrangerCommand, ArrangerSectionKind, load_arranger_track};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::arranger_track::copy::{
    UI_COPY_CATALOG, format_bar_length_label, section_kind_label,
};
use crate::views::arranger_track::render::{
    build_arranger_track_draw_commands, build_arranger_track_panel,
};
use crate::views::arranger_track::state::{
    ArrangerTrackViewState, apply_arranger_track_action, cancel_pointer_drag, commit_pointer_drag,
};
use crate::views::arranger_track::types::{
    ARRANGER_LANE_HEIGHT_PX, ArrangerDragState, ArrangerHitTarget, ArrangerLaneViewport,
    ArrangerTrackAction, hit_test_arranger_lane,
};

const BAR_TICKS: u64 = PPQ * 4;

fn sample_project_with_sections() -> (Project, ArrangerTrackViewState) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("曲式编排视图测试工程").expect("project name"),
        timebase,
    );
    let mut state = ArrangerTrackViewState::with_theme(ThemeKind::Dark);
    let seeds = [
        ("前奏", ArrangerSectionKind::Intro, 0, 4),
        ("主歌", ArrangerSectionKind::Verse, 4, 4),
        ("副歌", ArrangerSectionKind::Chorus, 8, 4),
        ("桥段", ArrangerSectionKind::Bridge, 12, 4),
    ];
    for (name, kind, start_bars, len_bars) in seeds {
        let _ = state
            .history
            .apply(
                &mut project,
                ArrangerCommand::AddSection {
                    name: NonEmptyString::new(name).expect("name"),
                    kind,
                    start_tick: Tick::new(BAR_TICKS * start_bars),
                    duration_ticks: TickDuration::new(BAR_TICKS * len_bars).expect("dur"),
                    color_index: None,
                },
            )
            .expect("seed section");
    }
    state.history.clear();
    let doc = load_arranger_track(&project).expect("load doc");
    state.selected_section_id = doc.sections.first().map(|s| s.id);
    (project, state)
}

struct ArrangerHarnessApp {
    project: Project,
    state: ArrangerTrackViewState,
    viewport_width: f32,
}

impl ArrangerHarnessApp {
    fn new(theme: ThemeKind, viewport_width: f32) -> Self {
        let (project, mut state) = sample_project_with_sections();
        state.theme = theme;
        Self {
            project,
            state,
            viewport_width,
        }
    }
}

impl Application for ArrangerHarnessApp {
    type State = ArrangerTrackViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ArrangerTrackAction>(ctx) {
            let _ = state.apply_action_to_project(&mut self.project, action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_arranger_track_panel(
            &self.project,
            state,
            0,
            0.015,
            BAR_TICKS * 2,
            self.viewport_width,
            builder,
        );
    }
}

#[test]
fn ui_copy_is_chinese_and_free_of_internal_jargon() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "PPQ",
        "PatchGraph",
        "ViewBuilder",
        "EngineSnapshot",
    ];
    for text in UI_COPY_CATALOG {
        assert!(
            text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI 文案应包含自然中文: {text}"
        );
        for banned in forbidden {
            assert!(
                !text.contains(banned),
                "UI 文案不得包含内部黑话 {banned}: {text}"
            );
        }
    }
    assert_eq!(section_kind_label(ArrangerSectionKind::Intro), "前奏");
    assert_eq!(section_kind_label(ArrangerSectionKind::Chorus), "副歌");
    assert_eq!(format_bar_length_label(BAR_TICKS * 4, BAR_TICKS), "4 小节");
}

#[test]
fn hit_test_distinguishes_left_edge_right_edge_body_and_empty_lane() {
    let (project, _state) = sample_project_with_sections();
    let doc = load_arranger_track(&project).expect("doc");
    let viewport = ArrangerLaneViewport {
        scroll_x_ticks: 0,
        pixels_per_tick: 160.0 / (BAR_TICKS as f32 * 4.0),
        ticks_per_bar: BAR_TICKS,
        canvas_width: 960.0,
        canvas_height: ARRANGER_LANE_HEIGHT_PX,
    };

    let intro_id = doc.sections[0].id;
    let verse_id = doc.sections[1].id;

    assert_eq!(
        hit_test_arranger_lane(&doc, viewport, 2.0, 20.0),
        ArrangerHitTarget::SectionLeftEdge(intro_id)
    );
    assert_eq!(
        hit_test_arranger_lane(&doc, viewport, 80.0, 20.0),
        ArrangerHitTarget::SectionBody(intro_id)
    );
    assert_eq!(
        hit_test_arranger_lane(&doc, viewport, 158.0, 20.0),
        ArrangerHitTarget::SectionRightEdge(intro_id)
    );
    assert_eq!(
        hit_test_arranger_lane(&doc, viewport, 220.0, 20.0),
        ArrangerHitTarget::SectionBody(verse_id)
    );
    assert_eq!(
        hit_test_arranger_lane(&doc, viewport, 880.0, 20.0),
        ArrangerHitTarget::EmptyLane
    );
}

#[test]
fn drag_reorder_renders_highlight_insert_line_and_commits_with_invalidation() {
    let mut app = ArrangerHarnessApp::new(ThemeKind::Dark, 1024.0);
    let mut runtime = AppRuntime::new(
        ArrangerHarnessApp::new(ThemeKind::Dark, 1024.0),
        Vec2::new(1024.0, 240.0),
    );
    let viewport = ArrangerLaneViewport {
        scroll_x_ticks: 0,
        pixels_per_tick: 160.0 / (BAR_TICKS as f32 * 4.0),
        ticks_per_bar: BAR_TICKS,
        canvas_width: 960.0,
        canvas_height: ARRANGER_LANE_HEIGHT_PX,
    };

    let doc_before = load_arranger_track(&app.project).expect("doc before");
    let chorus_id = doc_before.sections[2].id;

    let hit = app
        .state
        .begin_pointer_drag(&app.project, viewport, 380.0, 20.0);
    assert_eq!(hit, ArrangerHitTarget::SectionBody(chorus_id));

    assert!(app.state.update_pointer_drag(&app.project, viewport, 30.0));
    assert!(matches!(
        app.state.drag_state,
        Some(ArrangerDragState::Reorder {
            section_id,
            preview_target_index: 0,
            ..
        }) if section_id == chorus_id
    ));

    let cmds =
        build_arranger_track_draw_commands(&doc_before, &app.state, viewport, 0, false, None, true);
    let has_insert_line = cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Draw2dCommand::Line {
                color: Draw2dColor::Rgba([255, 224, 92, 255]),
                width,
                ..
            } if *width >= 2.5
        )
    });
    assert!(has_insert_line, "拖拽重排必须渲染高亮竖向插入预览线");

    let committed = commit_pointer_drag(&mut app.state, &mut app.project, &mut runtime)
        .expect("commit reorder");
    assert!(committed);

    let doc_after = load_arranger_track(&app.project).expect("doc after");
    assert_eq!(doc_after.sections[0].id, chorus_id);
    assert_eq!(doc_after.sections[0].start_tick, Tick::ZERO);
}

#[test]
fn toolbar_actions_loop_duplicate_undo_redo_and_cancel_drag_work_end_to_end() {
    let mut app = ArrangerHarnessApp::new(ThemeKind::Light, 1024.0);
    let mut runtime = AppRuntime::new(
        ArrangerHarnessApp::new(ThemeKind::Light, 1024.0),
        Vec2::new(1024.0, 240.0),
    );
    let doc = load_arranger_track(&app.project).expect("doc");
    let verse_id = doc.sections[1].id;

    let looped = apply_arranger_track_action(
        &mut app.state,
        &mut app.project,
        &mut runtime,
        ArrangerTrackAction::LoopSection(verse_id),
    )
    .expect("loop verse");
    assert!(looped);
    assert!(app.project.loop_enabled);
    assert_eq!(
        app.project
            .loop_region
            .map(|r| (r.start().get(), r.end().get())),
        Some((BAR_TICKS * 4, BAR_TICKS * 8))
    );

    let duped = apply_arranger_track_action(
        &mut app.state,
        &mut app.project,
        &mut runtime,
        ArrangerTrackAction::DuplicateSection(verse_id),
    )
    .expect("duplicate verse");
    assert!(duped);
    assert_eq!(load_arranger_track(&app.project).expect("doc").len(), 5);

    assert!(
        apply_arranger_track_action(
            &mut app.state,
            &mut app.project,
            &mut runtime,
            ArrangerTrackAction::Undo,
        )
        .expect("undo")
    );
    assert_eq!(load_arranger_track(&app.project).expect("doc").len(), 4);

    assert!(
        apply_arranger_track_action(
            &mut app.state,
            &mut app.project,
            &mut runtime,
            ArrangerTrackAction::Redo,
        )
        .expect("redo")
    );
    assert_eq!(load_arranger_track(&app.project).expect("doc").len(), 5);

    let viewport = ArrangerLaneViewport {
        scroll_x_ticks: 0,
        pixels_per_tick: 160.0 / (BAR_TICKS as f32 * 4.0),
        ticks_per_bar: BAR_TICKS,
        canvas_width: 960.0,
        canvas_height: ARRANGER_LANE_HEIGHT_PX,
    };
    let _ = app
        .state
        .begin_pointer_drag(&app.project, viewport, 158.0, 20.0);
    assert!(app.state.drag_state.is_some());
    cancel_pointer_drag(&mut app.state, &mut runtime);
    assert!(app.state.drag_state.is_none());
}

#[test]
fn resize_edge_drag_and_overlap_rejection_preserve_invariants() {
    let mut app = ArrangerHarnessApp::new(ThemeKind::Dark, 1024.0);
    let mut runtime = AppRuntime::new(
        ArrangerHarnessApp::new(ThemeKind::Dark, 1024.0),
        Vec2::new(1024.0, 240.0),
    );
    let viewport = ArrangerLaneViewport {
        scroll_x_ticks: 0,
        pixels_per_tick: 160.0 / (BAR_TICKS as f32 * 4.0),
        ticks_per_bar: BAR_TICKS,
        canvas_width: 960.0,
        canvas_height: ARRANGER_LANE_HEIGHT_PX,
    };

    let doc = load_arranger_track(&app.project).expect("doc");
    let bridge_id = doc.sections[3].id;

    let hit = app
        .state
        .begin_pointer_drag(&app.project, viewport, 638.0, 20.0);
    assert_eq!(hit, ArrangerHitTarget::SectionRightEdge(bridge_id));
    assert!(app.state.update_pointer_drag(&app.project, viewport, 720.0));
    let committed =
        commit_pointer_drag(&mut app.state, &mut app.project, &mut runtime).expect("resize ok");
    assert!(committed);
    let doc_after = load_arranger_track(&app.project).expect("doc after resize");
    assert_eq!(doc_after.sections[3].duration_ticks.get(), BAR_TICKS * 6);

    let intro_id = doc_after.sections[0].id;
    let overlap_hit = app
        .state
        .begin_pointer_drag(&app.project, viewport, 158.0, 20.0);
    assert_eq!(overlap_hit, ArrangerHitTarget::SectionRightEdge(intro_id));
    assert!(app.state.update_pointer_drag(&app.project, viewport, 240.0));
    let err = commit_pointer_drag(&mut app.state, &mut app.project, &mut runtime)
        .expect_err("must reject overlapping resize");
    assert!(matches!(
        err,
        unbound_daw_core::arranger_track::ArrangerTrackError::OverlappingSections { .. }
    ));
}

#[test]
fn context_menu_and_kind_switching_build_draw_commands_for_dark_and_light() {
    for (theme, dark) in [(ThemeKind::Dark, true), (ThemeKind::Light, false)] {
        let mut app = ArrangerHarnessApp::new(theme, 1280.0);
        let mut runtime = AppRuntime::new(
            ArrangerHarnessApp::new(theme, 1280.0),
            Vec2::new(1280.0, 240.0),
        );
        let doc = load_arranger_track(&app.project).expect("doc");
        let chorus_id = doc.sections[2].id;
        assert!(
            apply_arranger_track_action(
                &mut app.state,
                &mut app.project,
                &mut runtime,
                ArrangerTrackAction::OpenContextMenu(Some(chorus_id)),
            )
            .expect("open menu")
        );
        assert!(
            apply_arranger_track_action(
                &mut app.state,
                &mut app.project,
                &mut runtime,
                ArrangerTrackAction::SetSectionKind {
                    section_id: chorus_id,
                    kind: ArrangerSectionKind::Outro,
                },
            )
            .expect("set kind")
        );
        let doc_after = load_arranger_track(&app.project).expect("doc after");
        assert_eq!(doc_after.sections[2].kind, ArrangerSectionKind::Outro);
        let viewport = ArrangerLaneViewport {
            scroll_x_ticks: 0,
            pixels_per_tick: 160.0 / (BAR_TICKS as f32 * 4.0),
            ticks_per_bar: BAR_TICKS,
            canvas_width: 1200.0,
            canvas_height: ARRANGER_LANE_HEIGHT_PX,
        };
        let cmds = build_arranger_track_draw_commands(
            &doc_after,
            &app.state,
            viewport,
            BAR_TICKS * 2,
            app.project.loop_enabled,
            app.project.loop_region,
            dark,
        );
        assert!(cmds.len() >= 12);
    }
}
