use std::io;
use std::process::ExitCode;

use unbound_app::control_plane::ControlPlaneConfig;
use unbound_app::launch::launch_options;
use unbound_app::prelude::{AppRuntime, HostProfile, WindowConfig, WindowedRunner};
use unbound_daw::app::DawApp;
use unbound_daw::config::parse_launch_config_from_env;
use unbound_daw::control::{check_expected_revision, resolve_expected_revision};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_dsp::build_demo_project;
use unbound_daw_mcp::{McpSessionHost, run_stdio_loop};
use unbound_ui::math::Vec2;
use unbound_ui::platform::PlatformWindow;

fn run_headless_smoke(app: DawApp, width: u32, height: u32) -> Result<(), String> {
    let initial_theme = app.initial_theme();
    let mut runtime = AppRuntime::new(app, Vec2::new(width as f32, height as f32));
    runtime.set_theme(initial_theme);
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
        title: "Unbound DAW".to_string(),
        width,
        height,
        ..Default::default()
    };

    let launch = launch_options();
    let host_capabilities = HostProfile::DesktopApp
        .capabilities()
        .with_desktop_startup_warmup(false);
    let resolved_window_config = host_capabilities.apply_to_window_config(window_config);
    let mut applied_theme = None;
    let runner =
        WindowedRunner::with_host_capabilities(app, &resolved_window_config, host_capabilities)
            .with_control_plane_config(
                ControlPlaneConfig::default()
                    .apply_launch_options_for_host(launch, &host_capabilities),
            )
            .with_control_extension(|runtime, method, params| {
                let expected = resolve_expected_revision(None, &params);
                check_expected_revision(expected, runtime.state().snapshot.project_revision)
                    .map_err(|err| err.to_string())?;
                let cmd = method.strip_prefix("app.").unwrap_or(method);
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
                    let _ = runtime.set_theme(desired_theme);
                }
                runtime.invalidate();
                serde_json::to_value(summary).map_err(|err| err.to_string())
            })
            .with_frame_callback(move |runtime| {
                let desired = runtime.state().theme;
                if applied_theme != Some(desired) {
                    runtime.set_theme(desired);
                    applied_theme = Some(desired);
                }
                let _ = initial_theme;
            });

    let window = match PlatformWindow::new(&resolved_window_config) {
        Ok(window) => window,
        Err(err) => {
            eprintln!("创建桌面窗口失败：{err}");
            return ExitCode::FAILURE;
        }
    };
    match window.run(runner) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("运行桌面窗口失败：{err}");
            ExitCode::FAILURE
        }
    }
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
