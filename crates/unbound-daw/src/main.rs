use std::io;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use serde_json::json;
use unbound_app::control_plane::ControlPlaneConfig;
use unbound_app::launch::launch_options;
use unbound_app::prelude::{AppRuntime, HostProfile, WindowConfig, WindowedRunner};
use unbound_app::{InvocationActor, InvocationContext};
use unbound_daw::app::DawApp;
use unbound_daw::app::theme_host::{DAW_APP_DISPLAY_TITLE, DawThemeHost};
use unbound_daw::config::parse_launch_config_from_env;
use unbound_daw::control::is_theme_capability;
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_dsp::build_demo_project;
use unbound_daw_mcp::{McpSessionHost, run_stdio_loop};
use unbound_ui::math::Vec2;
use unbound_ui::platform::PlatformWindow;

fn run_headless_smoke(app: DawApp, width: u32, height: u32) -> Result<(), String> {
    let initial_theme = app.initial_theme();
    let mut theme_host = DawThemeHost::with_default_path(initial_theme);
    let mut runtime = AppRuntime::new(app, Vec2::new(width as f32, height as f32));
    let _ = runtime.set_theme(initial_theme);
    let _ = theme_host.sync_runtime(&mut runtime);
    runtime.enable_debug_sanitizers(true);
    let report = runtime.frame(0.0);
    if report.primitives == 0 {
        return Err("首帧未产出任何绘制图元".to_string());
    }
    Ok(())
}

fn run_headless_collab_stdio() -> Result<(), String> {
    let demo = build_demo_project().map_err(|err| err.to_string())?;
    let history = HistoryConfig::new(128).map_err(|err| err.to_string())?;
    let mut host =
        McpSessionHost::from_project((*demo).clone(), history).map_err(|err| err.to_string())?;
    let stdin = io::stdin();
    let stdout = io::stdout();
    let _ =
        run_stdio_loop(&mut host, stdin.lock(), stdout.lock()).map_err(|err| err.to_string())?;
    Ok(())
}

#[allow(clippy::large_unopt_stack_frames)]
fn run_desktop_window(
    app: DawApp,
    initial_theme: unbound_ui::theme::ThemeKind,
    width: u32,
    height: u32,
) -> ExitCode {
    let window_config = WindowConfig {
        title: DAW_APP_DISPLAY_TITLE.to_string(),
        width,
        height,
        ..Default::default()
    };

    let launch = launch_options();
    let host_capabilities = HostProfile::DesktopApp
        .capabilities()
        .with_desktop_startup_warmup(false);
    let resolved_window_config = host_capabilities.apply_to_window_config(window_config);
    let theme_host = Arc::new(Mutex::new(DawThemeHost::with_default_path(initial_theme)));
    let editor_bridge = theme_host.lock().expect("theme host lock").editor_bridge();
    let control_theme_host = Arc::clone(&theme_host);
    let frame_theme_host = Arc::clone(&theme_host);

    let runner =
        WindowedRunner::with_host_capabilities(app, &resolved_window_config, host_capabilities)
            .with_theme_editor(editor_bridge, DawThemeHost::create_editor_factory())
            .with_control_plane_config(
                ControlPlaneConfig::default()
                    .apply_launch_options_for_host(launch, &host_capabilities),
            )
            .with_control_extension(move |runtime, method, params| {
                let cmd = method.strip_prefix("app.").unwrap_or(method);
                if is_theme_capability(cmd) {
                    let inv_ctx = InvocationContext::new(InvocationActor::Agent, "control-ext");
                    let mut host = control_theme_host
                        .lock()
                        .map_err(|_| "主题宿主锁异常".to_string())?;
                    let value = host
                        .invoke_theme_capability(cmd, &inv_ctx, params)
                        .map_err(|err| err.to_string())?;
                    let _ = host.sync_runtime(runtime);
                    return Ok(value);
                }
                if cmd == "daw.theme.editor.open" {
                    let mut host = control_theme_host
                        .lock()
                        .map_err(|_| "主题宿主锁异常".to_string())?;
                    let (_, opened) = host.open_theme_editor(None);
                    return Ok(json!({ "open": true, "newly_opened": opened }));
                }
                if cmd == "daw.theme.editor.close" {
                    let mut host = control_theme_host
                        .lock()
                        .map_err(|_| "主题宿主锁异常".to_string())?;
                    let closed = host.close_theme_editor();
                    return Ok(json!({ "open": false, "was_open": closed }));
                }
                if cmd == "daw.inspect" {
                    let (app, state) = runtime.application_and_state_mut();
                    let summary = app.inspect_summary(state);
                    return serde_json::to_value(summary).map_err(|err| err.to_string());
                }
                let (summary, desired_theme) = {
                    let (app, state) = runtime.application_and_state_mut();
                    let summary = app
                        .execute_control(state, cmd, &params)
                        .map_err(|err| err.to_string())?;
                    (summary, state.theme)
                };
                if cmd == "daw.theme.set" {
                    let transparency = runtime.context().transparency_enabled();
                    if let Ok(mut host) = control_theme_host.lock() {
                        let _ = host.set_theme_kind(desired_theme, transparency);
                        let _ = runtime.set_theme(desired_theme);
                        let _ = host.sync_runtime(runtime);
                    }
                } else {
                    runtime.invalidate();
                }
                serde_json::to_value(summary).map_err(|err| err.to_string())
            })
            .with_frame_callback(move |runtime| {
                if let Ok(mut host) = frame_theme_host.lock() {
                    let _ = host.sync_runtime(runtime);
                }
            });

    let window = match PlatformWindow::new(&resolved_window_config) {
        Ok(window) => window,
        Err(err) => {
            eprintln!("创建桌面窗口失败：{err}");
            return ExitCode::FAILURE;
        }
    };
    let exit = match window.run(runner) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("运行桌面窗口失败：{err}");
            ExitCode::FAILURE
        }
    };
    if let Ok(mut host) = theme_host.lock() {
        let _ = host.flush_persistence();
    }
    exit
}

fn main() -> ExitCode {
    let launch_config = match parse_launch_config_from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("启动参数错误：{err}");
            return ExitCode::FAILURE;
        }
    };

    if launch_config.mcp_stdio {
        return match run_headless_collab_stdio() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("无头智能协同会话失败：{err}");
                ExitCode::FAILURE
            }
        };
    }

    let initial_theme = launch_config.theme;
    let headless_check = launch_config.headless_check;
    let window_width = launch_config.window_width;
    let window_height = launch_config.window_height;
    let app = match DawApp::new(launch_config) {
        Ok(app) => app,
        Err(err) => {
            eprintln!("初始化工作区失败：{err}");
            return ExitCode::FAILURE;
        }
    };

    if headless_check {
        return match run_headless_smoke(app, window_width, window_height) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("无头冒烟检查失败：{err}");
                ExitCode::FAILURE
            }
        };
    }

    run_desktop_window(app, initial_theme, window_width, window_height)
}
