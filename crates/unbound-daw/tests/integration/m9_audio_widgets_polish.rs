use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ThemeKind,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::audio_widgets::fader::FADER_UNITY_DB;
use unbound_daw::views::audio_widgets::knob::{
    KnobKeyCommand, KnobModulationArc, KnobModulationKind,
};
use unbound_daw::views::audio_widgets::led_meter::clip_lamp_rect;
use unbound_daw::views::audio_widgets::{
    AudioWidgetAction, AudioWidgetShowcaseState, AudioWidgetViewportMetrics, KEY_FADER_CHANNEL,
    KEY_KNOB_CUTOFF, KEY_KNOB_PAN, KEY_METER_STEREO, build_audio_widgets_showcase,
};
use unbound_ui::math::{Rect, Vec2};

struct PolishShowcaseApp {
    state: AudioWidgetShowcaseState,
    metrics: AudioWidgetViewportMetrics,
}

impl PolishShowcaseApp {
    fn new(state: AudioWidgetShowcaseState, width: f32, height: f32) -> Self {
        Self {
            state,
            metrics: AudioWidgetViewportMetrics::from_viewport(width, height, 1.0),
        }
    }
}

impl Application for PolishShowcaseApp {
    type State = AudioWidgetShowcaseState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<AudioWidgetAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_audio_widgets_showcase(state, self.metrics, builder);
    }
}

#[test]
fn m9_audio_widgets_zero_reflow_on_hover_drag_and_fine_mode() {
    let w = 1280.0_f32;
    let h = 800.0_f32;
    let base_state = AudioWidgetShowcaseState::new(ThemeKind::Dark).expect("showcase state");
    let app = PolishShowcaseApp::new(base_state, w, h);
    let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
    runtime.enable_debug_sanitizers(true);

    let f0 = runtime.frame(0.0);
    assert!(f0.primitives > 0);
    let idle_cutoff = runtime.widget_rect(KEY_KNOB_CUTOFF).expect("cutoff rect");
    let idle_pan = runtime.widget_rect(KEY_KNOB_PAN).expect("pan rect");
    let idle_fader = runtime.widget_rect(KEY_FADER_CHANNEL).expect("fader rect");
    let idle_meter = runtime.widget_rect(KEY_METER_STEREO).expect("meter rect");

    assert!(idle_meter.size.x < 112.0);

    runtime.state_mut().cutoff_knob.interaction.hovered = true;
    runtime.invalidate();
    let f1 = runtime.frame(0.016);
    assert!(f1.primitives > 0);
    let hover_cutoff = runtime.widget_rect(KEY_KNOB_CUTOFF).expect("hover cutoff");
    assert!((hover_cutoff.size.x - idle_cutoff.size.x).abs() < 1e-4);
    assert!((hover_cutoff.size.y - idle_cutoff.size.y).abs() < 1e-4);

    runtime.state_mut().cutoff_knob.begin_drag(200.0);
    runtime.state_mut().cutoff_knob.drag_to(160.0, false);
    runtime.state_mut().cutoff_knob.drag_to(140.0, true);
    assert!(runtime.state().cutoff_knob.interaction.fine_mode);
    runtime.invalidate();
    let f2 = runtime.frame(0.032);
    assert!(f2.primitives > 0);
    let fine_cutoff = runtime.widget_rect(KEY_KNOB_CUTOFF).expect("fine cutoff");
    let fine_pan = runtime.widget_rect(KEY_KNOB_PAN).expect("fine pan");
    let fine_fader = runtime.widget_rect(KEY_FADER_CHANNEL).expect("fine fader");
    assert!((fine_cutoff.size.x - idle_cutoff.size.x).abs() < 1e-4);
    assert!((fine_cutoff.size.y - idle_cutoff.size.y).abs() < 1e-4);
    assert!((fine_pan.origin.y - idle_pan.origin.y).abs() < 1e-4);
    assert!((fine_fader.size.x - idle_fader.size.x).abs() < 1e-4);
    assert!((fine_fader.size.y - idle_fader.size.y).abs() < 1e-4);

    runtime.state_mut().channel_fader.hovered = true;
    runtime.state_mut().channel_fader.begin_drag(200.0);
    runtime.state_mut().channel_fader.drag_to(170.0, true);
    runtime.invalidate();
    let f3 = runtime.frame(0.048);
    assert!(f3.primitives > 0);
    let drag_fader = runtime.widget_rect(KEY_FADER_CHANNEL).expect("drag fader");
    assert!((drag_fader.size.x - idle_fader.size.x).abs() < 1e-4);
    assert!((drag_fader.size.y - idle_fader.size.y).abs() < 1e-4);
}

#[test]
fn m9_audio_widgets_action_wiring_fader_inline_edit_knob_keys_and_meter_clip_click() {
    let mut state = AudioWidgetShowcaseState::new(ThemeKind::Dark).expect("showcase state");

    assert!(
        state
            .apply_action(AudioWidgetAction::OpenFaderInlineEdit {
                widget_id: KEY_FADER_CHANNEL,
            })
            .expect("open fader inline edit")
    );
    assert!(state.channel_fader.inline_editor.active);

    assert!(
        state
            .apply_action(AudioWidgetAction::CommitFaderInlineEdit {
                widget_id: KEY_FADER_CHANNEL,
                raw_text: "-4.5 dB".to_string(),
            })
            .expect("commit fader inline edit")
    );
    assert!(!state.channel_fader.inline_editor.active);
    assert!((state.channel_fader.gain_db - (-4.5)).abs() < 1e-6);

    let canvas_size = Vec2::new(
        state.channel_fader.spec.width_px,
        state.channel_fader.spec.track_height_px,
    );
    let cap = state.channel_fader.cap_rect_for_canvas(canvas_size);
    let cap_center = Vec2::new(
        cap.origin.x + cap.size.x * 0.5,
        cap.origin.y + cap.size.y * 0.5,
    );
    assert!(
        state
            .apply_action(AudioWidgetAction::FaderDoubleClickTrack {
                widget_id: KEY_FADER_CHANNEL,
                point: cap_center,
                canvas_size,
            })
            .expect("double click fader cap")
    );
    assert!((state.channel_fader.gain_db - FADER_UNITY_DB).abs() < 1e-6);

    let pan_before = state.pan_knob.value;
    assert!(
        state
            .apply_action(AudioWidgetAction::KnobKey {
                widget_id: KEY_KNOB_PAN,
                command: KnobKeyCommand::StepUp,
                shift_held: true,
            })
            .expect("knob key fine step")
    );
    assert!(state.pan_knob.value > pan_before);
    assert!(
        state
            .apply_action(AudioWidgetAction::KnobKey {
                widget_id: KEY_KNOB_PAN,
                command: KnobKeyCommand::Reset,
                shift_held: false,
            })
            .expect("knob key reset")
    );
    assert!(state.pan_knob.value.abs() < 1e-6);

    state
        .stereo_meter
        .update_stereo(1.12, 0.4, 0.5, 0.25, 0.016);
    assert!(state.stereo_meter.is_clipped());
    let meter_size = Vec2::new(72.0, 196.0);
    let lamp = clip_lamp_rect(&state.stereo_meter.spec, meter_size);
    let lamp_center = Vec2::new(
        lamp.origin.x + lamp.size.x * 0.5,
        lamp.origin.y + lamp.size.y * 0.5,
    );
    assert!(
        state
            .apply_action(AudioWidgetAction::MeterClickAt {
                widget_id: KEY_METER_STEREO,
                point: lamp_center,
                canvas_size: meter_size,
            })
            .expect("meter click lamp")
    );
    assert!(!state.stereo_meter.is_clipped());
}

#[test]
fn m9_audio_widgets_dark_light_offscreen_render_with_bubble_and_modulation() {
    let capture_dir = std::env::var_os("AUDIO_WIDGETS_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "audio_widgets_1280x800_dark",
            1280u32,
            800u32,
            ThemeKind::Dark,
        ),
        (
            "audio_widgets_1280x800_light",
            1280u32,
            800u32,
            ThemeKind::Light,
        ),
        (
            "audio_widgets_1024x720_dark",
            1024u32,
            720u32,
            ThemeKind::Dark,
        ),
        (
            "audio_widgets_1024x720_light",
            1024u32,
            720u32,
            ThemeKind::Light,
        ),
    ];

    for (name, w, h, theme) in cases {
        let mut state = AudioWidgetShowcaseState::new(theme).expect("showcase state");
        state
            .cutoff_knob
            .set_modulation_arc(Some(KnobModulationArc {
                amount_norm: 0.22,
                kind: KnobModulationKind::Modulation,
            }));
        state.pan_knob.set_modulation_arc(Some(KnobModulationArc {
            amount_norm: -0.18,
            kind: KnobModulationKind::Automation,
        }));
        state.cutoff_knob.begin_drag(200.0);
        state.cutoff_knob.drag_to(170.0, true);
        state
            .stereo_meter
            .update_stereo(1.05, 0.65, 0.45, 0.3, 0.016);

        let app = PolishShowcaseApp::new(state, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render polished widgets");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, w as f32, h as f32)));
        if let Some(dir) = &capture_dir {
            img.save_png(dir.join(format!("{name}.png")))
                .expect("save screenshot png");
        }
    }
}
