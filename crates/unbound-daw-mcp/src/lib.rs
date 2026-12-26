use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::bus::BusError;
use unbound_daw_dsp::DspError;

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const SERVER_NAME: &str = "unbound-daw-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
    pub protocol_version: String,
}

impl ServerInfo {
    pub fn current() -> Self {
        Self {
            name: SERVER_NAME.to_string(),
            version: SERVER_VERSION.to_string(),
            protocol_version: MCP_PROTOCOL_VERSION.to_string(),
        }
    }
}

#[derive(Debug, Error)]
pub enum McpError {
    #[error("invalid request parameters: {0}")]
    InvalidParams(String),
    #[error("bus error: {0}")]
    Bus(#[from] BusError),
    #[error("dsp error: {0}")]
    Dsp(#[from] DspError),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}
