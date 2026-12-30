use std::io::{BufReader, Cursor};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::protocol::{JsonRpcId, JsonRpcResponse};

use super::{
    BoundedLineReader, DEFAULT_FRAME_LIMIT_BYTES, ERR_REQUEST_CANCELLED, ERR_REQUEST_TIMEOUT,
    HardenedLoopConfig, JsonDepthScanner, JsonScanConfig, ReadFrameOutcome, RequestDeadlineGuard,
    TransportHardeningError, run_hardened_stdio_loop,
};

#[test]
fn bounded_reader_rejects_32mib_malicious_line_within_budget_and_recovers() {
    let mut payload = vec![b'a'; 32 * 1024 * 1024];
    payload.push(b'\n');
    payload.extend_from_slice(br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
    payload.push(b'\n');

    let mut reader = BoundedLineReader::with_default_limit(BufReader::new(Cursor::new(payload)));
    let started = Instant::now();
    let first = reader.read_frame();
    let elapsed = started.elapsed();

    assert!(matches!(
        first,
        Err(TransportHardeningError::FrameTooLarge {
            limit_bytes: DEFAULT_FRAME_LIMIT_BYTES
        })
    ));
    assert!(
        reader.buffer_capacity() <= DEFAULT_FRAME_LIMIT_BYTES + 8 * 1024,
        "buffer capacity {} exceeded bound",
        reader.buffer_capacity()
    );
    assert!(elapsed < Duration::from_secs(2));

    let second = reader.read_frame().unwrap();
    assert_eq!(
        second,
        ReadFrameOutcome::Frame(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#.to_string())
    );
    assert_eq!(reader.read_frame().unwrap(), ReadFrameOutcome::Eof);
}

#[test]
fn bounded_reader_strips_crlf_and_validates_limit_range() {
    let err = BoundedLineReader::new(BufReader::new(Cursor::new(Vec::<u8>::new())), 512);
    assert!(matches!(
        err,
        Err(TransportHardeningError::InvalidFrameLimit { .. })
    ));

    let data = b"{\"ok\":true}\r\n".to_vec();
    let mut reader = BoundedLineReader::new(BufReader::new(Cursor::new(data)), 4096).unwrap();
    assert_eq!(
        reader.read_frame().unwrap(),
        ReadFrameOutcome::Frame("{\"ok\":true}".to_string())
    );
}

#[test]
fn bounded_reader_rejects_invalid_utf8_and_recovers() {
    let mut data = vec![0xff, 0xfe, b'\n'];
    data.extend_from_slice(b"{\"recovered\":1}\n");
    let mut reader = BoundedLineReader::new(BufReader::new(Cursor::new(data)), 4096).unwrap();
    assert!(matches!(
        reader.read_frame(),
        Err(TransportHardeningError::InvalidUtf8(_))
    ));
    assert_eq!(
        reader.read_frame().unwrap(),
        ReadFrameOutcome::Frame("{\"recovered\":1}".to_string())
    );
}

#[test]
fn json_depth_scanner_rejects_10000_nested_arrays_without_stack_overflow() {
    let mut deep = String::with_capacity(20_000);
    for _ in 0..10_000 {
        deep.push('[');
    }
    for _ in 0..10_000 {
        deep.push(']');
    }
    let scanner = JsonDepthScanner::default();
    let started = Instant::now();
    let res = scanner.scan(&deep);
    assert!(matches!(
        res,
        Err(TransportHardeningError::MaxDepthExceeded { max_depth: 48 })
    ));
    assert!(started.elapsed() < Duration::from_millis(50));
}

#[test]
fn json_depth_scanner_rejects_10000_nested_objects_without_stack_overflow() {
    let mut deep = String::with_capacity(60_000);
    for _ in 0..10_000 {
        deep.push_str("{\"a\":");
    }
    deep.push('0');
    for _ in 0..10_000 {
        deep.push('}');
    }
    let scanner = JsonDepthScanner::default();
    let res = scanner.scan(&deep);
    assert!(matches!(
        res,
        Err(TransportHardeningError::MaxDepthExceeded { max_depth: 48 })
    ));
}

#[test]
fn json_depth_scanner_handles_escaped_quotes_and_brackets_in_strings() {
    let input = r#"{"msg":"[[[[{{{{ \"escaped\" \\\"still string\" }}}}]]]]","ok":true}"#;
    let scanner = JsonDepthScanner::default();
    let summary = scanner.scan(input).unwrap();
    assert_eq!(summary.max_observed_depth, 1);
    assert_eq!(summary.max_observed_collection_items, 2);
}

#[test]
fn json_depth_scanner_enforces_string_and_collection_limits() {
    let scanner = JsonDepthScanner::new(JsonScanConfig {
        max_depth: 8,
        max_string_bytes: 16,
        max_collection_items: 4,
    });

    let long_str = format!("{{\"k\":\"{}\"}}", "x".repeat(20));
    assert!(matches!(
        scanner.scan(&long_str),
        Err(TransportHardeningError::StringTooLong {
            max_string_bytes: 16
        })
    ));

    let large_arr = "[1,2,3,4,5]";
    assert!(matches!(
        scanner.scan(large_arr),
        Err(TransportHardeningError::CollectionTooLarge {
            max_collection_items: 4
        })
    ));
}

#[test]
fn json_depth_scanner_rejects_mismatched_and_unclosed_delimiters() {
    let scanner = JsonDepthScanner::default();
    assert!(matches!(
        scanner.scan("{]"),
        Err(TransportHardeningError::MalformedJson { .. })
    ));
    assert!(matches!(
        scanner.scan("{\"a\": [1, 2"),
        Err(TransportHardeningError::MalformedJson { .. })
    ));
    assert!(matches!(
        scanner.scan("{\"a\": \"unterminated"),
        Err(TransportHardeningError::MalformedJson { .. })
    ));
}

#[test]
fn json_depth_scanner_accepts_exact_boundary_depth_48() {
    let mut s = String::new();
    for _ in 0..48 {
        s.push('[');
    }
    for _ in 0..48 {
        s.push(']');
    }
    let summary = JsonDepthScanner::default().scan(&s).unwrap();
    assert_eq!(summary.max_observed_depth, 48);
}

#[test]
fn request_deadline_guard_triggers_timeout_synchronously() {
    let (guard, _handle) = RequestDeadlineGuard::new(Duration::from_millis(5));
    std::thread::sleep(Duration::from_millis(12));
    assert!(matches!(
        guard.check(),
        Err(TransportHardeningError::RequestTimeout { .. })
    ));
}

#[test]
fn request_deadline_guard_triggers_cancel_immediately() {
    let (guard, handle) = RequestDeadlineGuard::new(Duration::from_secs(60));
    assert!(guard.check().is_ok());
    handle.cancel();
    assert!(handle.is_cancelled());
    assert!(guard.is_cancelled());
    assert!(matches!(
        guard.check(),
        Err(TransportHardeningError::RequestCancelled)
    ));
}

#[test]
fn hardened_stdio_loop_handles_mixed_valid_and_malicious_frames() {
    let mut input = String::new();
    input.push_str(&"[".repeat(60));
    input.push_str(&"]".repeat(60));
    input.push('\n');
    input.push_str("not-json\n");
    input.push_str("{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n");

    let mut output = Vec::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let stats = run_hardened_stdio_loop(
        BufReader::new(Cursor::new(input.into_bytes())),
        &mut output,
        HardenedLoopConfig::default(),
        cancel,
        |val, guard| {
            guard.check()?;
            let id = val
                .get("id")
                .and_then(serde_json::Value::as_i64)
                .map(JsonRpcId::Number)
                .unwrap_or(JsonRpcId::Null);
            Ok(Some(JsonRpcResponse::ok(id, json!({"pong": true}))))
        },
    )
    .unwrap();

    assert_eq!(stats.rejected_frames, 2);
    assert_eq!(stats.processed_frames, 1);
    let out_str = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = out_str.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].contains("json_max_depth_exceeded"));
    assert!(lines[1].contains("parse_error"));
    assert!(lines[2].contains("\"pong\":true"));
}

#[test]
fn hardened_stdio_loop_reports_timeout_and_cancel_rpc_codes() {
    let input = b"{\"id\":1}\n{\"id\":2}\n".to_vec();
    let mut output = Vec::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut count = 0usize;
    let stats = run_hardened_stdio_loop(
        BufReader::new(Cursor::new(input)),
        &mut output,
        HardenedLoopConfig::default(),
        cancel,
        |_val, _guard| {
            count += 1;
            if count == 1 {
                Err(TransportHardeningError::RequestTimeout { timeout_ms: 50 })
            } else {
                Err(TransportHardeningError::RequestCancelled)
            }
        },
    )
    .unwrap();

    assert_eq!(stats.rejected_frames, 2);
    let out_str = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = out_str.lines().collect();
    let first: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
    let second: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(first["error"]["code"], ERR_REQUEST_TIMEOUT);
    assert_eq!(second["error"]["code"], ERR_REQUEST_CANCELLED);
}

#[test]
fn deterministic_seeded_malformed_frame_fuzz_1024_cases_never_panics() {
    let scanner = JsonDepthScanner::default();
    let alphabet = *b"{}[]\"\\:,a1 \t";
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    for case_idx in 0..1024usize {
        let len = (case_idx % 96) + 1;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let ch = alphabet[(state as usize) % alphabet.len()];
            bytes.push(ch);
        }
        let frame = String::from_utf8(bytes).unwrap();
        let _ = scanner.scan(&frame);
    }
}

#[test]
fn bounded_reader_handles_eof_without_trailing_newline() {
    let data = b"{\"final\":true}".to_vec();
    let mut reader = BoundedLineReader::new(BufReader::new(Cursor::new(data)), 4096).unwrap();
    assert_eq!(
        reader.read_frame().unwrap(),
        ReadFrameOutcome::Frame("{\"final\":true}".to_string())
    );
    assert_eq!(reader.read_frame().unwrap(), ReadFrameOutcome::Eof);
}
