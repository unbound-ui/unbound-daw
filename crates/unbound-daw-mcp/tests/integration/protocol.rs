use std::io::Cursor;

use serde_json::{Value, json};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_mcp::{
    ERR_ENTITY_OR_ID, JSONRPC_INVALID_PARAMS, JSONRPC_INVALID_REQUEST, JSONRPC_METHOD_NOT_FOUND,
    JSONRPC_PARSE_ERROR, MCP_PROTOCOL_VERSION, McpSessionHost, SERVER_NAME,
    all_resource_descriptors, all_tool_descriptors, run_stdio_loop,
};

fn empty_host() -> McpSessionHost {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("Protocol Test").unwrap(), timebase);
    McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap()
}

#[test]
fn initialize_ping_list_tools_and_resources_roundtrip() {
    let mut host = empty_host();
    let input = [
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "clientInfo": { "name": "test-client", "version": "1.0" }
            }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "ping"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": "list-tools",
            "method": "tools/list"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": "list-res",
            "method": "resources/list"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "resources/read",
            "params": { "uri": "daw://dsp/registry" }
        })
        .to_string(),
    ]
    .join("\n")
        + "\n";

    let mut output = Vec::new();
    let processed = run_stdio_loop(&mut host, Cursor::new(input.as_bytes()), &mut output).unwrap();
    assert_eq!(processed, 6);
    assert!(host.is_initialized());

    let lines: Vec<&str> = std::str::from_utf8(&output).unwrap().lines().collect();
    assert_eq!(lines.len(), 5);

    let init_resp: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(init_resp["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
    assert_eq!(init_resp["result"]["serverInfo"]["name"], SERVER_NAME);

    let ping_resp: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(ping_resp["id"], 2);
    assert!(ping_resp["error"].is_null());

    let tools_resp: Value = serde_json::from_str(lines[2]).unwrap();
    let tools = tools_resp["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), all_tool_descriptors().len());
    assert!(tools.len() >= 28);

    let res_resp: Value = serde_json::from_str(lines[3]).unwrap();
    let resources = res_resp["result"]["resources"].as_array().unwrap();
    assert_eq!(resources.len(), all_resource_descriptors().len());
    assert_eq!(resources.len(), 7);

    let read_resp: Value = serde_json::from_str(lines[4]).unwrap();
    let text = read_resp["result"]["contents"][0]["text"].as_str().unwrap();
    let parsed_registry: Value = serde_json::from_str(text).unwrap();
    assert!(parsed_registry["node_count"].as_u64().unwrap() >= 6);
}

#[test]
fn malformed_json_unknown_fields_and_errors_are_deterministic() {
    let mut host = empty_host();
    let input = [
        "{not valid json".to_string(),
        json!({
            "jsonrpc": "1.0",
            "id": 10,
            "method": "ping"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "unknown/method"
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "daw_get_track_detail",
                "arguments": {
                    "track_id": 1,
                    "unexpected_extra_field": true
                }
            }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "resources/read",
            "params": { "uri": "daw://does/not/exist" }
        })
        .to_string(),
    ]
    .join("\n")
        + "\n";

    let mut output = Vec::new();
    let processed = run_stdio_loop(&mut host, Cursor::new(input.as_bytes()), &mut output).unwrap();
    assert_eq!(processed, 5);

    let lines: Vec<&str> = std::str::from_utf8(&output).unwrap().lines().collect();
    assert_eq!(lines.len(), 5);

    let parse_err: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(parse_err["error"]["code"], JSONRPC_PARSE_ERROR);
    assert_eq!(parse_err["error"]["data"]["code"], "parse_error");

    let ver_err: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(ver_err["error"]["code"], JSONRPC_INVALID_REQUEST);

    let method_err: Value = serde_json::from_str(lines[2]).unwrap();
    assert_eq!(method_err["error"]["code"], JSONRPC_METHOD_NOT_FOUND);

    let unknown_field_err: Value = serde_json::from_str(lines[3]).unwrap();
    assert_eq!(unknown_field_err["error"]["code"], JSONRPC_INVALID_PARAMS);
    assert_eq!(unknown_field_err["error"]["data"]["code"], "invalid_params");

    let missing_res_err: Value = serde_json::from_str(lines[4]).unwrap();
    assert_eq!(missing_res_err["error"]["code"], ERR_ENTITY_OR_ID);
    assert_eq!(
        missing_res_err["error"]["data"]["code"],
        "resource_not_found"
    );

    assert_eq!(host.bus().revision().get(), 0);
}
