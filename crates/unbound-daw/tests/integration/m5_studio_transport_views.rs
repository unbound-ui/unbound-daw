use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, ThemeKind,
    ui_key,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::{EngineStatus, LOOP_LENGTH_TICKS, TransportState};
use unbound_daw::views::studio_transport::{
    CountInBars, KEY_STUDIO_LCD_CANVAS, KEY_STUDIO_METRONOME_LED_CANVAS, KEY_STUDIO_STATUS_BAR,
    KEY_STUDIO_STATUS_LOAD_CANVAS, KEY_STUDIO_TRANSPORT_BAR, StudioStatusBarProps,
    StudioTransportAction, StudioTransportProps, StudioTransportState, build_studio_status_bar,
    build_studio_transport_bar,
};
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

struct StudioTransportVisualApp {
    state: StudioTransportState,
    viewport_width: f32,
    theme: ThemeKind,
    bpm_milli: u32,
    cpu_load_percent: f32,
    xrun_count: u64,
}

impl StudioTransportVisualApp {
    fn new(viewport_width: f32, theme: ThemeKind, cpu_load_percent: f32, xrun_count: u64) -> Self {
        let mut state = StudioTransportState::new();
        state.metronome.enabled = true;
        state.metronome.count_in = CountInBars::OneBar;
        state.metronome.volume_percent = 80;
        state.sync_metronome_from_tick(4 * PPQ, 4, 4, true);
        state.apply_action(StudioTransportAction::TapTempo { now_ms: 1_000 });
        state.apply_action(StudioTransportAction::TapTempo { now_ms: 1_480 });
        state.apply_action(StudioTransportAction::TapTempo { now_ms: 1_960 });
        Self {
            state,
            viewport_width,
            theme,
            bpm_milli: 124_500,
            cpu_load_percent,
            xrun_count,
        }
    }
}

impl Application for StudioTransportVisualApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn view(&mut self, _state: &Self::State, view: &mut ViewBuilder<'_>) {
        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .height(Dim::percent(100.0))
            .fill(Token::SURFACE.raw())
            .gap(12.0);
        let t_props = StudioTransportProps {
            transport: TransportState::Playing,
            loop_enabled: true,
            is_recording: false,
            playhead_tick: 8 * PPQ + PPQ / 2,
            loop_start_tick: 0,
            loop_end_tick: LOOP_LENGTH_TICKS,
            bpm_milli: self.bpm_milli,
            sample_rate_hz: 48_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            theme: self.theme,
            viewport_width: self.viewport_width,
            project_title: "专业母带工程",
        };
        let s_props = StudioStatusBarProps {
            engine_status: EngineStatus::Ready,
            audio_device_name: "默认音频输出",
            sample_rate_hz: 48_000,
            buffer_frames: 256,
            cpu_load_percent: self.cpu_load_percent,
            xrun_count: self.xrun_count,
            active_voices: 14,
            undo_depth: 6,
            redo_depth: 2,
            status_notice: Some("双时基同步已锁定"),
            theme: self.theme,
            viewport_width: self.viewport_width,
        };
        view.container(ui_key!("m5_studio_transport_root"), root_desc, |root| {
            build_studio_transport_bar(&self.state, &t_props, root);
            let spacer = RawNodeDesc::container()
                .width(Dim::percent(100.0))
                .flex_grow(1.0)
                .fill(Token::SURFACE_SUNKEN.raw());
            root.container(ui_key!("m5_studio_transport_spacer"), spacer, |_| {});
            build_studio_status_bar(&s_props, root);
        });
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<StudioTransportAction>(ctx) {
            if let Some(StudioTransportAction::SetBpmMilli(bpm)) = self.state.apply_action(action) {
                self.bpm_milli = bpm;
            }
            return EventOutcome::new(DirtyFlags::LAYOUT | DirtyFlags::PAINT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }
}

#[test]
fn m5_studio_transport_offscreen_render_standard_and_narrow_dual_theme() {
    let capture_dir =
        std::env::var_os("STUDIO_TRANSPORT_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "standard_1280x800_dark",
            1280u32,
            800u32,
            ThemeKind::Dark,
            32.0_f32,
            0u64,
        ),
        (
            "standard_1280x800_light",
            1280u32,
            800u32,
            ThemeKind::Light,
            68.0_f32,
            0u64,
        ),
        (
            "narrow_1024x720_dark",
            1024u32,
            720u32,
            ThemeKind::Dark,
            91.0_f32,
            2u64,
        ),
        (
            "narrow_1024x720_light",
            1024u32,
            720u32,
            ThemeKind::Light,
            26.0_f32,
            0u64,
        ),
    ];

    let mut standard_dark_img = None;

    for (name, w, h, theme, load, xruns) in cases {
        let app = StudioTransportVisualApp::new(w as f32, theme, load, xruns);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let t_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STUDIO_TRANSPORT_BAR)
            .expect("transport bar rect");
        let lcd_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STUDIO_LCD_CANVAS)
            .expect("lcd canvas rect");
        let led_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STUDIO_METRONOME_LED_CANVAS)
            .expect("metronome led rect");
        let s_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STUDIO_STATUS_BAR)
            .expect("status bar rect");
        let load_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STUDIO_STATUS_LOAD_CANVAS)
            .expect("load canvas rect");

        assert!(t_rect.size.x <= w as f32 + 0.5);
        assert!(s_rect.size.x <= w as f32 + 0.5);
        assert!(lcd_rect.size.x >= 168.0);
        assert!(led_rect.size.x >= 40.0);
        assert!(load_rect.size.x >= 112.0);
        assert!(t_rect.origin.y + t_rect.size.y < s_rect.origin.y);

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "standard_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "standard_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
        }
    }
}
