use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::plan::WorkflowRiskLevel;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamFieldType {
    String,
    Integer,
    Number,
    Boolean,
    Array,
    Object,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamFieldSpec {
    pub field_type: ParamFieldType,
    pub required: bool,
    pub min_number: Option<f64>,
    pub max_number: Option<f64>,
    pub min_int: Option<i64>,
    pub max_int: Option<i64>,
    pub non_empty_string: bool,
    pub max_string_len: Option<usize>,
    pub allowed_values: Vec<String>,
    pub max_array_len: Option<usize>,
}

impl ParamFieldSpec {
    pub fn required_string() -> Self {
        Self {
            field_type: ParamFieldType::String,
            required: true,
            min_number: None,
            max_number: None,
            min_int: None,
            max_int: None,
            non_empty_string: true,
            max_string_len: Some(128),
            allowed_values: Vec::new(),
            max_array_len: None,
        }
    }

    pub fn optional_string() -> Self {
        Self {
            required: false,
            ..Self::required_string()
        }
    }

    pub fn required_enum(allowed_values: &[&str]) -> Self {
        Self {
            allowed_values: allowed_values.iter().map(|s| (*s).to_string()).collect(),
            ..Self::required_string()
        }
    }

    pub fn required_number(min: f64, max: f64) -> Self {
        Self {
            field_type: ParamFieldType::Number,
            required: true,
            min_number: Some(min),
            max_number: Some(max),
            min_int: None,
            max_int: None,
            non_empty_string: false,
            max_string_len: None,
            allowed_values: Vec::new(),
            max_array_len: None,
        }
    }

    pub fn optional_number(min: f64, max: f64) -> Self {
        Self {
            required: false,
            ..Self::required_number(min, max)
        }
    }

    pub fn required_int(min: i64, max: i64) -> Self {
        Self {
            field_type: ParamFieldType::Integer,
            required: true,
            min_number: None,
            max_number: None,
            min_int: Some(min),
            max_int: Some(max),
            non_empty_string: false,
            max_string_len: None,
            allowed_values: Vec::new(),
            max_array_len: None,
        }
    }

    pub fn optional_int(min: i64, max: i64) -> Self {
        Self {
            required: false,
            ..Self::required_int(min, max)
        }
    }

    pub fn optional_bool() -> Self {
        Self {
            field_type: ParamFieldType::Boolean,
            required: false,
            min_number: None,
            max_number: None,
            min_int: None,
            max_int: None,
            non_empty_string: false,
            max_string_len: None,
            allowed_values: Vec::new(),
            max_array_len: None,
        }
    }

    pub fn optional_array(max_len: usize) -> Self {
        Self {
            field_type: ParamFieldType::Array,
            required: false,
            min_number: None,
            max_number: None,
            min_int: None,
            max_int: None,
            non_empty_string: false,
            max_string_len: None,
            allowed_values: Vec::new(),
            max_array_len: Some(max_len),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolParamSchema {
    pub tool_name: String,
    pub risk: WorkflowRiskLevel,
    pub additional_properties: bool,
    pub fields: BTreeMap<String, ParamFieldSpec>,
}

impl ToolParamSchema {
    pub fn strict(tool_name: &str, risk: WorkflowRiskLevel) -> Self {
        Self {
            tool_name: tool_name.to_string(),
            risk,
            additional_properties: false,
            fields: BTreeMap::new(),
        }
    }

    pub fn with_field(mut self, name: &str, spec: ParamFieldSpec) -> Self {
        self.fields.insert(name.to_string(), spec);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchemaViolationKind {
    NotAnObject,
    MissingRequiredField,
    UnknownField,
    TypeMismatch,
    OutOfRange,
    NonFiniteNumber,
    EmptyString,
    StringTooLong,
    InvalidEnumValue,
    ArrayTooLong,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaViolation {
    pub field: String,
    pub kind: SchemaViolationKind,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct ToolSchemaRegistry {
    schemas: BTreeMap<String, ToolParamSchema>,
}

impl ToolSchemaRegistry {
    pub fn new() -> Self {
        Self {
            schemas: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, schema: ToolParamSchema) {
        self.schemas.insert(schema.tool_name.clone(), schema);
    }

    pub fn get(&self, tool_name: &str) -> Option<&ToolParamSchema> {
        self.schemas.get(tool_name)
    }

    pub fn registered_tool_names(&self) -> BTreeSet<String> {
        self.schemas.keys().cloned().collect()
    }

    pub fn validate(&self, tool_name: &str, arguments: &Value) -> Result<(), Vec<SchemaViolation>> {
        let Some(schema) = self.schemas.get(tool_name) else {
            return Err(vec![SchemaViolation {
                field: "$tool".to_string(),
                kind: SchemaViolationKind::UnknownField,
                message: format!("未注册的工具：{tool_name}"),
            }]);
        };
        validate_tool_arguments(schema, arguments)
    }

    pub fn default_daw_registry() -> Self {
        let mut reg = Self::new();

        reg.register(
            ToolParamSchema::strict("daw_copilot_mix_diagnose", WorkflowRiskLevel::ReadOnly)
                .with_field("target_lufs", ParamFieldSpec::optional_number(-30.0, -6.0))
                .with_field("focus_tracks", ParamFieldSpec::optional_array(32)),
        );

        reg.register(
            ToolParamSchema::strict("daw_copilot_mix_propose", WorkflowRiskLevel::Mutating)
                .with_field(
                    "sandbox_slot",
                    ParamFieldSpec::required_enum(&["proposal_a", "proposal_b", "proposal_c"]),
                )
                .with_field("target_lufs", ParamFieldSpec::optional_number(-24.0, -8.0))
                .with_field(
                    "expected_revision",
                    ParamFieldSpec::optional_int(0, i64::MAX),
                ),
        );

        reg.register(
            ToolParamSchema::strict("daw_copilot_accomp_propose", WorkflowRiskLevel::Mutating)
                .with_field(
                    "style",
                    ParamFieldSpec::required_enum(&[
                        "pop",
                        "lofi",
                        "edm",
                        "funk",
                        "jazz",
                        "cinematic",
                        "trap",
                        "odd_meter",
                    ]),
                )
                .with_field("bars", ParamFieldSpec::required_int(1, 64))
                .with_field("seed", ParamFieldSpec::required_int(0, i64::MAX))
                .with_field(
                    "sandbox_slot",
                    ParamFieldSpec::required_enum(&["proposal_a", "proposal_b", "proposal_c"]),
                )
                .with_field(
                    "expected_revision",
                    ParamFieldSpec::optional_int(0, i64::MAX),
                ),
        );

        reg.register(
            ToolParamSchema::strict("daw_copilot_sandbox_inspect", WorkflowRiskLevel::ReadOnly)
                .with_field("sandbox_slot", ParamFieldSpec::optional_string()),
        );

        reg.register(
            ToolParamSchema::strict("daw_copilot_sandbox_audition", WorkflowRiskLevel::ReadOnly)
                .with_field(
                    "sandbox_slot",
                    ParamFieldSpec::required_enum(&[
                        "baseline",
                        "proposal_a",
                        "proposal_b",
                        "proposal_c",
                    ]),
                ),
        );

        reg.register(
            ToolParamSchema::strict(
                "daw_copilot_sandbox_commit_partial",
                WorkflowRiskLevel::Mutating,
            )
            .with_field(
                "sandbox_slot",
                ParamFieldSpec::required_enum(&["proposal_a", "proposal_b", "proposal_c"]),
            )
            .with_field("selected_track_ids", ParamFieldSpec::optional_array(64))
            .with_field("allow_gate_warning", ParamFieldSpec::optional_bool())
            .with_field(
                "expected_revision",
                ParamFieldSpec::optional_int(0, i64::MAX),
            ),
        );

        reg.register(
            ToolParamSchema::strict(
                "daw_copilot_sandbox_rollback",
                WorkflowRiskLevel::Destructive,
            )
            .with_field("reason", ParamFieldSpec::optional_string())
            .with_field(
                "expected_revision",
                ParamFieldSpec::optional_int(0, i64::MAX),
            ),
        );

        reg.register(
            ToolParamSchema::strict("daw_set_track_gain", WorkflowRiskLevel::Mutating)
                .with_field("track_id", ParamFieldSpec::required_string())
                .with_field("gain_db", ParamFieldSpec::required_number(-96.0, 12.0)),
        );

        reg.register(
            ToolParamSchema::strict("daw_set_track_pan", WorkflowRiskLevel::Mutating)
                .with_field("track_id", ParamFieldSpec::required_string())
                .with_field("pan", ParamFieldSpec::required_number(-1.0, 1.0)),
        );

        reg.register(
            ToolParamSchema::strict("daw_insert_fx_eq", WorkflowRiskLevel::Mutating)
                .with_field("track_id", ParamFieldSpec::required_string())
                .with_field("freq_hz", ParamFieldSpec::required_number(20.0, 20000.0))
                .with_field("gain_db", ParamFieldSpec::required_number(-18.0, 12.0))
                .with_field("q", ParamFieldSpec::required_number(0.2, 12.0)),
        );

        reg.register(
            ToolParamSchema::strict("daw_remove_track", WorkflowRiskLevel::Destructive)
                .with_field("track_id", ParamFieldSpec::required_string()),
        );

        reg.register(
            ToolParamSchema::strict("daw_set_tempo", WorkflowRiskLevel::Mutating)
                .with_field("tempo_bpm", ParamFieldSpec::required_number(20.0, 300.0)),
        );

        reg.register(
            ToolParamSchema::strict("daw_render_telemetry", WorkflowRiskLevel::ReadOnly)
                .with_field("window_secs", ParamFieldSpec::optional_number(0.5, 30.0)),
        );

        reg.register(
            ToolParamSchema::strict("daw_export_master", WorkflowRiskLevel::Mutating)
                .with_field(
                    "format",
                    ParamFieldSpec::required_enum(&["wav_24bit", "wav_32f", "flac"]),
                )
                .with_field("target_lufs", ParamFieldSpec::optional_number(-24.0, -6.0)),
        );

        reg
    }
}

pub fn validate_tool_arguments(
    schema: &ToolParamSchema,
    arguments: &Value,
) -> Result<(), Vec<SchemaViolation>> {
    let Some(obj) = arguments.as_object() else {
        return Err(vec![SchemaViolation {
            field: "$root".to_string(),
            kind: SchemaViolationKind::NotAnObject,
            message: "工具参数根节点必须为 JSON 对象".to_string(),
        }]);
    };

    let mut violations = Vec::new();

    if !schema.additional_properties {
        for key in obj.keys() {
            if !schema.fields.contains_key(key) {
                violations.push(SchemaViolation {
                    field: key.clone(),
                    kind: SchemaViolationKind::UnknownField,
                    message: format!("存在未声明的额外字段：{key}"),
                });
            }
        }
    }

    for (field_name, spec) in &schema.fields {
        match obj.get(field_name) {
            None | Some(Value::Null) => {
                if spec.required {
                    violations.push(SchemaViolation {
                        field: field_name.clone(),
                        kind: SchemaViolationKind::MissingRequiredField,
                        message: format!("缺少必填字段：{field_name}"),
                    });
                }
            }
            Some(val) => validate_field_value(field_name, spec, val, &mut violations),
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations)
    }
}

fn validate_field_value(
    field_name: &str,
    spec: &ParamFieldSpec,
    value: &Value,
    violations: &mut Vec<SchemaViolation>,
) {
    match spec.field_type {
        ParamFieldType::String => match value.as_str() {
            None => violations.push(SchemaViolation {
                field: field_name.to_string(),
                kind: SchemaViolationKind::TypeMismatch,
                message: format!("字段 {field_name} 必须为字符串"),
            }),
            Some(text) => {
                if spec.non_empty_string && text.trim().is_empty() {
                    violations.push(SchemaViolation {
                        field: field_name.to_string(),
                        kind: SchemaViolationKind::EmptyString,
                        message: format!("字段 {field_name} 不能为空字符串"),
                    });
                }
                if let Some(max_len) = spec.max_string_len
                    && text.chars().count() > max_len
                {
                    violations.push(SchemaViolation {
                        field: field_name.to_string(),
                        kind: SchemaViolationKind::StringTooLong,
                        message: format!("字段 {field_name} 长度超过上限 {max_len}"),
                    });
                }
                if !spec.allowed_values.is_empty()
                    && !spec.allowed_values.iter().any(|allowed| allowed == text)
                {
                    violations.push(SchemaViolation {
                        field: field_name.to_string(),
                        kind: SchemaViolationKind::InvalidEnumValue,
                        message: format!("字段 {field_name} 取值 {text} 不在允许枚举集合内"),
                    });
                }
            }
        },
        ParamFieldType::Integer => match value.as_i64() {
            None => violations.push(SchemaViolation {
                field: field_name.to_string(),
                kind: SchemaViolationKind::TypeMismatch,
                message: format!("字段 {field_name} 必须为整数"),
            }),
            Some(num) => {
                if let Some(min_v) = spec.min_int
                    && num < min_v
                {
                    violations.push(SchemaViolation {
                        field: field_name.to_string(),
                        kind: SchemaViolationKind::OutOfRange,
                        message: format!("字段 {field_name} 数值 {num} 小于下限 {min_v}"),
                    });
                }
                if let Some(max_v) = spec.max_int
                    && num > max_v
                {
                    violations.push(SchemaViolation {
                        field: field_name.to_string(),
                        kind: SchemaViolationKind::OutOfRange,
                        message: format!("字段 {field_name} 数值 {num} 大于上限 {max_v}"),
                    });
                }
            }
        },
        ParamFieldType::Number => match value.as_f64() {
            None => violations.push(SchemaViolation {
                field: field_name.to_string(),
                kind: SchemaViolationKind::TypeMismatch,
                message: format!("字段 {field_name} 必须为数值"),
            }),
            Some(num) => {
                if !num.is_finite() {
                    violations.push(SchemaViolation {
                        field: field_name.to_string(),
                        kind: SchemaViolationKind::NonFiniteNumber,
                        message: format!("字段 {field_name} 必须为有限数值"),
                    });
                } else {
                    if let Some(min_v) = spec.min_number
                        && num < min_v
                    {
                        violations.push(SchemaViolation {
                            field: field_name.to_string(),
                            kind: SchemaViolationKind::OutOfRange,
                            message: format!("字段 {field_name} 数值 {num} 小于下限 {min_v}"),
                        });
                    }
                    if let Some(max_v) = spec.max_number
                        && num > max_v
                    {
                        violations.push(SchemaViolation {
                            field: field_name.to_string(),
                            kind: SchemaViolationKind::OutOfRange,
                            message: format!("字段 {field_name} 数值 {num} 大于上限 {max_v}"),
                        });
                    }
                }
            }
        },
        ParamFieldType::Boolean => {
            if !value.is_boolean() {
                violations.push(SchemaViolation {
                    field: field_name.to_string(),
                    kind: SchemaViolationKind::TypeMismatch,
                    message: format!("字段 {field_name} 必须为布尔值"),
                });
            }
        }
        ParamFieldType::Array => match value.as_array() {
            None => violations.push(SchemaViolation {
                field: field_name.to_string(),
                kind: SchemaViolationKind::TypeMismatch,
                message: format!("字段 {field_name} 必须为数组"),
            }),
            Some(arr) => {
                if let Some(max_len) = spec.max_array_len
                    && arr.len() > max_len
                {
                    violations.push(SchemaViolation {
                        field: field_name.to_string(),
                        kind: SchemaViolationKind::ArrayTooLong,
                        message: format!("字段 {field_name} 数组长度超过上限 {max_len}"),
                    });
                }
            }
        },
        ParamFieldType::Object => {
            if !value.is_object() {
                violations.push(SchemaViolation {
                    field: field_name.to_string(),
                    kind: SchemaViolationKind::TypeMismatch,
                    message: format!("字段 {field_name} 必须为对象"),
                });
            }
        }
    }
}
