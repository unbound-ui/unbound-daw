use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::midi_fx_rack::{
    KEY_MIDI_FX_ADD_ARP_BTN, KEY_MIDI_FX_ADD_CHORD_BTN, KEY_MIDI_FX_ADD_REPEAT_BTN,
    KEY_MIDI_FX_ADD_SCALE_BTN, KEY_MIDI_FX_ADD_VELOCITY_BTN, KEY_MIDI_FX_CLEAR_BTN,
    KEY_MIDI_FX_GLOBAL_BYPASS_BTN, MidiFxRackAction, MidiFxRackViewState,
    MidiFxRackViewportMetrics, UI_COPY_CATALOG, build_midi_fx_rack_view,
    build_signal_flow_canvas_commands,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_fx::{MidiFxKind, MidiFxParams, MidiFxSlotId};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct MidiFxHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
}

struct MidiFxHarnessState {
    rack_view: MidiFxRackViewState,
    received_actions: Vec<MidiFxRackAction>,
}

impl Application for MidiFxHarnessApp {
    type State = MidiFxHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let mut rack_view = MidiFxRackViewState::new(TrackId::new(1), "主合成器");
        rack_view.theme = self.initial_theme;
        MidiFxHarnessState {
            rack_view,
            received_actions: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.rack_view.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<MidiFxRackAction>(ctx) {
            state.received_actions.push(action);
            if state.rack_view.apply_action(action).unwrap_or(false) {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let metrics = MidiFxRackViewportMetrics::from_viewport(
            self.viewport_width,
            self.viewport_height,
            1.0,
        );
        build_midi_fx_rack_view(&state.rack_view, metrics, view);
    }
}

#[test]
fn midi_fx_rack_dark_light_render_and_add_clear_bypass_interactions() {
    let mut runtime = AppRuntime::new(
        MidiFxHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            viewport_height: 800.0,
        },
        Vec2::new(1280.0, 800.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let add_keys = [
        KEY_MIDI_FX_ADD_ARP_BTN,
        KEY_MIDI_FX_ADD_CHORD_BTN,
        KEY_MIDI_FX_ADD_SCALE_BTN,
        KEY_MIDI_FX_ADD_REPEAT_BTN,
        KEY_MIDI_FX_ADD_VELOCITY_BTN,
    ];
    for key in add_keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        runtime.invalidate();
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }
    assert_eq!(runtime.state().rack_view.rack.slots.len(), 5);
    assert_eq!(runtime.state().rack_view.active_slot_count(), 5);

    runtime.dispatch(AppEvent::Click {
        node: KEY_MIDI_FX_GLOBAL_BYPASS_BTN,
        pos: Vec2::ZERO,
        count: 1,
    });
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert!(runtime.state().rack_view.rack.bypass);
    assert_eq!(runtime.state().rack_view.active_slot_count(), 0);

    runtime.set_theme(ThemeKind::Light);
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let dark_state = MidiFxRackViewState::new(TrackId::new(1), "测试").with_default_chain();
    let mut light_state = dark_state.clone();
    light_state.theme = ThemeKind::Light;
    assert_ne!(
        build_signal_flow_canvas_commands(&dark_state, 600.0, 50.0),
        build_signal_flow_canvas_commands(&light_state, 600.0, 50.0)
    );

    runtime.dispatch(AppEvent::Click {
        node: KEY_MIDI_FX_CLEAR_BTN,
        pos: Vec2::ZERO,
        count: 1,
    });
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert!(runtime.state().rack_view.rack.slots.is_empty());
}

#[test]
fn midi_fx_rack_state_reorder_collapse_bypass_and_param_edits() {
    let mut state = MidiFxRackViewState::new(TrackId::new(2), "合成主音").with_default_chain();
    assert_eq!(state.rack.slots.len(), 5);
    let first_id = state.rack.slots[0].id;
    let second_id = state.rack.slots[1].id;

    assert!(
        state
            .apply_action(MidiFxRackAction::MoveSlotDown(first_id))
            .unwrap()
    );
    assert_eq!(state.rack.slots[0].id, second_id);
    assert_eq!(state.rack.slots[1].id, first_id);

    assert!(
        state
            .apply_action(MidiFxRackAction::MoveSlotUp(first_id))
            .unwrap()
    );
    assert_eq!(state.rack.slots[0].id, first_id);

    assert!(
        state
            .apply_action(MidiFxRackAction::ToggleSlotCollapsed(first_id))
            .unwrap()
    );
    assert!(state.is_slot_collapsed(first_id));
    assert!(
        state
            .apply_action(MidiFxRackAction::ToggleSlotCollapsed(first_id))
            .unwrap()
    );
    assert!(!state.is_slot_collapsed(first_id));

    assert!(
        state
            .apply_action(MidiFxRackAction::ToggleSlotBypass(first_id))
            .unwrap()
    );
    assert_eq!(state.active_slot_count(), 4);

    assert!(
        state
            .apply_action(MidiFxRackAction::StepArpOctaves {
                slot_id: first_id,
                delta: 2,
            })
            .unwrap()
    );
    if let MidiFxParams::Arpeggiator(p) = &state.rack.slots[0].params {
        assert_eq!(p.octaves, 3);
    } else {
        panic!("expected arpeggiator params");
    }

    assert!(
        state
            .apply_action(MidiFxRackAction::RemoveSlot(MidiFxSlotId::new(5)))
            .unwrap()
    );
    assert_eq!(state.rack.slots.len(), 4);
    assert!(
        state
            .apply_action(MidiFxRackAction::AddEffect(MidiFxKind::VelocityCurve))
            .unwrap()
    );
    assert_eq!(state.rack.slots.len(), 5);
}

#[test]
fn midi_fx_rack_ui_copy_zero_engineering_jargon() {
    let banned = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
        "DSP",
        "TransactionBus",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for token in banned {
            assert!(
                !entry.contains(token),
                "forbidden jargon '{token}' found in '{entry}'"
            );
        }
    }
}
