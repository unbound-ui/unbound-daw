use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::{KeyboardA11yHarness, OffscreenTestHarness};
use unbound_daw::views::command_palette::{
    CommandKeyInput, CommandPaletteAction, CommandPaletteOutcome, CommandPaletteState,
    CommandPaletteViewportMetrics, CommandRegistry, KEY_CHEATSHEET_DIALOG, KEY_PALETTE_DIALOG,
    KEY_PALETTE_RESULTS_LIST, build_command_palette_overlay, build_shortcuts_cheatsheet_overlay,
};
use unbound_daw::views::shortcuts::TextInputFocusTracker;
use unbound_daw_core::model::{GainDb, MidiPitch, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::preset_library::PresetCatalog;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

struct OverlayIntegrationApp {
    initial: CommandPaletteState,
    width: f32,
    height: f32,
    scale: f32,
    cheatsheet: bool,
}

impl Application for OverlayIntegrationApp {
    type State = CommandPaletteState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        let mut focus = TextInputFocusTracker::default();
        if let Some(action) = event.action::<CommandPaletteAction>(ctx) {
            let outcome = state.apply_action(action, &mut focus);
            if !matches!(outcome, CommandPaletteOutcome::None) {
                return EventOutcome::new(DirtyFlags::ALL);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let metrics =
            CommandPaletteViewportMetrics::from_viewport(self.width, self.height, self.scale);
        if self.cheatsheet {
            build_shortcuts_cheatsheet_overlay(state, metrics, builder);
        } else {
            build_command_palette_overlay(state, metrics, builder);
        }
    }
}

fn sample_project() -> Project {
    let mut project = Project::new(
        NonEmptyString::new("商业编曲示例").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
        ),
    );
    for (idx, name) in ["主旋律合成器", "温暖贝斯", "现代鼓组"].iter().enumerate() {
        let tid = project.id_allocator.allocate_track().expect("track id");
        let out_id = project.id_allocator.allocate_patch_node().expect("node id");
        let out_kind = NodeKindId::new("output").expect("out kind");
        let patch = PatchGraph::new(PatchNode {
            id: out_id,
            kind: out_kind,
            bypass: false,
            params: Default::default(),
            extra_fields: Default::default(),
        });
        let track = Track {
            id: tid,
            name: NonEmptyString::new(*name).expect("track name"),
            mute: idx == 1,
            solo: idx == 2,
            gain_db: GainDb::new(-3.0 * idx as f64).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: idx as u8,
            output_target: Default::default(),
            sends: Default::default(),
            record_arm: Default::default(),
            patch,
            clips: Default::default(),
            audio_clips: Default::default(),
            freeze_state: Default::default(),
            extra_fields: Default::default(),
        };
        let _ = MidiPitch::new(60).expect("pitch");
        project.tracks.insert(tid, track);
    }
    project
}

#[test]
fn m5_command_palette_aggregates_all_sources_and_a11y_harness_passes() {
    let project = sample_project();
    let catalog = PresetCatalog::with_builtins().ok();
    let registry = CommandRegistry::from_sources(Some(&project), catalog.as_ref());
    let mut state = CommandPaletteState::new(ThemeKind::Dark, registry);
    let mut focus = TextInputFocusTracker::default();
    state.open(&mut focus);
    state.set_query("@贝斯");
    assert!(!state.cached_matches.is_empty());

    let app = OverlayIntegrationApp {
        initial: state,
        width: 1280.0,
        height: 800.0,
        scale: 1.5,
        cheatsheet: false,
    };
    let mut harness = KeyboardA11yHarness::new(app, 1280, 800);
    let _ = harness.settle_frame();
    let _ = harness.tab();
    let _ = harness.settle_frame();
    assert!(harness.runtime().widget_rect(KEY_PALETTE_DIALOG).is_some());
    assert!(
        harness
            .runtime()
            .widget_rect(KEY_PALETTE_RESULTS_LIST)
            .is_some()
    );
}

#[test]
fn m5_command_palette_keyboard_flow_opens_cheatsheet_and_closes() {
    let project = sample_project();
    let catalog = PresetCatalog::with_builtins().ok();
    let mut state =
        CommandPaletteState::from_sources(ThemeKind::Dark, Some(&project), catalog.as_ref());
    let mut focus = TextInputFocusTracker::default();

    state.handle_key(CommandKeyInput::OpenPalette, &mut focus);
    assert!(state.is_open);

    state.set_query("快捷键速查");
    assert!(!state.cached_matches.is_empty());
    let outcome = state.handle_key(CommandKeyInput::Enter, &mut focus);
    assert!(matches!(outcome, CommandPaletteOutcome::Executed { .. }));
    assert!(state.cheatsheet_open);
    assert!(!state.is_open);

    let close_outcome = state.handle_key(CommandKeyInput::Escape, &mut focus);
    assert_eq!(close_outcome, CommandPaletteOutcome::Cancelled);
    assert!(!state.cheatsheet_open);
}

#[test]
fn m5_command_palette_and_cheatsheet_offscreen_render_and_capture() {
    let project = sample_project();
    let catalog = PresetCatalog::with_builtins().ok();
    let capture_dir = std::env::var_os("CAPTURE_M5_PALETTE_DIR").map(std::path::PathBuf::from);
    if let Some(ref dir) = capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let mut palette_state =
        CommandPaletteState::from_sources(ThemeKind::Dark, Some(&project), catalog.as_ref());
    palette_state.is_open = true;
    palette_state.record_mru("cmd.project.export_wav");
    palette_state.set_query("导出");

    let palette_app = OverlayIntegrationApp {
        initial: palette_state.clone(),
        width: 1280.0,
        height: 800.0,
        scale: 1.5,
        cheatsheet: false,
    };

    if let Ok(mut harness) = OffscreenTestHarness::try_new(palette_app, 1280, 800) {
        let img = harness.render_frame(0.0).expect("render palette dark");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1280.0, 800.0)));
        if let Some(ref dir) = capture_dir {
            let _ = img.save_png(dir.join("m5-command-palette-dark-1280x800.png"));
        }
    }

    let mut cs_state =
        CommandPaletteState::from_sources(ThemeKind::Dark, Some(&project), catalog.as_ref());
    cs_state.cheatsheet_open = true;
    let cs_app = OverlayIntegrationApp {
        initial: cs_state,
        width: 1280.0,
        height: 800.0,
        scale: 1.5,
        cheatsheet: true,
    };
    if let Ok(mut harness) = OffscreenTestHarness::try_new(cs_app, 1280, 800) {
        let dark_img = harness.render_frame(0.0).expect("render cheatsheet dark");
        assert!(!dark_img.region_is_uniform(Rect::new(0.0, 0.0, 1280.0, 800.0)));
        assert!(
            harness
                .runtime()
                .widget_rect(KEY_CHEATSHEET_DIALOG)
                .is_some()
        );
        if let Some(ref dir) = capture_dir {
            let _ = dark_img.save_png(dir.join("m5-shortcuts-cheatsheet-dark-1280x800.png"));
        }
        harness.runtime_mut().set_theme(ThemeKind::Light);
        let light_img = harness
            .render_frame(0.016)
            .expect("render cheatsheet light");
        assert!(
            light_img.diff_region_ratio(&dark_img, Rect::new(0.0, 0.0, 1280.0, 800.0), 4) > 0.01
        );
        if let Some(ref dir) = capture_dir {
            let _ = light_img.save_png(dir.join("m5-shortcuts-cheatsheet-light-1280x800.png"));
        }
    }

    for (w, h) in [(1024.0_f32, 720.0_f32), (1280.0, 800.0)] {
        let rt_app = OverlayIntegrationApp {
            initial: palette_state.clone(),
            width: w,
            height: h,
            scale: 1.5,
            cheatsheet: false,
        };
        let mut rt = AppRuntime::new(rt_app, Vec2::new(w, h));
        let stats = rt.frame(0.0);
        assert!(stats.primitives > 0);
        let dialog = rt.widget_rect(KEY_PALETTE_DIALOG).expect("dialog rect");
        assert!(dialog.origin.x + dialog.size.x <= w + 0.5);
        assert!(dialog.origin.y + dialog.size.y <= h + 0.5);
    }
}
