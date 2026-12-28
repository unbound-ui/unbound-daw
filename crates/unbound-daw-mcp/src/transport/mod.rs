use std::io::{self, BufRead, Write};

use unbound_mcp::{McpDispatcher, run_stdio_bridge, run_stdio_with_dispatcher};

use crate::protocol::JsonRpcRequest;
use crate::service::McpSessionHost;

pub fn run_stdio_loop<R: BufRead, W: Write>(
    host: &mut McpSessionHost,
    reader: R,
    writer: W,
) -> io::Result<usize> {
    let mut processed = 0usize;
    run_stdio_bridge(reader, writer, |req_value| {
        processed += 1;
        let response = match serde_json::from_value::<JsonRpcRequest>(req_value) {
            Ok(request) => host.handle_json_rpc_request(request),
            Err(err) => {
                let rpc_err =
                    crate::error::McpError::InvalidRequest(err.to_string()).to_rpc_error();
                Some(crate::protocol::JsonRpcResponse::err(
                    crate::protocol::JsonRpcId::Null,
                    rpc_err,
                ))
            }
        };
        match response {
            Some(resp) => serde_json::to_value(resp)
                .map(Some)
                .map_err(|err| err.to_string()),
            None => Ok(None),
        }
    })
    .map_err(io::Error::other)?;
    Ok(processed)
}

pub fn run_stdio_dispatcher<R: BufRead, W: Write>(
    dispatcher: &McpDispatcher,
    reader: R,
    writer: W,
) -> io::Result<()> {
    run_stdio_with_dispatcher(reader, writer, dispatcher).map_err(io::Error::other)
}
