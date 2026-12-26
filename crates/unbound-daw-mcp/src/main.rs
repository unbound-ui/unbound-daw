use std::io;
use std::process::ExitCode;

use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::build_demo_project;
use unbound_daw_mcp::{McpError, McpSessionHost, run_stdio_loop};

fn build_host(use_demo: bool) -> Result<McpSessionHost, McpError> {
    let history = HistoryConfig::new(64)?;
    let project = if use_demo {
        (*build_demo_project()?).clone()
    } else {
        let bpm = BpmMilli::new(120_000)?;
        let time_sig = TimeSignature::new(4, BeatUnit::Quarter)?;
        let timebase = Timebase::new(bpm, time_sig);
        Project::new(NonEmptyString::new("Untitled MCP Project")?, timebase)
    };
    McpSessionHost::from_project(project, history)
}

fn main() -> ExitCode {
    let use_demo = std::env::args().any(|arg| arg == "--demo");
    let mut host = match build_host(use_demo) {
        Ok(host) => host,
        Err(err) => {
            eprintln!("unbound-daw-mcp init failed: {err}");
            return ExitCode::FAILURE;
        }
    };
    let stdin = io::stdin();
    let stdout = io::stdout();
    if let Err(err) = run_stdio_loop(&mut host, stdin.lock(), stdout.lock()) {
        eprintln!("unbound-daw-mcp stdio error: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
