use std::io::{self, BufRead, Write};

use crate::protocol::encode_response_line;
use crate::service::McpSessionHost;

pub fn run_stdio_loop<R: BufRead, W: Write>(
    host: &mut McpSessionHost,
    mut reader: R,
    mut writer: W,
) -> io::Result<usize> {
    let mut processed = 0usize;
    let mut line = String::new();

    loop {
        line.clear();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        processed += 1;
        if let Some(response) = host.handle_json_rpc_line(trimmed) {
            let encoded = encode_response_line(&response)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
            writer.write_all(encoded.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }

    Ok(processed)
}
