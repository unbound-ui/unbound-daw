use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::persistence::{load_file, save_atomic};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_daw_mcp::{McpError, McpSessionHost, run_stdio_loop};

struct CliOptions {
    use_demo: bool,
    project_path: Option<PathBuf>,
}

fn parse_cli_args<I: IntoIterator<Item = String>>(args: I) -> Result<CliOptions, String> {
    let mut use_demo = false;
    let mut project_path: Option<PathBuf> = None;
    let mut iter = args.into_iter().skip(1);

    while let Some(arg) = iter.next() {
        if arg == "--demo" {
            use_demo = true;
        } else if arg == "--project" {
            let value = iter
                .next()
                .ok_or_else(|| "--project requires a file path argument".to_string())?;
            if value.is_empty() {
                return Err("--project path must not be empty".to_string());
            }
            project_path = Some(PathBuf::from(value));
        } else if let Some(rest) = arg.strip_prefix("--project=") {
            if rest.is_empty() {
                return Err("--project path must not be empty".to_string());
            }
            project_path = Some(PathBuf::from(rest));
        } else {
            return Err(format!("unrecognized argument: {arg}"));
        }
    }

    if use_demo && project_path.is_some() {
        return Err("cannot specify both --demo and --project".to_string());
    }

    Ok(CliOptions {
        use_demo,
        project_path,
    })
}

fn build_host(options: &CliOptions) -> Result<McpSessionHost, McpError> {
    let history = HistoryConfig::new(64)?;
    let project = if let Some(path) = &options.project_path {
        let registry = DspNodeRegistry::new();
        load_file(path, &registry)?.project
    } else if options.use_demo {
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
    let options = match parse_cli_args(std::env::args()) {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("unbound-daw-mcp argument error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let mut host = match build_host(&options) {
        Ok(host) => host,
        Err(err) => {
            eprintln!("unbound-daw-mcp init failed: {err}");
            return ExitCode::FAILURE;
        }
    };

    let initial_revision = host.bus().revision();
    let stdin = io::stdin();
    let stdout = io::stdout();
    if let Err(err) = run_stdio_loop(&mut host, stdin.lock(), stdout.lock()) {
        eprintln!("unbound-daw-mcp stdio error: {err}");
        return ExitCode::FAILURE;
    }

    if let Some(path) = &options.project_path
        && host.bus().revision() != initial_revision
        && let Err(err) = save_atomic(path, &host.bus().snapshot())
    {
        eprintln!("unbound-daw-mcp save failed: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
