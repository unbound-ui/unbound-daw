#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const AUDIO_LATENCY_BUDGET_SCHEMA_VERSION: u32 = 1;
pub const ALLOWED_SAMPLE_RATES_HZ: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
pub const ALLOWED_BUFFER_FRAMES: [u32; 7] = [32, 64, 128, 256, 512, 1024, 2048];
pub const MAX_PLUGIN_STAGES: usize = 128;
pub const MAX_SAFETY_MARGIN_FRAMES: u32 = 4096;
pub const MAX_IDENTIFIER_BYTES: usize = 128;
pub const DIGEST_PREFIX: &str = "fnv1a64:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatencyBudgetError {
    UnsupportedSampleRate { sample_rate_hz: u32 },
    UnsupportedBufferSize { buffer_frames: u32 },
    InvalidIdentifier { field: &'static str, detail: String },
    NonFiniteNumber { field: &'static str },
    NegativeDuration { field: &'static str },
    Overflow { field: &'static str },
    TooManyStages { count: usize, max: usize },
    DuplicateStageId { stage_id: String },
    SafetyMarginOutOfRange { frames: u32, max: u32 },
    InvalidThresholdOrder { detail: String },
    InvalidJson { message: String },
    UnsupportedSchemaVersion { version: u32 },
    DigestMismatch { expected: String, actual: String },
}

impl fmt::Display for LatencyBudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的采样率：{sample_rate_hz} Hz")
            }
            Self::UnsupportedBufferSize { buffer_frames } => {
                write!(f, "不支持的缓冲帧数：{buffer_frames}")
            }
            Self::InvalidIdentifier { field, detail } => {
                write!(f, "字段“{field}”标识符无效：{detail}")
            }
            Self::NonFiniteNumber { field } => {
                write!(f, "字段“{field}”存在非有限数值")
            }
            Self::NegativeDuration { field } => {
                write!(f, "字段“{field}”时长不能为负数")
            }
            Self::Overflow { field } => {
                write!(f, "字段“{field}”计算发生数值溢出")
            }
            Self::TooManyStages { count, max } => {
                write!(f, "插件延迟链级数超出上限：{count} > {max}")
            }
            Self::DuplicateStageId { stage_id } => {
                write!(f, "插件延迟链存在重复阶段标识：{stage_id}")
            }
            Self::SafetyMarginOutOfRange { frames, max } => {
                write!(f, "安全裕量帧数超出允许范围：{frames} > {max}")
            }
            Self::InvalidThresholdOrder { detail } => {
                write!(f, "风险阈值配置顺序无效：{detail}")
            }
            Self::InvalidJson { message } => {
                write!(f, "JSON 解析失败：{message}")
            }
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的规格版本：{version}")
            }
            Self::DigestMismatch { expected, actual } => {
                write!(f, "摘要校验失败：预期 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for LatencyBudgetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XRunRiskLevel {
    Safe,
    Elevated,
    Critical,
    Overload,
}

impl XRunRiskLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Elevated => "elevated",
            Self::Critical => "critical",
            Self::Overload => "overload",
        }
    }

    pub fn display_label_zh(self) -> &'static str {
        match self {
            Self::Safe => "安全",
            Self::Elevated => "偏高",
            Self::Critical => "危急",
            Self::Overload => "过载",
        }
    }

    pub fn from_str_code(code: &str) -> Result<Self, LatencyBudgetError> {
        match code {
            "safe" => Ok(Self::Safe),
            "elevated" => Ok(Self::Elevated),
            "critical" => Ok(Self::Critical),
            "overload" => Ok(Self::Overload),
            _ => Err(LatencyBudgetError::InvalidJson {
                message: format!("未知的 XRun 风险等级代码：{code}"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceLatencyComponents {
    pub driver_input_frames: u32,
    pub driver_output_frames: u32,
    pub adc_conversion_frames: u32,
    pub dac_conversion_frames: u32,
    pub safety_margin_frames: u32,
}

impl DeviceLatencyComponents {
    pub fn validate(&self) -> Result<(), LatencyBudgetError> {
        if self.safety_margin_frames > MAX_SAFETY_MARGIN_FRAMES {
            return Err(LatencyBudgetError::SafetyMarginOutOfRange {
                frames: self.safety_margin_frames,
                max: MAX_SAFETY_MARGIN_FRAMES,
            });
        }
        let _ = self.round_trip_hardware_frames()?;
        Ok(())
    }

    pub fn input_path_frames(&self) -> Result<u64, LatencyBudgetError> {
        u64::from(self.driver_input_frames)
            .checked_add(u64::from(self.adc_conversion_frames))
            .ok_or(LatencyBudgetError::Overflow {
                field: "input_path_frames",
            })
    }

    pub fn output_path_frames(&self) -> Result<u64, LatencyBudgetError> {
        u64::from(self.driver_output_frames)
            .checked_add(u64::from(self.dac_conversion_frames))
            .and_then(|v| v.checked_add(u64::from(self.safety_margin_frames)))
            .ok_or(LatencyBudgetError::Overflow {
                field: "output_path_frames",
            })
    }

    pub fn round_trip_hardware_frames(&self) -> Result<u64, LatencyBudgetError> {
        let input = self.input_path_frames()?;
        let output = self.output_path_frames()?;
        input
            .checked_add(output)
            .ok_or(LatencyBudgetError::Overflow {
                field: "round_trip_hardware_frames",
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcPluginStage {
    pub stage_id: String,
    pub plugin_name: String,
    pub latency_frames: u32,
    pub enabled: bool,
    pub bypassed: bool,
}

impl PdcPluginStage {
    pub fn effective_latency_frames(&self) -> u32 {
        if self.enabled && !self.bypassed {
            self.latency_frames
        } else {
            0
        }
    }

    pub fn validate(&self) -> Result<(), LatencyBudgetError> {
        validate_identifier("stage_id", &self.stage_id)?;
        validate_non_empty_text("plugin_name", &self.plugin_name)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackBudgetThresholds {
    pub elevated_pct_bps: u32,
    pub critical_pct_bps: u32,
    pub overload_pct_bps: u32,
}

impl CallbackBudgetThresholds {
    pub fn default_commercial() -> Self {
        Self {
            elevated_pct_bps: 5_000,
            critical_pct_bps: 7_500,
            overload_pct_bps: 9_500,
        }
    }

    pub fn validate(&self) -> Result<(), LatencyBudgetError> {
        if self.elevated_pct_bps == 0 {
            return Err(LatencyBudgetError::InvalidThresholdOrder {
                detail: "偏高阈值必须大于 0 基点".to_string(),
            });
        }
        if self.elevated_pct_bps >= self.critical_pct_bps {
            return Err(LatencyBudgetError::InvalidThresholdOrder {
                detail: format!(
                    "偏高阈值（{}）必须小于危急阈值（{}）",
                    self.elevated_pct_bps, self.critical_pct_bps
                ),
            });
        }
        if self.critical_pct_bps >= self.overload_pct_bps {
            return Err(LatencyBudgetError::InvalidThresholdOrder {
                detail: format!(
                    "危急阈值（{}）必须小于过载阈值（{}）",
                    self.critical_pct_bps, self.overload_pct_bps
                ),
            });
        }
        if self.overload_pct_bps > 10_000 {
            return Err(LatencyBudgetError::InvalidThresholdOrder {
                detail: format!(
                    "过载阈值（{}）不能超过 10000 基点（100%）",
                    self.overload_pct_bps
                ),
            });
        }
        Ok(())
    }

    pub fn classify_utilization_bps(&self, utilization_bps: u32) -> XRunRiskLevel {
        if utilization_bps >= self.overload_pct_bps {
            XRunRiskLevel::Overload
        } else if utilization_bps >= self.critical_pct_bps {
            XRunRiskLevel::Critical
        } else if utilization_bps >= self.elevated_pct_bps {
            XRunRiskLevel::Elevated
        } else {
            XRunRiskLevel::Safe
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioLatencyBudgetSpec {
    pub schema_version: u32,
    pub profile_id: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub device_latency: DeviceLatencyComponents,
    pub pdc_stages: Vec<PdcPluginStage>,
    pub observed_callback_work_us: f64,
    pub thresholds: CallbackBudgetThresholds,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyBreakdownMs {
    pub driver_input_ms: f64,
    pub driver_output_ms: f64,
    pub adc_ms: f64,
    pub dac_ms: f64,
    pub safety_margin_ms: f64,
    pub pdc_total_ms: f64,
    pub total_round_trip_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyBudgetReport {
    pub profile_id: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub callback_period_us: f64,
    pub observed_callback_work_us: f64,
    pub callback_utilization_ratio: f64,
    pub callback_utilization_bps: u32,
    pub callback_headroom_us: f64,
    pub input_path_frames: u64,
    pub output_path_frames: u64,
    pub pdc_effective_frames: u64,
    pub pdc_stage_contributions_frames: BTreeMap<String, u32>,
    pub total_round_trip_frames: u64,
    pub breakdown_ms: LatencyBreakdownMs,
    pub risk_level: XRunRiskLevel,
    pub active_stage_ids: BTreeSet<String>,
    pub digest: String,
}

impl AudioLatencyBudgetSpec {
    pub fn validate(&self) -> Result<(), LatencyBudgetError> {
        if self.schema_version != AUDIO_LATENCY_BUDGET_SCHEMA_VERSION {
            return Err(LatencyBudgetError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        validate_identifier("profile_id", &self.profile_id)?;
        if !ALLOWED_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(LatencyBudgetError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !ALLOWED_BUFFER_FRAMES.contains(&self.buffer_frames) {
            return Err(LatencyBudgetError::UnsupportedBufferSize {
                buffer_frames: self.buffer_frames,
            });
        }
        if !self.observed_callback_work_us.is_finite() {
            return Err(LatencyBudgetError::NonFiniteNumber {
                field: "observed_callback_work_us",
            });
        }
        if self.observed_callback_work_us < 0.0 {
            return Err(LatencyBudgetError::NegativeDuration {
                field: "observed_callback_work_us",
            });
        }
        self.device_latency.validate()?;
        self.thresholds.validate()?;
        if self.pdc_stages.len() > MAX_PLUGIN_STAGES {
            return Err(LatencyBudgetError::TooManyStages {
                count: self.pdc_stages.len(),
                max: MAX_PLUGIN_STAGES,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for stage in &self.pdc_stages {
            stage.validate()?;
            if !seen_ids.insert(stage.stage_id.as_str()) {
                return Err(LatencyBudgetError::DuplicateStageId {
                    stage_id: stage.stage_id.clone(),
                });
            }
        }
        for (k, v) in &self.metadata {
            validate_identifier("metadata.key", k)?;
            if v.len() > 512 {
                return Err(LatencyBudgetError::InvalidIdentifier {
                    field: "metadata.value",
                    detail: "值长度超过 512 字节上限".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn callback_period_us(&self) -> Result<f64, LatencyBudgetError> {
        if !ALLOWED_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(LatencyBudgetError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !ALLOWED_BUFFER_FRAMES.contains(&self.buffer_frames) {
            return Err(LatencyBudgetError::UnsupportedBufferSize {
                buffer_frames: self.buffer_frames,
            });
        }
        let period = (f64::from(self.buffer_frames) * 1_000_000.0) / f64::from(self.sample_rate_hz);
        if !period.is_finite() {
            return Err(LatencyBudgetError::NonFiniteNumber {
                field: "callback_period_us",
            });
        }
        Ok(period)
    }

    pub fn frames_to_ms(&self, frames: u64) -> Result<f64, LatencyBudgetError> {
        if !ALLOWED_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(LatencyBudgetError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        let ms = (frames as f64 * 1_000.0) / f64::from(self.sample_rate_hz);
        if !ms.is_finite() {
            return Err(LatencyBudgetError::NonFiniteNumber {
                field: "frames_to_ms",
            });
        }
        Ok(ms)
    }

    pub fn evaluate(&self) -> Result<LatencyBudgetReport, LatencyBudgetError> {
        self.validate()?;
        let period_us = self.callback_period_us()?;
        let observed_us = normalize_zero(self.observed_callback_work_us);
        let utilization_ratio = observed_us / period_us;
        if !utilization_ratio.is_finite() {
            return Err(LatencyBudgetError::NonFiniteNumber {
                field: "callback_utilization_ratio",
            });
        }
        let scaled_bps = (utilization_ratio * 10_000.0).round();
        let utilization_bps = if scaled_bps >= f64::from(u32::MAX) {
            u32::MAX
        } else if scaled_bps <= 0.0 {
            0
        } else {
            scaled_bps as u32
        };
        let headroom_us = normalize_zero(period_us - observed_us);

        let input_path_frames = self.device_latency.input_path_frames()?;
        let output_path_frames = self.device_latency.output_path_frames()?;
        let hardware_round_trip = self.device_latency.round_trip_hardware_frames()?;

        let mut pdc_effective_frames: u64 = 0;
        let mut pdc_stage_contributions_frames = BTreeMap::new();
        let mut active_stage_ids = BTreeSet::new();
        for stage in &self.pdc_stages {
            let eff = stage.effective_latency_frames();
            pdc_stage_contributions_frames.insert(stage.stage_id.clone(), eff);
            if stage.enabled && !stage.bypassed {
                active_stage_ids.insert(stage.stage_id.clone());
            }
            pdc_effective_frames = pdc_effective_frames.checked_add(u64::from(eff)).ok_or(
                LatencyBudgetError::Overflow {
                    field: "pdc_effective_frames",
                },
            )?;
        }

        let total_round_trip_frames = hardware_round_trip
            .checked_add(pdc_effective_frames)
            .ok_or(LatencyBudgetError::Overflow {
                field: "total_round_trip_frames",
            })?;

        let breakdown_ms = LatencyBreakdownMs {
            driver_input_ms: self
                .frames_to_ms(u64::from(self.device_latency.driver_input_frames))?,
            driver_output_ms: self
                .frames_to_ms(u64::from(self.device_latency.driver_output_frames))?,
            adc_ms: self.frames_to_ms(u64::from(self.device_latency.adc_conversion_frames))?,
            dac_ms: self.frames_to_ms(u64::from(self.device_latency.dac_conversion_frames))?,
            safety_margin_ms: self
                .frames_to_ms(u64::from(self.device_latency.safety_margin_frames))?,
            pdc_total_ms: self.frames_to_ms(pdc_effective_frames)?,
            total_round_trip_ms: self.frames_to_ms(total_round_trip_frames)?,
        };

        let risk_level = self.thresholds.classify_utilization_bps(utilization_bps);
        let digest = self.compute_digest()?;

        Ok(LatencyBudgetReport {
            profile_id: self.profile_id.clone(),
            sample_rate_hz: self.sample_rate_hz,
            buffer_frames: self.buffer_frames,
            callback_period_us: period_us,
            observed_callback_work_us: observed_us,
            callback_utilization_ratio: utilization_ratio,
            callback_utilization_bps: utilization_bps,
            callback_headroom_us: headroom_us,
            input_path_frames,
            output_path_frames,
            pdc_effective_frames,
            pdc_stage_contributions_frames,
            total_round_trip_frames,
            breakdown_ms,
            risk_level,
            active_stage_ids,
            digest,
        })
    }

    pub fn to_canonical_json(&self) -> Result<String, LatencyBudgetError> {
        self.validate()?;
        let mut out = String::new();
        out.push('{');
        push_key_u64(
            &mut out,
            "buffer_frames",
            u64::from(self.buffer_frames),
            true,
        );
        out.push_str(",\"device_latency\":{");
        push_key_u64(
            &mut out,
            "adc_conversion_frames",
            u64::from(self.device_latency.adc_conversion_frames),
            true,
        );
        push_key_u64(
            &mut out,
            "dac_conversion_frames",
            u64::from(self.device_latency.dac_conversion_frames),
            false,
        );
        push_key_u64(
            &mut out,
            "driver_input_frames",
            u64::from(self.device_latency.driver_input_frames),
            false,
        );
        push_key_u64(
            &mut out,
            "driver_output_frames",
            u64::from(self.device_latency.driver_output_frames),
            false,
        );
        push_key_u64(
            &mut out,
            "safety_margin_frames",
            u64::from(self.device_latency.safety_margin_frames),
            false,
        );
        out.push('}');

        out.push_str(",\"metadata\":{");
        for (idx, (k, v)) in self.metadata.iter().enumerate() {
            push_key_str(&mut out, k, v, idx == 0);
        }
        out.push('}');

        push_key_f64(
            &mut out,
            "observed_callback_work_us",
            self.observed_callback_work_us,
            false,
        )?;

        out.push_str(",\"pdc_stages\":[");
        for (idx, stage) in self.pdc_stages.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_key_bool(&mut out, "bypassed", stage.bypassed, true);
            push_key_bool(&mut out, "enabled", stage.enabled, false);
            push_key_u64(
                &mut out,
                "latency_frames",
                u64::from(stage.latency_frames),
                false,
            );
            push_key_str(&mut out, "plugin_name", &stage.plugin_name, false);
            push_key_str(&mut out, "stage_id", &stage.stage_id, false);
            out.push('}');
        }
        out.push(']');

        push_key_str(&mut out, "profile_id", &self.profile_id, false);
        push_key_u64(
            &mut out,
            "sample_rate_hz",
            u64::from(self.sample_rate_hz),
            false,
        );
        push_key_u64(
            &mut out,
            "schema_version",
            u64::from(self.schema_version),
            false,
        );

        out.push_str(",\"thresholds\":{");
        push_key_u64(
            &mut out,
            "critical_pct_bps",
            u64::from(self.thresholds.critical_pct_bps),
            true,
        );
        push_key_u64(
            &mut out,
            "elevated_pct_bps",
            u64::from(self.thresholds.elevated_pct_bps),
            false,
        );
        push_key_u64(
            &mut out,
            "overload_pct_bps",
            u64::from(self.thresholds.overload_pct_bps),
            false,
        );
        out.push('}');
        out.push('}');
        Ok(out)
    }

    pub fn compute_digest(&self) -> Result<String, LatencyBudgetError> {
        let canonical = self.to_canonical_json()?;
        Ok(format_fnv1a64(canonical.as_bytes()))
    }

    pub fn to_signed_envelope_json(&self) -> Result<String, LatencyBudgetError> {
        let spec_json = self.to_canonical_json()?;
        let digest = format_fnv1a64(spec_json.as_bytes());
        let mut out = String::new();
        out.push('{');
        push_key_str(&mut out, "digest", &digest, true);
        push_key_u64(
            &mut out,
            "schema_version",
            u64::from(self.schema_version),
            false,
        );
        out.push_str(",\"spec\":");
        out.push_str(&spec_json);
        out.push('}');
        Ok(out)
    }

    pub fn from_json(input: &str) -> Result<Self, LatencyBudgetError> {
        let value = parse_json(input)?;
        let obj = expect_object(&value, "根节点")?;
        let spec = decode_spec_object(obj)?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn from_signed_envelope_json(input: &str) -> Result<Self, LatencyBudgetError> {
        let value = parse_json(input)?;
        let obj = expect_object(&value, "信封根节点")?;
        let version = expect_u32(obj, "schema_version")?;
        if version != AUDIO_LATENCY_BUDGET_SCHEMA_VERSION {
            return Err(LatencyBudgetError::UnsupportedSchemaVersion { version });
        }
        let expected_digest = expect_string(obj, "digest")?;
        let spec_val = obj
            .get("spec")
            .ok_or_else(|| LatencyBudgetError::InvalidJson {
                message: "缺少字段 spec".to_string(),
            })?;
        let spec_obj = expect_object(spec_val, "spec")?;
        let spec = decode_spec_object(spec_obj)?;
        spec.validate()?;
        let actual_digest = spec.compute_digest()?;
        if actual_digest != expected_digest {
            return Err(LatencyBudgetError::DigestMismatch {
                expected: expected_digest,
                actual: actual_digest,
            });
        }
        Ok(spec)
    }
}

impl LatencyBudgetReport {
    pub fn to_canonical_json(&self) -> Result<String, LatencyBudgetError> {
        let mut out = String::new();
        out.push('{');
        out.push_str("\"active_stage_ids\":[");
        for (idx, id) in self.active_stage_ids.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            push_json_string(&mut out, id);
        }
        out.push(']');

        out.push_str(",\"breakdown_ms\":{");
        push_key_f64(&mut out, "adc_ms", self.breakdown_ms.adc_ms, true)?;
        push_key_f64(&mut out, "dac_ms", self.breakdown_ms.dac_ms, false)?;
        push_key_f64(
            &mut out,
            "driver_input_ms",
            self.breakdown_ms.driver_input_ms,
            false,
        )?;
        push_key_f64(
            &mut out,
            "driver_output_ms",
            self.breakdown_ms.driver_output_ms,
            false,
        )?;
        push_key_f64(
            &mut out,
            "pdc_total_ms",
            self.breakdown_ms.pdc_total_ms,
            false,
        )?;
        push_key_f64(
            &mut out,
            "safety_margin_ms",
            self.breakdown_ms.safety_margin_ms,
            false,
        )?;
        push_key_f64(
            &mut out,
            "total_round_trip_ms",
            self.breakdown_ms.total_round_trip_ms,
            false,
        )?;
        out.push('}');

        push_key_u64(
            &mut out,
            "buffer_frames",
            u64::from(self.buffer_frames),
            false,
        );
        push_key_f64(
            &mut out,
            "callback_headroom_us",
            self.callback_headroom_us,
            false,
        )?;
        push_key_f64(
            &mut out,
            "callback_period_us",
            self.callback_period_us,
            false,
        )?;
        push_key_u64(
            &mut out,
            "callback_utilization_bps",
            u64::from(self.callback_utilization_bps),
            false,
        );
        push_key_f64(
            &mut out,
            "callback_utilization_ratio",
            self.callback_utilization_ratio,
            false,
        )?;
        push_key_str(&mut out, "digest", &self.digest, false);
        push_key_u64(&mut out, "input_path_frames", self.input_path_frames, false);
        push_key_f64(
            &mut out,
            "observed_callback_work_us",
            self.observed_callback_work_us,
            false,
        )?;
        push_key_u64(
            &mut out,
            "output_path_frames",
            self.output_path_frames,
            false,
        );
        push_key_u64(
            &mut out,
            "pdc_effective_frames",
            self.pdc_effective_frames,
            false,
        );

        out.push_str(",\"pdc_stage_contributions_frames\":{");
        for (idx, (k, v)) in self.pdc_stage_contributions_frames.iter().enumerate() {
            push_key_u64(&mut out, k, u64::from(*v), idx == 0);
        }
        out.push('}');

        push_key_str(&mut out, "profile_id", &self.profile_id, false);
        push_key_str(&mut out, "risk_level", self.risk_level.as_str(), false);
        push_key_str(
            &mut out,
            "risk_level_zh",
            self.risk_level.display_label_zh(),
            false,
        );
        push_key_u64(
            &mut out,
            "sample_rate_hz",
            u64::from(self.sample_rate_hz),
            false,
        );
        push_key_u64(
            &mut out,
            "total_round_trip_frames",
            self.total_round_trip_frames,
            false,
        );
        out.push('}');
        Ok(out)
    }
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), LatencyBudgetError> {
    if value.is_empty() {
        return Err(LatencyBudgetError::InvalidIdentifier {
            field,
            detail: "不能为空".to_string(),
        });
    }
    if value.len() > MAX_IDENTIFIER_BYTES {
        return Err(LatencyBudgetError::InvalidIdentifier {
            field,
            detail: format!("长度超过上限 {MAX_IDENTIFIER_BYTES} 字节"),
        });
    }
    for ch in value.chars() {
        if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.') {
            return Err(LatencyBudgetError::InvalidIdentifier {
                field,
                detail: format!("包含非法字符“{ch}”"),
            });
        }
    }
    Ok(())
}

fn validate_non_empty_text(field: &'static str, value: &str) -> Result<(), LatencyBudgetError> {
    if value.trim().is_empty() {
        return Err(LatencyBudgetError::InvalidIdentifier {
            field,
            detail: "不能为空或仅包含空白字符".to_string(),
        });
    }
    if value.len() > MAX_IDENTIFIER_BYTES {
        return Err(LatencyBudgetError::InvalidIdentifier {
            field,
            detail: format!("长度超过上限 {MAX_IDENTIFIER_BYTES} 字节"),
        });
    }
    Ok(())
}

fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn format_fnv1a64(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{DIGEST_PREFIX}{hash:016x}")
}

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_key(out: &mut String, key: &str, is_first: bool) {
    if !is_first {
        out.push(',');
    }
    push_json_string(out, key);
    out.push(':');
}

fn push_key_str(out: &mut String, key: &str, val: &str, is_first: bool) {
    push_key(out, key, is_first);
    push_json_string(out, val);
}

fn push_key_u64(out: &mut String, key: &str, val: u64, is_first: bool) {
    push_key(out, key, is_first);
    out.push_str(&val.to_string());
}

fn push_key_bool(out: &mut String, key: &str, val: bool, is_first: bool) {
    push_key(out, key, is_first);
    out.push_str(if val { "true" } else { "false" });
}

fn push_key_f64(
    out: &mut String,
    key: &str,
    val: f64,
    is_first: bool,
) -> Result<(), LatencyBudgetError> {
    if !val.is_finite() {
        return Err(LatencyBudgetError::NonFiniteNumber { field: "json_f64" });
    }
    push_key(out, key, is_first);
    let clean = normalize_zero(val);
    out.push_str(&format!("{clean:.6}"));
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, LatencyBudgetError> {
        let b =
            self.bytes
                .get(self.pos)
                .copied()
                .ok_or_else(|| LatencyBudgetError::InvalidJson {
                    message: "意外的输入结束".to_string(),
                })?;
        self.pos += 1;
        Ok(b)
    }

    fn parse_value(&mut self) -> Result<JsonValue, LatencyBudgetError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.expect_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.expect_literal(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.expect_literal(b"null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(b) => Err(LatencyBudgetError::InvalidJson {
                message: format!("意外字符：0x{b:02x}"),
            }),
            None => Err(LatencyBudgetError::InvalidJson {
                message: "预期 JSON 值，但输入为空".to_string(),
            }),
        }
    }

    fn expect_literal(
        &mut self,
        lit: &[u8],
        val: JsonValue,
    ) -> Result<JsonValue, LatencyBudgetError> {
        for &expected in lit {
            let actual = self.next_byte()?;
            if actual != expected {
                return Err(LatencyBudgetError::InvalidJson {
                    message: "无效的字面量".to_string(),
                });
            }
        }
        Ok(val)
    }

    fn parse_object(&mut self) -> Result<JsonValue, LatencyBudgetError> {
        let _ = self.next_byte()?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next_byte()? != b':' {
                return Err(LatencyBudgetError::InvalidJson {
                    message: "对象键后缺少冒号".to_string(),
                });
            }
            let val = self.parse_value()?;
            if map.insert(key.clone(), val).is_some() {
                return Err(LatencyBudgetError::InvalidJson {
                    message: format!("对象存在重复键：{key}"),
                });
            }
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b'}' => break,
                _ => {
                    return Err(LatencyBudgetError::InvalidJson {
                        message: "对象条目后预期逗号或右花括号".to_string(),
                    });
                }
            }
        }
        Ok(JsonValue::Object(map))
    }

    fn parse_array(&mut self) -> Result<JsonValue, LatencyBudgetError> {
        let _ = self.next_byte()?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let item = self.parse_value()?;
            items.push(item);
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b']' => break,
                _ => {
                    return Err(LatencyBudgetError::InvalidJson {
                        message: "数组元素后预期逗号或右方括号".to_string(),
                    });
                }
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, LatencyBudgetError> {
        if self.next_byte()? != b'"' {
            return Err(LatencyBudgetError::InvalidJson {
                message: "字符串必须以双引号开头".to_string(),
            });
        }
        let mut raw = Vec::new();
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                if !raw.is_empty() {
                    let s =
                        std::str::from_utf8(&raw).map_err(|_| LatencyBudgetError::InvalidJson {
                            message: "字符串包含非法 UTF-8 序列".to_string(),
                        })?;
                    out.push_str(s);
                    raw.clear();
                }
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                if !raw.is_empty() {
                    let s =
                        std::str::from_utf8(&raw).map_err(|_| LatencyBudgetError::InvalidJson {
                            message: "字符串包含非法 UTF-8 序列".to_string(),
                        })?;
                    out.push_str(s);
                    raw.clear();
                }
                self.pos += 1;
                let esc = self.next_byte()?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.next_byte()? != b'\\' || self.next_byte()? != b'u' {
                                return Err(LatencyBudgetError::InvalidJson {
                                    message: "缺少低位代理转义序列".to_string(),
                                });
                            }
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(LatencyBudgetError::InvalidJson {
                                    message: "无效的低位代理码点".to_string(),
                                });
                            }
                            let combined = 0x10000
                                + ((u32::from(code) - 0xD800) << 10)
                                + (u32::from(low) - 0xDC00);
                            let ch = char::from_u32(combined).ok_or_else(|| {
                                LatencyBudgetError::InvalidJson {
                                    message: "无效的 Unicode 码点".to_string(),
                                }
                            })?;
                            out.push(ch);
                        } else {
                            let ch = char::from_u32(u32::from(code)).ok_or_else(|| {
                                LatencyBudgetError::InvalidJson {
                                    message: "无效的 Unicode 码点".to_string(),
                                }
                            })?;
                            out.push(ch);
                        }
                    }
                    _ => {
                        return Err(LatencyBudgetError::InvalidJson {
                            message: "不支持的转义字符".to_string(),
                        });
                    }
                }
            } else if b < 0x20 {
                return Err(LatencyBudgetError::InvalidJson {
                    message: "字符串包含未转义控制字符".to_string(),
                });
            } else {
                raw.push(b);
                self.pos += 1;
            }
        }
        Err(LatencyBudgetError::InvalidJson {
            message: "字符串未闭合".to_string(),
        })
    }

    fn parse_hex4(&mut self) -> Result<u16, LatencyBudgetError> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a') + 10,
                b'A'..=b'F' => u16::from(b - b'A') + 10,
                _ => {
                    return Err(LatencyBudgetError::InvalidJson {
                        message: "无效的十六进制转义字符".to_string(),
                    });
                }
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<JsonValue, LatencyBudgetError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while let Some(b'0'..=b'9') = self.peek() {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(LatencyBudgetError::InvalidJson {
                    message: "数字格式无效".to_string(),
                });
            }
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(LatencyBudgetError::InvalidJson {
                    message: "小数点后缺少数字".to_string(),
                });
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(LatencyBudgetError::InvalidJson {
                    message: "指数部分缺少数字".to_string(),
                });
            }
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| {
            LatencyBudgetError::InvalidJson {
                message: "数字编码无效".to_string(),
            }
        })?;
        Ok(JsonValue::Number(slice.to_string()))
    }
}

fn parse_json(input: &str) -> Result<JsonValue, LatencyBudgetError> {
    let mut parser = JsonParser::new(input);
    let val = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(LatencyBudgetError::InvalidJson {
            message: "JSON 末尾存在多余内容".to_string(),
        });
    }
    Ok(val)
}

fn expect_object<'a>(
    val: &'a JsonValue,
    label: &str,
) -> Result<&'a BTreeMap<String, JsonValue>, LatencyBudgetError> {
    match val {
        JsonValue::Object(map) => Ok(map),
        _ => Err(LatencyBudgetError::InvalidJson {
            message: format!("字段“{label}”必须是对象"),
        }),
    }
}

fn expect_array<'a>(
    val: &'a JsonValue,
    label: &str,
) -> Result<&'a [JsonValue], LatencyBudgetError> {
    match val {
        JsonValue::Array(items) => Ok(items.as_slice()),
        _ => Err(LatencyBudgetError::InvalidJson {
            message: format!("字段“{label}”必须是数组"),
        }),
    }
}

fn expect_string(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<String, LatencyBudgetError> {
    match obj.get(key) {
        Some(JsonValue::String(s)) => Ok(s.clone()),
        Some(_) => Err(LatencyBudgetError::InvalidJson {
            message: format!("字段“{key}”必须是字符串"),
        }),
        None => Err(LatencyBudgetError::InvalidJson {
            message: format!("缺少必填字段“{key}”"),
        }),
    }
}

fn expect_bool(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, LatencyBudgetError> {
    match obj.get(key) {
        Some(JsonValue::Bool(b)) => Ok(*b),
        Some(_) => Err(LatencyBudgetError::InvalidJson {
            message: format!("字段“{key}”必须是布尔值"),
        }),
        None => Err(LatencyBudgetError::InvalidJson {
            message: format!("缺少必填字段“{key}”"),
        }),
    }
}

fn expect_u32(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u32, LatencyBudgetError> {
    match obj.get(key) {
        Some(JsonValue::Number(raw)) => {
            raw.parse::<u32>()
                .map_err(|_| LatencyBudgetError::InvalidJson {
                    message: format!("字段“{key}”必须是有效的无符号 32 位整数：{raw}"),
                })
        }
        Some(_) => Err(LatencyBudgetError::InvalidJson {
            message: format!("字段“{key}”必须是数字"),
        }),
        None => Err(LatencyBudgetError::InvalidJson {
            message: format!("缺少必填字段“{key}”"),
        }),
    }
}

fn expect_f64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<f64, LatencyBudgetError> {
    match obj.get(key) {
        Some(JsonValue::Number(raw)) => {
            let v = raw
                .parse::<f64>()
                .map_err(|_| LatencyBudgetError::InvalidJson {
                    message: format!("字段“{key}”必须是有效的浮点数：{raw}"),
                })?;
            if !v.is_finite() {
                return Err(LatencyBudgetError::NonFiniteNumber {
                    field: "json_number",
                });
            }
            Ok(normalize_zero(v))
        }
        Some(_) => Err(LatencyBudgetError::InvalidJson {
            message: format!("字段“{key}”必须是数字"),
        }),
        None => Err(LatencyBudgetError::InvalidJson {
            message: format!("缺少必填字段“{key}”"),
        }),
    }
}

fn decode_spec_object(
    obj: &BTreeMap<String, JsonValue>,
) -> Result<AudioLatencyBudgetSpec, LatencyBudgetError> {
    let schema_version = expect_u32(obj, "schema_version")?;
    let profile_id = expect_string(obj, "profile_id")?;
    let sample_rate_hz = expect_u32(obj, "sample_rate_hz")?;
    let buffer_frames = expect_u32(obj, "buffer_frames")?;
    let observed_callback_work_us = expect_f64(obj, "observed_callback_work_us")?;

    let dev_val = obj
        .get("device_latency")
        .ok_or_else(|| LatencyBudgetError::InvalidJson {
            message: "缺少必填字段“device_latency”".to_string(),
        })?;
    let dev_obj = expect_object(dev_val, "device_latency")?;
    let device_latency = DeviceLatencyComponents {
        driver_input_frames: expect_u32(dev_obj, "driver_input_frames")?,
        driver_output_frames: expect_u32(dev_obj, "driver_output_frames")?,
        adc_conversion_frames: expect_u32(dev_obj, "adc_conversion_frames")?,
        dac_conversion_frames: expect_u32(dev_obj, "dac_conversion_frames")?,
        safety_margin_frames: expect_u32(dev_obj, "safety_margin_frames")?,
    };

    let th_val = obj
        .get("thresholds")
        .ok_or_else(|| LatencyBudgetError::InvalidJson {
            message: "缺少必填字段“thresholds”".to_string(),
        })?;
    let th_obj = expect_object(th_val, "thresholds")?;
    let thresholds = CallbackBudgetThresholds {
        elevated_pct_bps: expect_u32(th_obj, "elevated_pct_bps")?,
        critical_pct_bps: expect_u32(th_obj, "critical_pct_bps")?,
        overload_pct_bps: expect_u32(th_obj, "overload_pct_bps")?,
    };

    let stages_val = obj
        .get("pdc_stages")
        .ok_or_else(|| LatencyBudgetError::InvalidJson {
            message: "缺少必填字段“pdc_stages”".to_string(),
        })?;
    let stages_arr = expect_array(stages_val, "pdc_stages")?;
    let mut pdc_stages = Vec::with_capacity(stages_arr.len());
    for item in stages_arr {
        let stage_obj = expect_object(item, "pdc_stages[]")?;
        pdc_stages.push(PdcPluginStage {
            stage_id: expect_string(stage_obj, "stage_id")?,
            plugin_name: expect_string(stage_obj, "plugin_name")?,
            latency_frames: expect_u32(stage_obj, "latency_frames")?,
            enabled: expect_bool(stage_obj, "enabled")?,
            bypassed: expect_bool(stage_obj, "bypassed")?,
        });
    }

    let mut metadata = BTreeMap::new();
    if let Some(meta_val) = obj.get("metadata") {
        let meta_obj = expect_object(meta_val, "metadata")?;
        for (k, v) in meta_obj {
            match v {
                JsonValue::String(s) => {
                    metadata.insert(k.clone(), s.clone());
                }
                _ => {
                    return Err(LatencyBudgetError::InvalidJson {
                        message: format!("metadata 字段“{k}”的值必须是字符串"),
                    });
                }
            }
        }
    }

    Ok(AudioLatencyBudgetSpec {
        schema_version,
        profile_id,
        sample_rate_hz,
        buffer_frames,
        device_latency,
        pdc_stages,
        observed_callback_work_us,
        thresholds,
        metadata,
    })
}
