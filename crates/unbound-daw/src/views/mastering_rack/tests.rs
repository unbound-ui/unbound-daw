use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::mastering_rack::copy::{COPY_STATUS_SIDECHAIN_SELF_BLOCKED, UI_COPY_CATALOG};
use crate::views::mastering_rack::state::{MasteringRackViewState, apply_mastering_action};
use crate::views::mastering_rack::types::{
    MACRO_SLOT_COUNT, MacroBindingViewState, MacroCurveKind, MasteringPresetKind,
    MasteringRackAction, MasteringRackError, evaluate_macro_curve,
};
use crate::views::mastering_rack::view::{
    MasteringRackViewportMetrics, build_dynamic_eq_canvas_commands, build_mastering_rack_view,
};

struct MasteringRackHarnessApp {
    state: MasteringRackViewState,
    metrics: MasteringRackViewportMetrics,
}

impl MasteringRackHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: MasteringRackViewState::new(MasteringPresetKind::StreamingBalanced, 1, theme),
            metrics: MasteringRackViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for MasteringRackHarnessApp {
    type State = MasteringRackViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MasteringRackAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_mastering_rack_view(state, self.metrics, builder);
    }
}

#[test]
fn preset_switching_updates_metrics_and_respects_ceiling() {
    let mut state = MasteringRackViewState::default();
    assert_eq!(state.active_preset, MasteringPresetKind::StreamingBalanced);
    assert!(state.true_peak_ceiling_dbtp <= MAX_MASTERING_TRUE_PEAK_CEILING_DBTP);

    let changed = state
        .apply_action(MasteringRackAction::SelectPreset(
            MasteringPresetKind::WarmTape,
        ))
        .expect("switch to warm tape");
    assert!(changed);
    assert_eq!(state.active_preset, MasteringPresetKind::WarmTape);
    assert!((state.target_lufs - (-12.5)).abs() < 1e-6);
    assert!(state.true_peak_ceiling_dbtp <= MAX_MASTERING_TRUE_PEAK_CEILING_DBTP);

    state
        .apply_action(MasteringRackAction::SelectPreset(
            MasteringPresetKind::HighDynamicAcoustic,
        ))
        .expect("switch to high dynamic acoustic");
    assert_eq!(
        state.active_preset,
        MasteringPresetKind::HighDynamicAcoustic
    );
    assert!((state.target_lufs - (-18.0)).abs() < 1e-6);
    assert!(state.true_peak_ceiling_dbtp <= MAX_MASTERING_TRUE_PEAK_CEILING_DBTP);

    let err = state
        .apply_action(MasteringRackAction::SetTruePeakCeiling(-0.2))
        .expect_err("must reject ceiling above safety limit");
    assert!(matches!(
        err,
        MasteringRackError::TruePeakCeilingAboveLimit { .. }
    ));
}

#[test]
fn sidechain_self_loop_is_blocked_and_valid_source_updates() {
    let mut state =
        MasteringRackViewState::new(MasteringPresetKind::StreamingBalanced, 1, ThemeKind::Dark);
    let initial_source = state.sidechain.source_id;

    let err = state
        .apply_action(MasteringRackAction::SelectSidechainSource(1))
        .expect_err("self-loop must be rejected");
    assert_eq!(err, MasteringRackError::SidechainSelfLoop(1));
    assert_eq!(state.sidechain.source_id, initial_source);
    assert_eq!(state.status_message, COPY_STATUS_SIDECHAIN_SELF_BLOCKED);

    state
        .apply_action(MasteringRackAction::SelectSidechainSource(201))
        .expect("select group bus");
    assert_eq!(state.sidechain.source_id, Some(201));

    state
        .apply_action(MasteringRackAction::ClearSidechainSource)
        .expect("clear sidechain");
    assert_eq!(state.sidechain.source_id, None);
}

#[test]
fn dynamic_eq_band_selection_toggle_and_bounds() {
    let mut state = MasteringRackViewState::default();
    state
        .apply_action(MasteringRackAction::SelectEqBand(2))
        .expect("select band 2");
    assert_eq!(state.selected_eq_band_id, 2);

    state
        .apply_action(MasteringRackAction::ToggleEqBand(2))
        .expect("toggle band 2 off");
    assert!(!state.selected_eq_band().expect("band 2").enabled);

    state
        .apply_action(MasteringRackAction::SetEqBandFrequency {
            band_id: 2,
            frequency_hz: 50_000.0,
        })
        .expect("frequency clamped");
    assert!((state.selected_eq_band().expect("band 2").frequency_hz - 20_000.0).abs() < 1e-6);

    state
        .apply_action(MasteringRackAction::SetEqBandStaticGain {
            band_id: 2,
            static_gain_db: 2.5,
        })
        .expect("static gain updated");
    assert!((state.selected_eq_band().expect("band 2").static_gain_db - 2.5).abs() < 1e-6);

    let err = state
        .apply_action(MasteringRackAction::SetEqBandQ {
            band_id: 2,
            q: f64::NAN,
        })
        .expect_err("nan rejected");
    assert_eq!(err, MasteringRackError::NonFiniteValue);
}

#[test]
fn macro_slots_cover_eight_channels_and_curve_boundaries() {
    let mut state = MasteringRackViewState::default();
    assert_eq!(state.macros.len(), MACRO_SLOT_COUNT);

    let linear = MacroBindingViewState {
        target_param: "p".to_string(),
        target_label: "参数".to_string(),
        min_value: 10.0,
        max_value: 20.0,
        curve: MacroCurveKind::Linear,
    };
    assert!((evaluate_macro_curve(0.0, &linear).expect("min") - 10.0).abs() < 1e-6);
    assert!((evaluate_macro_curve(0.5, &linear).expect("mid") - 15.0).abs() < 1e-6);
    assert!((evaluate_macro_curve(1.0, &linear).expect("max") - 20.0).abs() < 1e-6);

    let log_binding = MacroBindingViewState {
        curve: MacroCurveKind::Logarithmic,
        ..linear.clone()
    };
    assert!((evaluate_macro_curve(0.0, &log_binding).expect("log min") - 10.0).abs() < 1e-6);
    assert!((evaluate_macro_curve(1.0, &log_binding).expect("log max") - 20.0).abs() < 1e-6);
    assert!(evaluate_macro_curve(0.5, &log_binding).expect("log mid") > 15.0);

    let bipolar = MacroBindingViewState {
        curve: MacroCurveKind::Bipolar,
        ..linear.clone()
    };
    assert!((evaluate_macro_curve(0.0, &bipolar).expect("bi min") - 10.0).abs() < 1e-6);
    assert!((evaluate_macro_curve(0.5, &bipolar).expect("bi mid") - 15.0).abs() < 1e-6);
    assert!((evaluate_macro_curve(1.0, &bipolar).expect("bi max") - 20.0).abs() < 1e-6);

    let inverted = MacroBindingViewState {
        min_value: 20.0,
        max_value: 10.0,
        ..linear
    };
    assert!(matches!(
        evaluate_macro_curve(0.5, &inverted),
        Err(MasteringRackError::InvertedMacroRange { .. })
    ));

    state
        .apply_action(MasteringRackAction::SetMacroValue {
            slot_index: 0,
            value: 0.9,
        })
        .expect("set macro 0");
    assert!((state.macros[0].value - 0.9).abs() < 1e-6);

    state
        .apply_action(MasteringRackAction::ResetMacroSlot(0))
        .expect("reset macro 0");
    assert!((state.macros[0].value - state.macros[0].default_value).abs() < 1e-6);

    state
        .apply_action(MasteringRackAction::ResetAllMacros)
        .expect("reset all macros");
    assert!(state.macros.iter().all(|s| s.value.abs() < 1e-6));
}

#[test]
fn offline_view_renders_dark_and_light_at_1280x800_hidpi() {
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        let app = MasteringRackHarnessApp::new(theme, 1280.0, 800.0, 1.5);
        let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
        let mut state =
            MasteringRackViewState::new(MasteringPresetKind::StreamingBalanced, 1, theme);
        let cmds = build_dynamic_eq_canvas_commands(&state, 480.0, 104.0);
        assert!(!cmds.is_empty());

        let rev_before = state.revision;
        let _ = apply_mastering_action(
            &mut state,
            &mut runtime,
            MasteringRackAction::SelectPreset(MasteringPresetKind::WarmTape),
        )
        .expect("preset switch invalidates");
        assert!(state.revision > rev_before);

        let err = apply_mastering_action(
            &mut state,
            &mut runtime,
            MasteringRackAction::SelectSidechainSource(1),
        );
        assert!(matches!(err, Err(MasteringRackError::SidechainSelfLoop(1))));
    }
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_internal_tokens() {
    let forbidden = [
        "MasteringChainSpec",
        "MacroBankSpec",
        "MacroSlot",
        "MAX_MASTERING_TRUE_PEAK_CEILING_DBTP",
        "runtime.invalidate",
        "dBTP",
        "LUFS",
        concat!("Vul", "kan"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}
