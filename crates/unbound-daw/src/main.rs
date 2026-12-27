use std::io;
use std::process::ExitCode;

use unbound_app::control_plane::ControlPlaneConfig;
use unbound_app::prelude::{
    AppRuntime, HostProfile, WindowConfig, WindowedRunOptions, run_windowed_with_options,
};
use unbound_daw::app::DawApp;
use unbound_daw::config::parse_launch_config_from_env;
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_dsp::build_demo_project;
use unbound_daw_mcp::{McpSessionHost, run_stdio_loop};
use unbound_ui::math::Vec2;

fn run_headless_smoke(app: DawApp) -> Result<(), String> {
    let initial_theme = app.initial_theme();
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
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
    let app = match DawApp::new(launch_config) {
        Ok(app) => app,
        Err(err) => {
            eprintln!("初始化工作区失败：{err}");
            return ExitCode::FAILURE;
        }
    };

    if headless_check {
        return match run_headless_smoke(app) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("无头冒烟检查失败：{err}");
                ExitCode::FAILURE
            }
        };
    }

    let window_config = WindowConfig {
        title: "Unbound DAW".to_string(),
        width: 1280,
        height: 800,
        ..Default::default()
    };

    let host_capabilities = HostProfile::DesktopApp
        .capabilities()
        .with_desktop_startup_warmup(false);
    let mut applied_theme = None;
    let options = WindowedRunOptions::with_capabilities(host_capabilities, window_config, app)
        .with_control_plane_config(ControlPlaneConfig::default())
        .with_control_extension(move |runtime, name, params| {
            let (app_ref, state_ref) = runtime.application_and_state_mut();
            if name == "app.control.inspect" {
                let summary = app_ref.inspect_summary(state_ref);
                return serde_json::to_value(summary).map_err(|err| err.to_string());
            }
            let summary = app_ref
                .execute_control(state_ref, name, &params)
                .map_err(|err| err.to_string())?;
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

    match run_windowed_with_options(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("运行桌面窗口失败：{err}");
            ExitCode::FAILURE
        }
    }
}
