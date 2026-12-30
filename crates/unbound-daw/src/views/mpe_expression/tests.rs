use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::id::{ClipId, NoteId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::mpe_expression::{
    ExpressionCurveMode, MpeZoneConfig, NoteExpression, VelocityRampCurve,
};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use crate::views::mpe_expression::{
    MpeViewportMetrics, MpeWorkbenchAction, MpeWorkbenchState, MpeWorkbenchTool, UI_COPY_CATALOG,
    build_mpe_expression_canvas_commands, build_mpe_expression_workbench,
};
use crate::views::viewmodel::MAX_FRAME_PRIMITIVES_BUDGET;

struct MpeWorkbenchTestApp {
    state: MpeWorkbenchState,
    metrics: MpeViewportMetrics,
}

impl Application for MpeWorkbenchTestApp {
    type State = MpeWorkbenchState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MpeWorkbenchAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_mpe_expression_workbench(state, self.metrics, builder);
    }
}

#[test]
fn workbench_actions_ramp_brush_dynamics_and_undo_redo_work_cleanly() {
    let mut state = MpeWorkbenchState::demo_showcase(ThemeKind::Dark);
    let initial_clip = state.clip.clone();

    assert!(state.apply_action(MpeWorkbenchAction::SelectTool(
        MpeWorkbenchTool::VelocityBrush
    )));
    assert!(state.apply_action(MpeWorkbenchAction::SetRampCurve(VelocityRampCurve::SCurve)));
    assert!(state.apply_action(MpeWorkbenchAction::ApplyCrescendoRamp));
    assert_eq!(state.history.undo_len(), 1);
    assert_ne!(state.clip, initial_clip);

    assert!(state.apply_action(MpeWorkbenchAction::ApplyPreviewBrushStroke));
    assert_eq!(state.history.undo_len(), 2);

    assert!(state.apply_action(MpeWorkbenchAction::ApplyVelocityCompression));
    assert!(state.apply_action(MpeWorkbenchAction::ApplyVelocityExpansion));
    assert!(state.apply_action(MpeWorkbenchAction::ApplyVelocityRandomize));
    assert_eq!(state.history.undo_len(), 5);

    for note in state.clip.notes.values() {
        assert!((1..=127).contains(&note.velocity.get()));
    }

    for _ in 0..5 {
        assert!(state.apply_action(MpeWorkbenchAction::Undo));
    }
    assert_eq!(state.clip, initial_clip);
    assert_eq!(state.history.redo_len(), 5);

    assert!(state.apply_action(MpeWorkbenchAction::Redo));
    assert_eq!(state.history.undo_len(), 1);

    let split_zone = MpeZoneConfig::new(7, 7, 48).expect("split zone");
    assert!(state.apply_action(MpeWorkbenchAction::SetZoneConfig(split_zone)));
    assert_eq!(state.allocator.config(), split_zone);
}

#[test]
fn canvas_primitive_budget_holds_under_500_notes_in_both_themes() {
    let mut state = MpeWorkbenchState::demo_showcase(ThemeKind::Dark);
    let step = PPQ / 8;
    let mut notes = BTreeMap::new();
    for i in 0..500_u64 {
        let id = NoteId::new(i + 1);
        notes.insert(
            id,
            MidiNote {
                id,
                start_offset: Tick::new(i * step),
                duration: TickDuration::new(step).expect("dur"),
                pitch: MidiPitch::new((48 + (i % 24)) as u8).expect("pitch"),
                velocity: MidiVelocity::new((32 + (i % 90)) as u8).expect("vel"),
                extra_fields: BTreeMap::new(),
            },
        );
        let mut expr = NoteExpression::new(id);
        expr.pitch_bend
            .upsert_keyframe(0.0, 0.0, ExpressionCurveMode::Linear)
            .expect("pb 0");
        expr.pitch_bend
            .upsert_keyframe(0.5, 6.0, ExpressionCurveMode::SCurve)
            .expect("pb 0.5");
        expr.pitch_bend
            .upsert_keyframe(1.0, -3.0, ExpressionCurveMode::Linear)
            .expect("pb 1");
        state.store.notes.insert(id, expr);
    }
    state.clip = MidiClip {
        id: ClipId::new(9),
        name: NonEmptyString::new("daw_mpe_500_notes").expect("name"),
        start: Tick::new(0),
        duration: TickDuration::new(500 * step).expect("clip dur"),
        notes,
        extra_fields: BTreeMap::new(),
    };

    let dark_cmds = build_mpe_expression_canvas_commands(&state, 960.0, 640.0);
    assert!(dark_cmds.len() > 80);
    assert!(
        dark_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET,
        "dark commands {} exceeded budget {}",
        dark_cmds.len(),
        MAX_FRAME_PRIMITIVES_BUDGET
    );

    state.theme = ThemeKind::Light;
    let light_cmds = build_mpe_expression_canvas_commands(&state, 960.0, 640.0);
    assert!(light_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
    assert_eq!(dark_cmds.len(), light_cmds.len());
}

#[test]
fn ui_copy_catalog_is_natural_chinese_and_jargon_free() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "MPE",
        "CC74",
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Undo",
        "Redo",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI copy entry must contain natural Chinese: {entry}"
        );
        for bad in forbidden {
            assert!(!entry.contains(bad), "forbidden jargon {bad} in {entry}");
        }
    }
}

#[test]
fn offscreen_render_dark_and_light_at_1280x800_and_1024x720() {
    let dump_dir = std::env::var("UNBOUND_MPE_EXPRESSION_DUMP_DIR")
        .ok()
        .map(PathBuf::from);
    if let Some(ref dir) = dump_dir {
        let _ = fs::create_dir_all(dir);
    }

    let viewports: [(u32, u32, &str); 2] = [(1280, 800, "1280x800"), (1024, 720, "1024x720")];
    for (w, h, tag) in viewports {
        let metrics = MpeViewportMetrics::from_viewport(w as f32, h as f32, 1.0);
        let dark_app = MpeWorkbenchTestApp {
            state: MpeWorkbenchState::demo_showcase(ThemeKind::Dark),
            metrics,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(dark_app, w, h) else {
            return;
        };
        let full = Rect::new(0.0, 0.0, w as f32, h as f32);

        harness.runtime_mut().set_theme(ThemeKind::Dark);
        let dark_img = harness.render_frame(0.0).expect("render dark frame");
        assert!(!dark_img.region_is_uniform(full));

        harness.runtime_mut().set_theme(ThemeKind::Light);
        let _ = harness
            .runtime_mut()
            .state_mut()
            .apply_action(MpeWorkbenchAction::SetTheme(ThemeKind::Light));
        harness.runtime_mut().invalidate();
        let light_img = harness
            .render_frame(1.0 / 60.0)
            .expect("render light frame");
        assert!(!light_img.region_is_uniform(full));
        assert!(
            light_img.diff_region_ratio(&dark_img, full, 4) > 0.05,
            "dark and light frames for {tag} should differ visually"
        );

        if let Some(ref dir) = dump_dir {
            dark_img
                .save_png(dir.join(format!("mpe-expression-dark-{tag}.png")))
                .expect("save dark png");
            light_img
                .save_png(dir.join(format!("mpe-expression-light-{tag}.png")))
                .expect("save light png");
        }
    }
}
