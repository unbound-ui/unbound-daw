use std::fs;
use std::path::PathBuf;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::disk_stream_cache::WatermarkLevel;
use unbound_daw_core::offline_bounce_queue::{BounceJobStatus, ProjectLoadStage};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::project_health_heatmap_ui::{
    ProjectHealthHeatmapState, build_project_health_heatmap_commands_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

use super::{
    BOUNCE_QUEUE_CONSOLE_MAX_PRIMITIVES, BounceQueueConsoleAction, BounceQueueConsoleState,
    UI_COPY_CATALOG, build_bounce_queue_console_commands_with_stats,
};

struct CombinedScaleHarnessApp {
    heatmap: ProjectHealthHeatmapState,
    console: BounceQueueConsoleState,
    width: f32,
    height: f32,
}

impl Application for CombinedScaleHarnessApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, _state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let top_h = (self.height * 0.56).floor();
        let bottom_h = (self.height - top_h).max(240.0);
        let (mut top_cmds, _) = build_project_health_heatmap_commands_with_stats(
            &self.heatmap,
            Rect::new(0.0, 0.0, self.width, top_h),
        );
        let (bottom_cmds, _) = build_bounce_queue_console_commands_with_stats(
            &self.console,
            Rect::new(0.0, top_h, self.width, bottom_h),
        );
        top_cmds.extend(bottom_cmds);
        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(self.width))
            .height(Dim::px(self.height))
            .fill(Token::SURFACE_SUNKEN.raw());
        builder.container(0x5CA1_E001, root_desc, |root| {
            root.canvas_draw_list(
                0x5CA1_E002,
                Some(Vec2::new(self.width, self.height)),
                top_cmds,
            );
            root.declare_semantic(0x5CA1_E002, Role::Region, "百轨工程健康与离线并轨总览");
        });
    }
}

#[test]
fn queue_console_renders_under_950_and_combined_with_heatmap_under_2000() {
    let bounds_console = Rect::new(0.0, 0.0, 1_440.0, 420.0);
    let bounds_heatmap = Rect::new(0.0, 0.0, 1_440.0, 540.0);

    for theme in DawThemeId::ALL {
        let empty_state = BounceQueueConsoleState::empty(theme);
        let (empty_cmds, empty_stats) =
            build_bounce_queue_console_commands_with_stats(&empty_state, bounds_console);
        assert_eq!(empty_stats.rendered_rows, 0);
        assert!(empty_stats.total_primitives <= BOUNCE_QUEUE_CONSOLE_MAX_PRIMITIVES);
        assert!(!empty_cmds.is_empty());

        let active_state = BounceQueueConsoleState::showcase_active_queue(theme);
        let (active_cmds, active_stats) =
            build_bounce_queue_console_commands_with_stats(&active_state, bounds_console);
        assert!(active_stats.rendered_rows >= 4);
        assert!(active_stats.total_primitives <= BOUNCE_QUEUE_CONSOLE_MAX_PRIMITIVES);

        for cmd in &active_cmds {
            match cmd {
                Draw2dCommand::RoundedRect { fill, stroke, .. }
                | Draw2dCommand::Rect { fill, stroke, .. } => {
                    assert!(matches!(fill, Draw2dColor::Token(_)));
                    assert!(matches!(stroke, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Text { color, .. } => {
                    assert!(matches!(color, Draw2dColor::Token(_)));
                }
                _ => {}
            }
        }

        let heatmap_state = ProjectHealthHeatmapState::showcase_128_tracks(theme);
        let (_, heatmap_stats) =
            build_project_health_heatmap_commands_with_stats(&heatmap_state, bounds_heatmap);
        assert!(
            heatmap_stats.total_primitives + active_stats.total_primitives <= 2000,
            "combined primitives {} > 2000",
            heatmap_stats.total_primitives + active_stats.total_primitives
        );
    }
}

#[test]
fn queue_console_actions_handle_cancel_retry_watermark_and_stage_advance() {
    let mut state = BounceQueueConsoleState::showcase_active_queue(DawThemeId::Dark);
    assert!(state.apply_action(BounceQueueConsoleAction::CancelJob(103)));
    assert_eq!(state.jobs[2].status, BounceJobStatus::Cancelled);

    assert!(state.apply_action(BounceQueueConsoleAction::RetryJob(104)));
    assert_eq!(state.jobs[3].status, BounceJobStatus::Queued);
    assert_eq!(state.jobs[3].retry_count, 2);

    assert!(state.apply_action(BounceQueueConsoleAction::SetWatermark(
        WatermarkLevel::HardLimitReached
    )));
    assert_eq!(state.watermark, WatermarkLevel::HardLimitReached);

    assert!(state.apply_action(BounceQueueConsoleAction::AdvanceLoadStage));
    assert_eq!(state.load_stage, ProjectLoadStage::ReadyInteractive);

    assert!(state.apply_action(BounceQueueConsoleAction::ClearCompleted));
    assert!(
        state
            .jobs
            .iter()
            .all(|j| j.status != BounceJobStatus::Completed)
    );
}

#[test]
fn console_copy_is_pure_simplified_chinese_without_internal_jargon() {
    let forbidden = ["RFC", "ADR", "Draw2d", "BTreeMap", "NaN", "Schema"];
    for entry in UI_COPY_CATALOG {
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy must contain Chinese characters: {entry}"
        );
        for bad in forbidden {
            assert!(!entry.contains(bad), "forbidden jargon {bad} in {entry}");
        }
    }
}

#[test]
fn m14b_scale_offscreen_render_all_4_themes_visual_capture() {
    let out_dir = std::env::var_os("UNBOUND_M14B_SCALE_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let width = 1440u32;
    let height = 900u32;
    let mut rendered_samples = Vec::new();

    for theme in DawThemeId::ALL {
        let app = CombinedScaleHarnessApp {
            heatmap: ProjectHealthHeatmapState::showcase_128_tracks(theme),
            console: BounceQueueConsoleState::showcase_active_queue(theme),
            width: width as f32,
            height: height as f32,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            continue;
        };
        harness.runtime_mut().set_theme(theme.theme_kind());
        let img = harness.render_frame(0.0).expect("render m14b frame");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, width as f32, height as f32)));

        if let Some(dir) = &out_dir {
            let png_path = dir.join(format!("m14b-scale-{}.png", theme.slug()));
            img.save_png(&png_path).expect("save m14b png");
        }

        let mut sample = Vec::with_capacity(64);
        for gy in 0..8 {
            for gx in 0..8 {
                let px = (gx * width / 8).min(width.saturating_sub(1));
                let py = (gy * height / 8).min(height.saturating_sub(1));
                sample.push(img.pixel(px, py));
            }
        }
        rendered_samples.push(sample);
    }

    if rendered_samples.len() >= 2 {
        assert_ne!(rendered_samples[0], rendered_samples[1]);
    }
}
