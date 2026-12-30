use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use unbound_mcp::{McpDispatcher, run_stdio_with_dispatcher};

use crate::error::McpError;
use crate::protocol::{JsonRpcId, JsonRpcRequest, JsonRpcResponse};
use crate::service::McpSessionHost;
use crate::transport_hardening::{HardenedLoopConfig, HardenedLoopStats, run_hardened_stdio_loop};

pub fn run_stdio_loop<R: BufRead, W: Write>(
    host: &mut McpSessionHost,
    reader: R,
    writer: W,
) -> io::Result<usize> {
    let stats = run_stdio_loop_with_config(
        host,
        reader,
        writer,
        HardenedLoopConfig::default(),
        Arc::new(AtomicBool::new(false)),
    )?;
    Ok(stats.processed_frames)
}

pub fn run_stdio_loop_with_config<R: BufRead, W: Write>(
    host: &mut McpSessionHost,
    reader: R,
    writer: W,
    config: HardenedLoopConfig,
    cancel_flag: Arc<AtomicBool>,
) -> io::Result<HardenedLoopStats> {
    run_hardened_stdio_loop(reader, writer, config, cancel_flag, |req_value, guard| {
        guard.check()?;
        let response = match serde_json::from_value::<JsonRpcRequest>(req_value) {
            Ok(request) => host.handle_json_rpc_request(request),
            Err(err) => {
                let rpc_err = McpError::InvalidRequest(err.to_string()).to_rpc_error();
                Some(JsonRpcResponse::err(JsonRpcId::Null, rpc_err))
            }
        };
        guard.check()?;
        Ok(response)
    })
    .map_err(io::Error::other)
}

pub fn run_stdio_dispatcher<R: BufRead, W: Write>(
    dispatcher: &McpDispatcher,
    reader: R,
    writer: W,
) -> io::Result<()> {
    run_stdio_with_dispatcher(reader, writer, dispatcher).map_err(io::Error::other)
}
