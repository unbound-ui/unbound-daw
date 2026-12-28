use triple_buffer::{Input, Output, triple_buffer};
use unbound_daw_dsp::SILENCE_DBFS;

use crate::rt_budget::budget::{OverloadLevel, RtBudgetError, StreamBufferConfig};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealtimePerfSnapshot {
    pub sample_rate: u32,
    pub buffer_frames: u32,
    pub cpu_load_pct: f32,
    pub window_cpu_load_pct: f32,
    pub callback_p50_us: f64,
    pub callback_p95_us: f64,
    pub callback_p99_us: f64,
    pub callback_max_us: f64,
    pub budget_us: f64,
    pub active_voices: u32,
    pub xrun_count: u64,
    pub consecutive_xruns: u32,
    pub callback_count: u64,
    pub true_peak_dbtp: f32,
    pub overload_level: OverloadLevel,
    pub sequence: u64,
}

impl RealtimePerfSnapshot {
    pub fn initial(config: StreamBufferConfig) -> Self {
        Self {
            sample_rate: config.sample_rate_hz(),
            buffer_frames: config.buffer_frames(),
            cpu_load_pct: 0.0,
            window_cpu_load_pct: 0.0,
            callback_p50_us: 0.0,
            callback_p95_us: 0.0,
            callback_p99_us: 0.0,
            callback_max_us: 0.0,
            budget_us: config.budget_us(),
            active_voices: 0,
            xrun_count: 0,
            consecutive_xruns: 0,
            callback_count: 0,
            true_peak_dbtp: SILENCE_DBFS as f32,
            overload_level: OverloadLevel::Healthy,
            sequence: 0,
        }
    }

    pub fn to_json(&self) -> String {
        format!(
            concat!(
                "{{\"sample_rate\":{},\"buffer_frames\":{},\"cpu_load_pct\":{},",
                "\"window_cpu_load_pct\":{},\"callback_p50_us\":{},\"callback_p95_us\":{},",
                "\"callback_p99_us\":{},\"callback_max_us\":{},\"budget_us\":{},",
                "\"active_voices\":{},\"xrun_count\":{},\"consecutive_xruns\":{},",
                "\"callback_count\":{},\"true_peak_dbtp\":{},\"overload_level\":\"{}\",",
                "\"sequence\":{}}}"
            ),
            self.sample_rate,
            self.buffer_frames,
            finite_f32(self.cpu_load_pct),
            finite_f32(self.window_cpu_load_pct),
            finite_f64(self.callback_p50_us),
            finite_f64(self.callback_p95_us),
            finite_f64(self.callback_p99_us),
            finite_f64(self.callback_max_us),
            finite_f64(self.budget_us),
            self.active_voices,
            self.xrun_count,
            self.consecutive_xruns,
            self.callback_count,
            finite_f32(self.true_peak_dbtp),
            self.overload_level.as_str(),
            self.sequence,
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, RtBudgetError> {
        let trimmed = raw.trim();
        let inner = trimmed
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .ok_or_else(|| {
                RtBudgetError::SnapshotDeserialization("expected JSON object".to_owned())
            })?;

        let mut sample_rate = None;
        let mut buffer_frames = None;
        let mut cpu_load_pct = None;
        let mut window_cpu_load_pct = None;
        let mut callback_p50_us = None;
        let mut callback_p95_us = None;
        let mut callback_p99_us = None;
        let mut callback_max_us = None;
        let mut budget_us = None;
        let mut active_voices = None;
        let mut xrun_count = None;
        let mut consecutive_xruns = None;
        let mut callback_count = None;
        let mut true_peak_dbtp = None;
        let mut overload_level = None;
        let mut sequence = None;

        for pair in inner.split(',') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            let (raw_key, raw_val) = pair.split_once(':').ok_or_else(|| {
                RtBudgetError::SnapshotDeserialization(format!("malformed field '{pair}'"))
            })?;
            let key = unquote_json_string(raw_key.trim())?;
            let val = raw_val.trim();
            match key {
                "sample_rate" => sample_rate = Some(parse_u32(key, val)?),
                "buffer_frames" => buffer_frames = Some(parse_u32(key, val)?),
                "cpu_load_pct" => cpu_load_pct = Some(parse_f32(key, val)?),
                "window_cpu_load_pct" => window_cpu_load_pct = Some(parse_f32(key, val)?),
                "callback_p50_us" => callback_p50_us = Some(parse_f64(key, val)?),
                "callback_p95_us" => callback_p95_us = Some(parse_f64(key, val)?),
                "callback_p99_us" => callback_p99_us = Some(parse_f64(key, val)?),
                "callback_max_us" => callback_max_us = Some(parse_f64(key, val)?),
                "budget_us" => budget_us = Some(parse_f64(key, val)?),
                "active_voices" => active_voices = Some(parse_u32(key, val)?),
                "xrun_count" => xrun_count = Some(parse_u64(key, val)?),
                "consecutive_xruns" => consecutive_xruns = Some(parse_u32(key, val)?),
                "callback_count" => callback_count = Some(parse_u64(key, val)?),
                "true_peak_dbtp" => true_peak_dbtp = Some(parse_f32(key, val)?),
                "overload_level" => {
                    overload_level = Some(OverloadLevel::parse_str(unquote_json_string(val)?)?);
                }
                "sequence" => sequence = Some(parse_u64(key, val)?),
                other => {
                    return Err(RtBudgetError::SnapshotDeserialization(format!(
                        "unexpected field '{other}'"
                    )));
                }
            }
        }

        Ok(Self {
            sample_rate: require_field("sample_rate", sample_rate)?,
            buffer_frames: require_field("buffer_frames", buffer_frames)?,
            cpu_load_pct: require_field("cpu_load_pct", cpu_load_pct)?,
            window_cpu_load_pct: require_field("window_cpu_load_pct", window_cpu_load_pct)?,
            callback_p50_us: require_field("callback_p50_us", callback_p50_us)?,
            callback_p95_us: require_field("callback_p95_us", callback_p95_us)?,
            callback_p99_us: require_field("callback_p99_us", callback_p99_us)?,
            callback_max_us: require_field("callback_max_us", callback_max_us)?,
            budget_us: require_field("budget_us", budget_us)?,
            active_voices: require_field("active_voices", active_voices)?,
            xrun_count: require_field("xrun_count", xrun_count)?,
            consecutive_xruns: require_field("consecutive_xruns", consecutive_xruns)?,
            callback_count: require_field("callback_count", callback_count)?,
            true_peak_dbtp: require_field("true_peak_dbtp", true_peak_dbtp)?,
            overload_level: require_field("overload_level", overload_level)?,
            sequence: require_field("sequence", sequence)?,
        })
    }
}

pub struct TelemetryPublisher {
    input: Input<RealtimePerfSnapshot>,
    decimation: u32,
    callbacks_since_publish: u32,
    published_count: u64,
    sequence: u64,
}

impl TelemetryPublisher {
    pub fn publish_if_due(
        &mut self,
        mut snapshot: RealtimePerfSnapshot,
        force_immediate: bool,
    ) -> bool {
        self.callbacks_since_publish = self.callbacks_since_publish.saturating_add(1);
        if force_immediate || self.callbacks_since_publish >= self.decimation {
            self.callbacks_since_publish = 0;
            self.sequence = self.sequence.saturating_add(1);
            snapshot.sequence = self.sequence;
            self.input.write(snapshot);
            self.published_count = self.published_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn publish_immediate(&mut self, mut snapshot: RealtimePerfSnapshot) {
        self.callbacks_since_publish = 0;
        self.sequence = self.sequence.saturating_add(1);
        snapshot.sequence = self.sequence;
        self.input.write(snapshot);
        self.published_count = self.published_count.saturating_add(1);
    }

    pub const fn published_count(&self) -> u64 {
        self.published_count
    }

    pub const fn next_sequence(&self) -> u64 {
        self.sequence.saturating_add(1)
    }

    pub const fn decimation(&self) -> u32 {
        self.decimation
    }
}

pub struct TelemetrySubscriber {
    output: Output<RealtimePerfSnapshot>,
}

impl TelemetrySubscriber {
    pub fn latest(&mut self) -> RealtimePerfSnapshot {
        *self.output.read()
    }

    pub fn updated(&self) -> bool {
        self.output.updated()
    }
}

pub fn create_telemetry_channel(
    initial: RealtimePerfSnapshot,
    decimation: u32,
) -> Result<(TelemetryPublisher, TelemetrySubscriber), RtBudgetError> {
    if decimation == 0 {
        return Err(RtBudgetError::InvalidTelemetryDecimation(decimation));
    }
    let (input, output) = triple_buffer(&initial);
    Ok((
        TelemetryPublisher {
            input,
            decimation,
            callbacks_since_publish: 0,
            published_count: 0,
            sequence: initial.sequence,
        },
        TelemetrySubscriber { output },
    ))
}

fn finite_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn finite_f64(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn unquote_json_string(value: &str) -> Result<&str, RtBudgetError> {
    value
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| {
            RtBudgetError::SnapshotDeserialization(format!("expected quoted string, got '{value}'"))
        })
}

fn parse_u32(field: &str, value: &str) -> Result<u32, RtBudgetError> {
    value.parse::<u32>().map_err(|_| {
        RtBudgetError::SnapshotDeserialization(format!("invalid u32 for '{field}': '{value}'"))
    })
}

fn parse_u64(field: &str, value: &str) -> Result<u64, RtBudgetError> {
    value.parse::<u64>().map_err(|_| {
        RtBudgetError::SnapshotDeserialization(format!("invalid u64 for '{field}': '{value}'"))
    })
}

fn parse_f32(field: &str, value: &str) -> Result<f32, RtBudgetError> {
    let parsed = value.parse::<f32>().map_err(|_| {
        RtBudgetError::SnapshotDeserialization(format!("invalid f32 for '{field}': '{value}'"))
    })?;
    if !parsed.is_finite() {
        return Err(RtBudgetError::SnapshotDeserialization(format!(
            "non-finite f32 for '{field}'"
        )));
    }
    Ok(parsed)
}

fn parse_f64(field: &str, value: &str) -> Result<f64, RtBudgetError> {
    let parsed = value.parse::<f64>().map_err(|_| {
        RtBudgetError::SnapshotDeserialization(format!("invalid f64 for '{field}': '{value}'"))
    })?;
    if !parsed.is_finite() {
        return Err(RtBudgetError::SnapshotDeserialization(format!(
            "non-finite f64 for '{field}'"
        )));
    }
    Ok(parsed)
}

fn require_field<T>(field: &str, value: Option<T>) -> Result<T, RtBudgetError> {
    value.ok_or_else(|| {
        RtBudgetError::SnapshotDeserialization(format!("missing required field '{field}'"))
    })
}
