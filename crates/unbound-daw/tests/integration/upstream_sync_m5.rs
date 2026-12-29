use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use unbound_app::control_plane::{
    ControlPlaneConfig, ControlPlaneGateway, ControlPlanePolicy, ControlPlaneTransport,
    JSON_RPC_ERR_REVISION_CONFLICT,
};
use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, ButtonDesc, DirtyFlags, EventOutcome,
    HostProfile, PointerButton, ViewBuilder, WindowConfig,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_app::{CapabilityError, InvocationActor, InvocationContext};
use unbound_daw::app::DawApp;
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::{
    DawControlCapabilityProvider, check_expected_revision, daw_capability_registry,
    resolve_expected_revision,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

const KEY_JITTER_ROOT: u64 = 0xD001_0000;
const KEY_JITTER_TARGET: u64 = 0xD001_0001;

fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("unbound-daw-{tag}-{}-{nanos}", std::process::id()))
}

#[derive(Default)]
struct DoubleClickJitterState {
    double_clicks: u32,
    drags: u32,
}

struct DoubleClickJitterApp;

impl Application for DoubleClickJitterApp {
    type State = DoubleClickJitterState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        Self::State::default()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        match event {
            AppEvent::DoubleClick {
                node: KEY_JITTER_TARGET,
                ..
            } => {
                state.double_clicks += 1;
                EventOutcome::new(DirtyFlags::PAINT)
            }
            AppEvent::Drag {
                node: KEY_JITTER_TARGET,
                ..
            } => {
                state.drags += 1;
                EventOutcome::new(DirtyFlags::PAINT)
            }
            _ => EventOutcome::new(DirtyFlags::NONE),
        }
    }

    fn view(&mut self, _state: &Self::State, view: &mut ViewBuilder<'_>) {
        view.column(KEY_JITTER_ROOT, |v| {
            v.button(
                KEY_JITTER_TARGET,
                ButtonDesc::new(Rect::new(0.0, 0.0, 160.0, 60.0), "目标"),
            );
        });
    }
}

#[test]
fn double_click_second_press_jitter_does_not_trigger_drag() {
    let mut runtime = AppRuntime::new(DoubleClickJitterApp, Vec2::new(320.0, 200.0));
    let _ = runtime.frame(0.0);

    let rect = runtime
        .widget_rect(KEY_JITTER_TARGET)
        .expect("jitter target mounted");
    let origin = Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    );
    let jittered = Vec2::new(origin.x + 3.4, origin.y);

    let _ = runtime.pointer_down(origin, PointerButton::Left);
    let _ = runtime.pointer_up(origin, PointerButton::Left);

    runtime.sync_wall_clock(0.12);

    let _ = runtime.pointer_down(origin, PointerButton::Left);
    let _ = runtime.pointer_move(jittered);
    let _ = runtime.pointer_up(jittered, PointerButton::Left);

    assert_eq!(runtime.state().drags, 0);
    assert_eq!(runtime.state().double_clicks, 1);
}

#[test]
fn control_plane_capability_registry_and_expected_revision_pass_through() {
    let registry = daw_capability_registry();
    assert!(registry.get("daw.inspect").is_some());
    assert!(registry.get("daw.transport.bpm").is_some());
    assert!(registry.get("job.status").is_some());
    assert_eq!(JSON_RPC_ERR_REVISION_CONFLICT, -32009);

    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let _ = runtime.frame(0.0);

    let initial_rev = runtime.state().snapshot.project_revision;
    let ok_ctx = InvocationContext::new(InvocationActor::Agent, "req-m5-ok")
        .with_expected_revision(initial_rev);

    let mut app_ctx = AppContext::new(Vec2::new(1280.0, 800.0));
    let updated_value = {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .on_capability(
                state_ref,
                "daw.transport.bpm",
                json!({ "bpm": 128.0 }),
                &ok_ctx,
                &mut app_ctx,
            )
            .expect("matching expected_revision should succeed")
    };
    assert!(updated_value.is_object());
    assert_eq!(runtime.state().snapshot.bpm_milli, 128_000);
    let next_rev = runtime.state().snapshot.project_revision;
    assert!(next_rev > initial_rev);

    let stale_err = {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .on_capability(
                state_ref,
                "daw.transport.bpm",
                json!({ "bpm": 140.0 }),
                &ok_ctx,
                &mut app_ctx,
            )
            .expect_err("stale expected_revision must fail with revision conflict")
    };
    assert_eq!(
        stale_err,
        CapabilityError::RevisionConflict {
            message: format!("工程版本冲突：期望版本 {initial_rev}，当前版本 {next_rev}"),
            expected: Some(initial_rev),
            actual: Some(next_rev),
        }
    );
    assert_eq!(runtime.state().snapshot.bpm_milli, 128_000);

    let param_stale_err = {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .on_capability(
                state_ref,
                "daw.transport.bpm",
                json!({ "bpm": 145.0, "expectedRevision": initial_rev }),
                &InvocationContext::new(InvocationActor::Agent, "req-m5-param-stale"),
                &mut app_ctx,
            )
            .expect_err("stale params expectedRevision must fail with revision conflict")
    };
    assert!(matches!(
        param_stale_err,
        CapabilityError::RevisionConflict {
            expected: Some(exp),
            actual: Some(act),
            ..
        } if exp == initial_rev && act == next_rev
    ));

    let runtime_dir = unique_temp_dir("cp-gateway-m5");
    let _ = fs::create_dir_all(&runtime_dir);
    let config = ControlPlaneConfig {
        policy: ControlPlanePolicy::Disabled,
        transport: ControlPlaneTransport::LocalIpc,
        no_auth: true,
        app_name: "unbound-daw-m5-test".to_string(),
        runtime_dir: Some(runtime_dir.clone()),
        headless: true,
        offscreen: true,
        allow_test_injectors: true,
    };
    let gateway = ControlPlaneGateway::start(config).expect("start control plane gateway");
    gateway
        .register_capability_provider(&DawControlCapabilityProvider)
        .expect("register daw provider on gateway");
    let shared_rev = Arc::new(Mutex::new(next_rev));
    let shared_rev_handler = Arc::clone(&shared_rev);
    gateway
        .register_capability_handler(
            "daw.transport.bpm",
            Arc::new(move |ctx: &InvocationContext, params: serde_json::Value| {
                let mut guard = shared_rev_handler
                    .lock()
                    .map_err(|_| CapabilityError::internal("revision lock poisoned"))?;
                let expected = resolve_expected_revision(ctx.expected_revision, &params);
                check_expected_revision(expected, *guard)?;
                *guard += 1;
                Ok(json!({ "project_revision": *guard, "bpm": params["bpm"] }))
            }),
        )
        .expect("register bpm handler on gateway");

    let gateway_ok = gateway
        .invoke_capability(
            "daw.transport.bpm",
            &InvocationContext::new(InvocationActor::Agent, "req-m5-gw-ok")
                .with_expected_revision(next_rev),
            json!({ "bpm": 134.0 }),
        )
        .expect("gateway invoke with matching expected_revision");
    assert_eq!(gateway_ok["project_revision"].as_u64(), Some(next_rev + 1));

    let gateway_conflict = gateway
        .invoke_capability(
            "daw.transport.bpm",
            &InvocationContext::new(InvocationActor::Agent, "req-m5-gw-stale")
                .with_expected_revision(next_rev),
            json!({ "bpm": 136.0 }),
        )
        .expect_err("gateway invoke with stale expected_revision must conflict");
    assert!(matches!(
        gateway_conflict,
        CapabilityError::RevisionConflict {
            expected: Some(exp),
            actual: Some(act),
            ..
        } if exp == next_rev && act == next_rev + 1
    ));

    let _ = fs::remove_dir_all(&runtime_dir);
}

#[test]
fn headless_offscreen_first_frame_and_startup_warmup_config() {
    let host_capabilities = HostProfile::DesktopApp
        .capabilities()
        .with_desktop_startup_warmup(false);
    assert!(!host_capabilities.desktop_startup_warmup);

    let window_config = WindowConfig {
        title: "Unbound DAW".to_string(),
        width: 1280,
        height: 800,
        ..Default::default()
    };
    let resolved = host_capabilities.apply_to_window_config(window_config);
    assert_eq!(resolved.width, 1280);
    assert_eq!(resolved.height, 800);

    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    runtime.set_theme(ThemeKind::Dark);
    runtime.enable_debug_sanitizers(true);
    let first_frame = runtime.frame(0.0);
    assert!(first_frame.primitives > 0);

    let app_offscreen = DawApp::new(LaunchConfig::default()).expect("init daw app for offscreen");
    if let Ok(mut harness) = OffscreenTestHarness::try_new(app_offscreen, 1280, 800) {
        let img = harness.render_frame(0.0).expect("render offscreen frame");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1280.0, 800.0)));
    }
}
