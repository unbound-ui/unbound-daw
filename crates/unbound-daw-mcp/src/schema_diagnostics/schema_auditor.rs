use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemaViolationKind {
    MissingAdditionalPropertiesFalse,
    MissingExplicitType,
    UnboundedArray,
    UnboundedNumber,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaViolation {
    pub path: String,
    pub kind: SchemaViolationKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaAuditReport {
    pub passed: bool,
    pub checked_nodes: usize,
    pub violations: Vec<SchemaViolation>,
}

fn is_object_schema(obj: &serde_json::Map<String, Value>) -> bool {
    if obj.get("type").and_then(Value::as_str) == Some("object") {
        return true;
    }
    if let Some(arr) = obj.get("type").and_then(Value::as_array)
        && arr.iter().any(|v| v.as_str() == Some("object"))
    {
        return true;
    }
    obj.contains_key("properties") || obj.contains_key("required")
}

fn has_valid_additional_properties(obj: &serde_json::Map<String, Value>) -> bool {
    match obj.get("additionalProperties") {
        Some(Value::Bool(false)) => true,
        Some(Value::Object(ap_obj)) => {
            ap_obj.contains_key("type")
                || ap_obj.contains_key("$ref")
                || ap_obj.contains_key("oneOf")
                || ap_obj.contains_key("anyOf")
        }
        _ => false,
    }
}

fn is_explicitly_typed_or_combinator(obj: &serde_json::Map<String, Value>) -> bool {
    obj.contains_key("type")
        || obj.contains_key("oneOf")
        || obj.contains_key("anyOf")
        || obj.contains_key("allOf")
        || obj.contains_key("enum")
        || obj.contains_key("const")
        || obj.contains_key("$ref")
}

fn has_numeric_bound(obj: &serde_json::Map<String, Value>) -> bool {
    obj.contains_key("minimum")
        || obj.contains_key("maximum")
        || obj.contains_key("exclusiveMinimum")
        || obj.contains_key("exclusiveMaximum")
}

pub fn audit_schema_strictness(schema: &Value) -> SchemaAuditReport {
    let mut violations = Vec::new();
    let mut checked_nodes = 0usize;
    let mut worklist: Vec<(String, &Value)> = vec![("$".to_string(), schema)];

    while let Some((path, node)) = worklist.pop() {
        let Some(obj) = node.as_object() else {
            continue;
        };
        checked_nodes += 1;

        if !is_explicitly_typed_or_combinator(obj) {
            violations.push(SchemaViolation {
                path: path.clone(),
                kind: SchemaViolationKind::MissingExplicitType,
                detail: "schema node missing explicit type or combinator".to_string(),
            });
        }

        if is_object_schema(obj) && !has_valid_additional_properties(obj) {
            violations.push(SchemaViolation {
                path: path.clone(),
                kind: SchemaViolationKind::MissingAdditionalPropertiesFalse,
                detail: "object schema must declare additionalProperties: false".to_string(),
            });
        }

        if obj.get("type").and_then(Value::as_str) == Some("array") && !obj.contains_key("maxItems")
        {
            violations.push(SchemaViolation {
                path: path.clone(),
                kind: SchemaViolationKind::UnboundedArray,
                detail: "array schema missing maxItems bound".to_string(),
            });
        }

        if matches!(
            obj.get("type").and_then(Value::as_str),
            Some("number" | "integer")
        ) && !obj.contains_key("enum")
            && !has_numeric_bound(obj)
        {
            violations.push(SchemaViolation {
                path: path.clone(),
                kind: SchemaViolationKind::UnboundedNumber,
                detail: "numeric schema missing minimum or maximum bound".to_string(),
            });
        }

        if let Some(Value::Object(props)) = obj.get("properties") {
            let mut keys: Vec<&String> = props.keys().collect();
            keys.sort();
            for key in keys.into_iter().rev() {
                if let Some(prop_val) = props.get(key) {
                    worklist.push((format!("{path}.properties.{key}"), prop_val));
                }
            }
        }

        if let Some(items_val) = obj.get("items") {
            worklist.push((format!("{path}.items"), items_val));
        }

        if let Some(Value::Object(_)) = obj.get("additionalProperties")
            && let Some(ap_val) = obj.get("additionalProperties")
        {
            worklist.push((format!("{path}.additionalProperties"), ap_val));
        }

        for combinator in ["oneOf", "anyOf", "allOf", "prefixItems"] {
            if let Some(Value::Array(arr)) = obj.get(combinator) {
                for (idx, sub) in arr.iter().enumerate().rev() {
                    worklist.push((format!("{path}.{combinator}[{idx}]"), sub));
                }
            }
        }

        for defs_key in ["$defs", "definitions"] {
            if let Some(Value::Object(defs)) = obj.get(defs_key) {
                let mut keys: Vec<&String> = defs.keys().collect();
                keys.sort();
                for key in keys.into_iter().rev() {
                    if let Some(def_val) = defs.get(key) {
                        worklist.push((format!("{path}.{defs_key}.{key}"), def_val));
                    }
                }
            }
        }
    }

    SchemaAuditReport {
        passed: violations.is_empty(),
        checked_nodes,
        violations,
    }
}
