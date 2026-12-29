use serde_json::json;
use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ui_key,
};
use unbound_app::{
    CapabilityError, CommandRisk, ExecutionMode as CapabilityExecutionMode, InvocationActor,
    InvocationContext, ViewBuilder,
};
use unbound_daw::app::DawApp;
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::{daw_capability_registry, resolve_capability_expected_revision};
use unbound_ui::input::PointerButton;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

#[derive(Default)]
struct DoubleClickProbeState {
    double_clicks: usize,
    drag_starts: usize,
}

struct DoubleClickProbeApp;

impl Application for DoubleClickProbeApp {
    type State = DoubleClickProbeState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        DoubleClickProbeState::default()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        match event {
            AppEvent::DoubleClick { .. } => {
                state.double_clicks += 1;
                EventOutcome::new(DirtyFlags::NONE)
            }
            AppEvent::DragStart { .. } => {
                state.drag_starts += 1;
                EventOutcome::new(DirtyFlags::NONE)
            }
            _ => EventOutcome::new(DirtyFlags::NONE),
        }
    }

    fn view(&mut self, _state: &Self::State, view: &mut ViewBuilder<'_>) {
        let desc = RawNodeDesc::container()
            .width(Dim::px(400.0))
            .height(Dim::px(300.0))
            .fill(unbound_ui::theme::Token::SURFACE_SUNKEN.raw());
        view.container(ui_key!("m5_double_click_probe"), desc, |_| {});
    }
}

#[test]
fn double_click_second_press_micro_jitter_does_not_trigger_drag() {
    let mut runtime = AppRuntime::new(DoubleClickProbeApp, Vec2::new(640.0, 480.0));
    let _ = runtime.frame(0.0);

    let first_pos = Vec2::new(120.0, 120.0);
    let _ = runtime.pointer_down(first_pos, PointerButton::Left);
    let _ = runtime.pointer_up(first_pos, PointerButton::Left);

    let second_down_pos = Vec2::new(121.0, 120.0);
    let _ = runtime.pointer_down(second_down_pos, PointerButton::Left);
    let jitter_pos = Vec2::new(124.5, 120.0);
    let _ = runtime.pointer_move(jitter_pos);
    let _ = runtime.pointer_up(jitter_pos, PointerButton::Left);

    let (_, state) = runtime.application_and_state_mut();
    assert_eq!(state.drag_starts, 0);
    assert_eq!(state.double_clicks, 1);
}

#[test]
fn control_plane_capability_registry_and_expected_revision_passthrough() {
    let registry = daw_capability_registry();
    assert_eq!(
        registry.get("daw.inspect").expect("daw.inspect").risk,
        CommandRisk::ReadOnly
    );
    assert_eq!(
        registry
            .get("daw.export.wav")
            .expect("daw.export.wav")
            .execution_mode,
        CapabilityExecutionMode::AsyncJob
    );
    assert!(registry.get("job.status").is_some());
    assert!(registry.get("job.cancel").is_some());
    assert!(registry.get("job.list").is_some());

    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let initial_rev = runtime
        .application_and_state_mut()
        .1
        .snapshot
        .project_revision;

    let matching_ctx = InvocationContext::new(InvocationActor::Agent, "req-bpm-ok")
        .with_expected_revision(initial_rev);
    assert_eq!(
        resolve_capability_expected_revision(&json!({}), &matching_ctx).expect("resolve ctx rev"),
        Some(initial_rev)
    );

    let ok_val = runtime
        .dispatch_capability("daw.transport.bpm", json!({ "bpm": 128.0 }), &matching_ctx)
        .expect("matching expected_revision should succeed");
    assert!(ok_val.is_object());
    assert_eq!(
        runtime.application_and_state_mut().1.snapshot.bpm_milli,
        128_000
    );
    let updated_rev = runtime
        .application_and_state_mut()
        .1
        .snapshot
        .project_revision;
    assert!(updated_rev > initial_rev);

    let stale_ctx = InvocationContext::new(InvocationActor::Agent, "req-bpm-stale")
        .with_expected_revision(initial_rev);
    let conflict_err = runtime
        .dispatch_capability("daw.transport.bpm", json!({ "bpm": 140.0 }), &stale_ctx)
        .expect_err("stale expected_revision must fail");
    assert_eq!(conflict_err.code(), "revision_conflict");
    assert_eq!(conflict_err.json_rpc_code(), -32009);
    assert!(conflict_err.is_retryable());
    assert!(matches!(
        conflict_err,
        CapabilityError::RevisionConflict {
            expected: Some(exp),
            actual: Some(act),
            ..
        } if exp == initial_rev && act == updated_rev
    ));
    assert_eq!(
        runtime.application_and_state_mut().1.snapshot.bpm_milli,
        128_000
    );

    let mismatch_ctx = InvocationContext::new(InvocationActor::Agent, "req-bpm-mismatch")
        .with_expected_revision(updated_rev);
    let mismatch_err = runtime
        .dispatch_capability(
            "daw.transport.bpm",
            json!({ "bpm": 135.0, "expected_revision": initial_rev }),
            &mismatch_ctx,
        )
        .expect_err("mismatched expected_revision sources must fail");
    assert_eq!(mismatch_err.code(), "invalid_input");
}

#[test]
fn headless_first_frame_primitives_and_startup_warmup_contract() {
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        let config = LaunchConfig {
            theme,
            ..LaunchConfig::default()
        };
        let app = DawApp::new(config).expect("init daw app");
        let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
        runtime.set_theme(theme);
        runtime.enable_debug_sanitizers(true);
        let report = runtime.frame(0.0);
        assert!(
            report.primitives > 0,
            "first frame must emit primitives for {theme:?}"
        );
    }

    let main_src = include_str!("../../src/main.rs");
    assert!(main_src.contains(".with_desktop_startup_warmup(false)"));
}
