use serde_json::{Map, Value};

use crate::persistence::SCHEMA_VERSION_V1;

use super::types::{
    DiagnosticFinding, DiagnosticLevel, DiagnosticSeverity, FaultCode, ProjectDoctorError,
    RepairAction,
};

pub(crate) const SENTINEL_NAN: &str = "__UD_NON_FINITE_NAN__";
pub(crate) const SENTINEL_POS_INF: &str = "__UD_NON_FINITE_POS_INF__";
pub(crate) const SENTINEL_NEG_INF: &str = "__UD_NON_FINITE_NEG_INF__";

pub(crate) struct L1Outcome {
    pub value: Value,
    pub findings: Vec<DiagnosticFinding>,
}

pub(crate) fn repair_l1_bytes(bytes: &[u8]) -> Result<L1Outcome, ProjectDoctorError> {
    let mut findings = Vec::new();
    let mut slice = bytes;

    if slice.starts_with(&[0xEF, 0xBB, 0xBF]) {
        slice = &slice[3..];
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::Utf8BomPresent,
            json_path: "$".to_string(),
            original_value: Some("0xEF 0xBB 0xBF".to_string()),
            repaired_value: Some("stripped".to_string()),
            action: RepairAction::StrippedBom,
            message: "stripped leading UTF-8 BOM".to_string(),
        });
    }

    let trimmed_nul_len = slice.iter().rposition(|&b| b != 0).map_or(0, |idx| idx + 1);
    let had_trailing_nul = trimmed_nul_len < slice.len();
    if had_trailing_nul {
        let nul_count = slice.len() - trimmed_nul_len;
        slice = &slice[..trimmed_nul_len];
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::TrailingGarbageBytes,
            json_path: "$".to_string(),
            original_value: Some(format!("{nul_count} trailing NUL byte(s)")),
            repaired_value: Some("trimmed".to_string()),
            action: RepairAction::TrimmedTrailingBytes,
            message: "trimmed trailing NUL bytes".to_string(),
        });
    }

    let raw_text = String::from_utf8_lossy(slice);
    let (sanitized_text, non_finite_count) = replace_bare_non_finite_tokens(&raw_text);
    if non_finite_count > 0 {
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::NonFiniteJsonToken,
            json_path: "$".to_string(),
            original_value: Some(format!("{non_finite_count} non-finite token(s)")),
            repaired_value: Some("tokenized for L3 clamping".to_string()),
            action: RepairAction::Clamped,
            message: "detected non-standard NaN/Infinity tokens in raw JSON".to_string(),
        });
    }

    let mut root_value = parse_or_salvage_json(&sanitized_text, &mut findings)?;
    normalize_envelope(&mut root_value, &mut findings)?;

    Ok(L1Outcome {
        value: root_value,
        findings,
    })
}

fn replace_bare_non_finite_tokens(input: &str) -> (String, usize) {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut replaced = 0usize;

    while i < bytes.len() {
        let ch = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if ch == b'"' {
                in_string = false;
            }
            if let Some(c) = input[i..].chars().next() {
                out.push(c);
                i += c.len_utf8();
            } else {
                break;
            }
            continue;
        }

        if ch == b'"' {
            in_string = true;
            out.push('"');
            i += 1;
            continue;
        }

        let rest = &input[i..];
        let prev_is_ident = i > 0 && is_token_char(bytes[i - 1]);
        if !prev_is_ident {
            if let Some(after) = rest.strip_prefix("-Infinity")
                && !after.as_bytes().first().copied().is_some_and(is_token_char)
            {
                out.push('"');
                out.push_str(SENTINEL_NEG_INF);
                out.push('"');
                i += "-Infinity".len();
                replaced += 1;
                continue;
            }
            if let Some(after) = rest.strip_prefix("+Infinity")
                && !after.as_bytes().first().copied().is_some_and(is_token_char)
            {
                out.push('"');
                out.push_str(SENTINEL_POS_INF);
                out.push('"');
                i += "+Infinity".len();
                replaced += 1;
                continue;
            }
            if let Some(after) = rest.strip_prefix("Infinity")
                && !after.as_bytes().first().copied().is_some_and(is_token_char)
            {
                out.push('"');
                out.push_str(SENTINEL_POS_INF);
                out.push('"');
                i += "Infinity".len();
                replaced += 1;
                continue;
            }
            if let Some(after) = rest.strip_prefix("NaN")
                && !after.as_bytes().first().copied().is_some_and(is_token_char)
            {
                out.push('"');
                out.push_str(SENTINEL_NAN);
                out.push('"');
                i += "NaN".len();
                replaced += 1;
                continue;
            }
        }

        if let Some(c) = rest.chars().next() {
            out.push(c);
            i += c.len_utf8();
        } else {
            break;
        }
    }

    (out, replaced)
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn parse_or_salvage_json(
    input: &str,
    findings: &mut Vec<DiagnosticFinding>,
) -> Result<Value, ProjectDoctorError> {
    if let Ok(val) = serde_json::from_str::<Value>(input) {
        return Ok(val);
    }

    let trimmed = input.trim_start();
    let Some(first_brace) = trimmed.find('{') else {
        return Err(ProjectDoctorError::UnrecoverableJson {
            reason: "no JSON object root found".to_string(),
        });
    };

    let candidate = &trimmed[first_brace..];
    if let Some(root_end) = find_balanced_root_object_end(candidate) {
        let prefix = &candidate[..=root_end];
        let trailing = &candidate[root_end + 1..];
        if let Ok(val) = serde_json::from_str::<Value>(prefix) {
            let trimmed_trailing = trailing.trim();
            if !trimmed_trailing.is_empty() || first_brace > 0 {
                findings.push(DiagnosticFinding {
                    level: DiagnosticLevel::L1EncodingContainer,
                    severity: DiagnosticSeverity::Warning,
                    code: FaultCode::TrailingGarbageBytes,
                    json_path: "$".to_string(),
                    original_value: Some(format!("{} trailing byte(s)", trailing.len())),
                    repaired_value: Some("trimmed".to_string()),
                    action: RepairAction::TrimmedTrailingBytes,
                    message: "trimmed trailing garbage bytes after JSON root object".to_string(),
                });
            }
            return Ok(val);
        }
    }

    if let Some(salvaged) = salvage_truncated_json(candidate) {
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Error,
            code: FaultCode::TruncatedJson,
            json_path: "$".to_string(),
            original_value: Some(format!("{} byte(s) truncated", candidate.len())),
            repaired_value: Some("closed open JSON containers".to_string()),
            action: RepairAction::ClosedTruncatedJson,
            message: "salvaged truncated JSON by closing open containers".to_string(),
        });
        return Ok(salvaged);
    }

    Err(ProjectDoctorError::UnrecoverableJson {
        reason: "failed to parse or salvage truncated JSON".to_string(),
    })
}

fn find_balanced_root_object_end(input: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (idx, &b) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn salvage_truncated_json(input: &str) -> Option<Value> {
    let cut_points = collect_candidate_cut_points(input);
    for &cut in cut_points.iter().rev() {
        let prefix = input[..cut].trim_end();
        let prefix = prefix.trim_end_matches(',');
        if prefix.is_empty() {
            continue;
        }
        if let Some(closed) = close_open_containers(prefix)
            && let Ok(val) = serde_json::from_str::<Value>(&closed)
            && val.is_object()
        {
            return Some(val);
        }
    }
    None
}

fn collect_candidate_cut_points(input: &str) -> Vec<usize> {
    let bytes = input.as_bytes();
    let mut cuts = Vec::new();
    let mut in_string = false;
    let mut escaped = false;

    for (idx, &b) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
                cuts.push(idx + 1);
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b',' | b'}' | b']' | b'{' | b'[' => {
                cuts.push(idx + 1);
            }
            _ => {}
        }
    }
    cuts.push(input.len());
    cuts.dedup();
    cuts
}

fn close_open_containers(prefix: &str) -> Option<String> {
    let mut stack: Vec<u8> = Vec::new();
    let mut in_string = false;
    let mut escaped = false;

    for &b in prefix.as_bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => stack.push(b'}'),
            b'[' => stack.push(b']'),
            b'}' | b']' => {
                let expected = stack.pop()?;
                if expected != b {
                    return None;
                }
            }
            _ => {}
        }
    }

    if in_string {
        return None;
    }

    let mut closed = String::with_capacity(prefix.len() + stack.len());
    closed.push_str(prefix);
    while let Some(closing) = stack.pop() {
        closed.push(char::from(closing));
    }
    Some(closed)
}

fn normalize_envelope(
    root_value: &mut Value,
    findings: &mut Vec<DiagnosticFinding>,
) -> Result<(), ProjectDoctorError> {
    let Some(root_obj) = root_value.as_object_mut() else {
        return Err(ProjectDoctorError::UnrecoverableJson {
            reason: "JSON root is not an object".to_string(),
        });
    };

    if !root_obj.contains_key("project")
        && (root_obj.contains_key("tracks")
            || root_obj.contains_key("timebase")
            || root_obj.contains_key("id_allocator"))
    {
        let inner = Value::Object(std::mem::take(root_obj));
        let mut envelope = Map::new();
        envelope.insert("schema_version".to_string(), Value::from(SCHEMA_VERSION_V1));
        envelope.insert("project".to_string(), inner);
        *root_obj = envelope;
        findings.push(DiagnosticFinding {
            level: DiagnosticLevel::L1EncodingContainer,
            severity: DiagnosticSeverity::Warning,
            code: FaultCode::MalformedEnvelope,
            json_path: "$".to_string(),
            original_value: Some("bare project object".to_string()),
            repaired_value: Some("wrapped in ProjectEnvelope v1".to_string()),
            action: RepairAction::NormalizedSchemaVersion,
            message: "wrapped bare project JSON into schema_version=1 envelope".to_string(),
        });
        return Ok(());
    }

    match root_obj.get("schema_version") {
        None => {
            root_obj.insert("schema_version".to_string(), Value::from(SCHEMA_VERSION_V1));
            findings.push(DiagnosticFinding {
                level: DiagnosticLevel::L1EncodingContainer,
                severity: DiagnosticSeverity::Warning,
                code: FaultCode::MissingSchemaVersion,
                json_path: "$.schema_version".to_string(),
                original_value: None,
                repaired_value: Some(SCHEMA_VERSION_V1.to_string()),
                action: RepairAction::NormalizedSchemaVersion,
                message: "injected missing schema_version=1".to_string(),
            });
        }
        Some(val) => {
            let valid = val
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .is_some_and(|v| v == SCHEMA_VERSION_V1);
            if !valid {
                let original = val.to_string();
                root_obj.insert("schema_version".to_string(), Value::from(SCHEMA_VERSION_V1));
                findings.push(DiagnosticFinding {
                    level: DiagnosticLevel::L1EncodingContainer,
                    severity: DiagnosticSeverity::Warning,
                    code: FaultCode::UnsupportedSchemaVersion,
                    json_path: "$.schema_version".to_string(),
                    original_value: Some(original),
                    repaired_value: Some(SCHEMA_VERSION_V1.to_string()),
                    action: RepairAction::NormalizedSchemaVersion,
                    message: "normalized invalid schema_version to 1".to_string(),
                });
            }
        }
    }

    if !root_obj.get("project").is_some_and(Value::is_object) {
        return Err(ProjectDoctorError::UnrecoverableJson {
            reason: "missing or non-object 'project' field in envelope".to_string(),
        });
    }

    Ok(())
}
