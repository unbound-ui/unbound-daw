use serde::{Deserialize, Serialize};
use serde_json::Value;
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::RenderSeed;

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::telemetry_gate::{AcousticGatePolicy, DEFAULT_MAX_RENDER_DURATION_SECS};
use crate::tools::parse_args;

pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderTarget {
    #[default]
    Current,
    PreviewA,
    PreviewB,
}

impl RenderTarget {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::PreviewA => "preview_a",
            Self::PreviewB => "preview_b",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderTelemetryArgs {
    #[serde(default)]
    target: RenderTarget,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    start_tick: u64,
    end_tick: u64,
    #[serde(default)]
    max_duration_secs: Option<f64>,
    #[serde(default)]
    policy: AcousticGatePolicy,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComparePreviewAcousticsArgs {
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    seed: u64,
    start_tick: u64,
    end_tick: u64,
    #[serde(default)]
    max_duration_secs: Option<f64>,
    #[serde(default)]
    policy: AcousticGatePolicy,
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn parse_render_params(
    sample_rate_hz: u32,
    start_tick: u64,
    end_tick: u64,
    max_duration_secs: Option<f64>,
    policy: &AcousticGatePolicy,
) -> Result<(SampleRate, TickRange, f64), McpError> {
    policy.validate()?;
    let sample_rate = SampleRate::new(sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let tick_range = TickRange::new(Tick::new(start_tick), Tick::new(end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;
    let max_secs = max_duration_secs.unwrap_or(DEFAULT_MAX_RENDER_DURATION_SECS);
    if !max_secs.is_finite() || max_secs <= 0.0 {
        return Err(McpError::TelemetryInvalid(
            "max_duration_secs must be finite and greater than zero".to_string(),
        ));
    }
    Ok((sample_rate, tick_range, max_secs))
}

pub fn render_telemetry(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: RenderTelemetryArgs = parse_args(arguments)?;
    let (sample_rate, tick_range, max_secs) = parse_render_params(
        args.sample_rate_hz,
        args.start_tick,
        args.end_tick,
        args.max_duration_secs,
        &args.policy,
    )?;
    let outcome = host.render_telemetry(
        args.target,
        sample_rate,
        RenderSeed::new(args.seed),
        tick_range,
        max_secs,
        &args.policy,
    )?;
    serde_json::to_value(outcome).map_err(McpError::Serde)
}

pub fn compare_preview_acoustics(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ComparePreviewAcousticsArgs = parse_args(arguments)?;
    let (sample_rate, tick_range, max_secs) = parse_render_params(
        args.sample_rate_hz,
        args.start_tick,
        args.end_tick,
        args.max_duration_secs,
        &args.policy,
    )?;
    let comparison = host.compare_preview_acoustics(
        sample_rate,
        RenderSeed::new(args.seed),
        tick_range,
        max_secs,
        &args.policy,
    )?;
    serde_json::to_value(comparison).map_err(McpError::Serde)
}
