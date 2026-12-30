use std::io::{BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde_json::{Value, json};

use crate::error::{JSONRPC_INVALID_REQUEST, JSONRPC_PARSE_ERROR, RpcError};
use crate::protocol::{JsonRpcId, JsonRpcResponse};

use super::TransportHardeningError;
use super::bounded_reader::{BoundedLineReader, DEFAULT_FRAME_LIMIT_BYTES, ReadFrameOutcome};
use super::deadline::{ERR_REQUEST_CANCELLED, ERR_REQUEST_TIMEOUT, RequestDeadlineGuard};
use super::json_depth::{JsonDepthScanner, JsonScanConfig};

#[derive(Debug, Clone, Copy)]
pub struct HardenedLoopConfig {
    pub frame_limit_bytes: usize,
    pub json_scan: JsonScanConfig,
    pub request_timeout: Duration,
}

impl Default for HardenedLoopConfig {
    fn default() -> Self {
        Self {
            frame_limit_bytes: DEFAULT_FRAME_LIMIT_BYTES,
            json_scan: JsonScanConfig::default(),
            request_timeout: Duration::from_secs(30),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HardenedLoopStats {
    pub processed_frames: usize,
    pub rejected_frames: usize,
}

fn error_response(code: i64, machine_code: &str, message: String) -> JsonRpcResponse {
    let template = crate::schema_diagnostics::lookup_repair_template(machine_code);
    let mut data = serde_json::Map::new();
    data.insert("code".to_string(), json!(machine_code));
    data.insert("retryable".to_string(), json!(template.retryable));
    data.insert("remediation_zh".to_string(), json!(template.remediation_zh));
    if let Some(suggested_tool) = template.suggested_tool {
        data.insert("suggested_tool".to_string(), json!(suggested_tool));
    }
    JsonRpcResponse::err(
        JsonRpcId::Null,
        RpcError::new(code, message, Some(Value::Object(data))),
    )
}

fn write_response_line<W: Write>(
    writer: &mut W,
    response: &JsonRpcResponse,
) -> Result<(), TransportHardeningError> {
    let encoded =
        serde_json::to_string(response).map_err(|err| std::io::Error::other(err.to_string()))?;
    writer.write_all(encoded.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

pub fn run_hardened_stdio_loop<R, W, F>(
    reader: R,
    mut writer: W,
    config: HardenedLoopConfig,
    cancel_flag: Arc<AtomicBool>,
    mut handler: F,
) -> Result<HardenedLoopStats, TransportHardeningError>
where
    R: BufRead,
    W: Write,
    F: FnMut(
        Value,
        &RequestDeadlineGuard,
    ) -> Result<Option<JsonRpcResponse>, TransportHardeningError>,
{
    let mut bounded = BoundedLineReader::new(reader, config.frame_limit_bytes)?;
    let scanner = JsonDepthScanner::new(config.json_scan);
    let mut stats = HardenedLoopStats::default();

    loop {
        let frame = match bounded.read_frame() {
            Ok(ReadFrameOutcome::Eof) => break,
            Ok(ReadFrameOutcome::Frame(line)) => line,
            Err(TransportHardeningError::FrameTooLarge { limit_bytes }) => {
                stats.rejected_frames += 1;
                let resp = error_response(
                    JSONRPC_INVALID_REQUEST,
                    "frame_too_large",
                    format!("frame exceeds {limit_bytes} byte limit"),
                );
                write_response_line(&mut writer, &resp)?;
                continue;
            }
            Err(TransportHardeningError::InvalidUtf8(msg)) => {
                stats.rejected_frames += 1;
                let resp = error_response(JSONRPC_PARSE_ERROR, "invalid_utf8", msg);
                write_response_line(&mut writer, &resp)?;
                continue;
            }
            Err(err) => return Err(err),
        };

        if frame.trim().is_empty() {
            continue;
        }

        if let Err(scan_err) = scanner.scan(&frame) {
            stats.rejected_frames += 1;
            let machine_code = match &scan_err {
                TransportHardeningError::MaxDepthExceeded { .. } => "json_max_depth_exceeded",
                TransportHardeningError::StringTooLong { .. } => "json_string_too_long",
                TransportHardeningError::CollectionTooLarge { .. } => "json_collection_too_large",
                _ => "parse_error",
            };
            let resp = error_response(JSONRPC_PARSE_ERROR, machine_code, scan_err.to_string());
            write_response_line(&mut writer, &resp)?;
            continue;
        }

        let value: Value = match serde_json::from_str(&frame) {
            Ok(v) => v,
            Err(err) => {
                stats.rejected_frames += 1;
                let resp = error_response(JSONRPC_PARSE_ERROR, "parse_error", err.to_string());
                write_response_line(&mut writer, &resp)?;
                continue;
            }
        };

        let guard = RequestDeadlineGuard::with_shared_cancel(
            config.request_timeout,
            Arc::clone(&cancel_flag),
        );
        match handler(value, &guard) {
            Ok(Some(resp)) => {
                stats.processed_frames += 1;
                write_response_line(&mut writer, &resp)?;
            }
            Ok(None) => {
                stats.processed_frames += 1;
            }
            Err(TransportHardeningError::RequestTimeout { timeout_ms }) => {
                stats.rejected_frames += 1;
                let resp = error_response(
                    ERR_REQUEST_TIMEOUT,
                    "request_timeout",
                    format!("request timed out after {timeout_ms}ms"),
                );
                write_response_line(&mut writer, &resp)?;
            }
            Err(TransportHardeningError::RequestCancelled) => {
                stats.rejected_frames += 1;
                let resp = error_response(
                    ERR_REQUEST_CANCELLED,
                    "request_cancelled",
                    "request was cancelled".to_string(),
                );
                write_response_line(&mut writer, &resp)?;
            }
            Err(err) => return Err(err),
        }
    }

    Ok(stats)
}
