use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const STANDARD_SAMPLE_RATES_HZ: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const ALLOWED_BIT_DEPTHS: [u16; 3] = [16, 24, 32];
const REQUIRED_PLIST_KEYS: [&str; 5] = [
    "SampleRate",
    "TimeSignatureNumerator",
    "TimeSignatureDenominator",
    "FrameRate",
    "Tempo",
];
const MIN_TEMPO_BPM: f64 = 5.0;
const MAX_TEMPO_BPM: f64 = 990.0;
const MAX_TIME_SIG_NUMERATOR: u16 = 64;
const MAX_TIME_SIG_DENOMINATOR: u16 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogicFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps30Drop,
    Fps50,
    Fps5994Drop,
    Fps5994NonDrop,
    Fps60,
}

impl LogicFrameRate {
    pub fn rational(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1_001),
            Self::Fps30 | Self::Fps30Drop => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Drop | Self::Fps5994NonDrop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(
            self,
            Self::Fps2997Drop | Self::Fps30Drop | Self::Fps5994Drop
        )
    }

    pub fn is_pull_down(self) -> bool {
        matches!(
            self,
            Self::Fps23976
                | Self::Fps2997Drop
                | Self::Fps2997NonDrop
                | Self::Fps5994Drop
                | Self::Fps5994NonDrop
        )
    }

    pub fn canonical_label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps2997Drop => "29.97d",
            Self::Fps2997NonDrop => "29.97nd",
            Self::Fps30 => "30",
            Self::Fps30Drop => "30d",
            Self::Fps50 => "50",
            Self::Fps5994Drop => "59.94d",
            Self::Fps5994NonDrop => "59.94nd",
            Self::Fps60 => "60",
        }
    }

    pub fn as_f64(self) -> f64 {
        let (num, den) = self.rational();
        num as f64 / den as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicTimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl LogicTimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, PlistValidationError> {
        if !is_valid_time_signature(numerator, denominator) {
            return Err(PlistValidationError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectInfoPlist {
    pub bundle_path: String,
    pub plist_version: String,
    pub sample_rate_hz: u32,
    pub time_signature: LogicTimeSignature,
    pub frame_rate: LogicFrameRate,
    pub tempo_bpm: f64,
    pub bit_depth: u16,
    pub surround_format: Option<String>,
    pub required_keys_present: BTreeSet<String>,
    pub extra_keys: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlistMetaSpec {
    pub allowed_sample_rates_hz: BTreeSet<u32>,
    pub allowed_bit_depths: BTreeSet<u16>,
    pub max_numerator: u16,
    pub max_denominator: u16,
    pub min_tempo_bpm: f64,
    pub max_tempo_bpm: f64,
    pub allow_pull_down_frame_rates: bool,
    pub require_standard_keys: bool,
    pub warn_unknown_extra_keys: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFinding {
    pub field: String,
    pub severity: ValidationSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationReport {
    pub is_valid: bool,
    pub findings: Vec<ValidationFinding>,
    pub error_count: usize,
    pub warning_count: usize,
    pub normalized_sample_rate_hz: u32,
    pub normalized_frame_rate_label: String,
    pub samples_per_frame_approx: f64,
    pub beat_duration_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlistValidationError {
    EmptyBundlePath,
    InvalidBundleExtension(String),
    UnsafeBundlePath(String),
    MissingRequiredKey(String),
    InvalidSampleRate(String),
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidTimeSignatureField(String),
    InvalidFrameRateToken(String),
    InvalidTempo(String),
    InvalidBitDepth(String),
    EmptyKeyName,
}

impl fmt::Display for PlistValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBundlePath => write!(f, "工程包路径不能为空"),
            Self::InvalidBundleExtension(path) => {
                write!(f, "工程包路径必须以 .logicx 结尾：{path}")
            }
            Self::UnsafeBundlePath(path) => {
                write!(f, "工程包路径包含非法遍历或空字节：{path}")
            }
            Self::MissingRequiredKey(key) => {
                write!(f, "属性表缺少必需字段：{key}")
            }
            Self::InvalidSampleRate(raw) => {
                write!(f, "采样率数值无法解析或超出范围：{raw}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号配置非法：{numerator}/{denominator}")
            }
            Self::InvalidTimeSignatureField(raw) => {
                write!(f, "拍号字段无法解析：{raw}")
            }
            Self::InvalidFrameRateToken(raw) => {
                write!(f, "帧率标识无法识别：{raw}")
            }
            Self::InvalidTempo(raw) => {
                write!(f, "速度值无法解析或超出范围：{raw}")
            }
            Self::InvalidBitDepth(raw) => {
                write!(f, "位深数值无法解析或不受支持：{raw}")
            }
            Self::EmptyKeyName => write!(f, "属性表存在空键名"),
        }
    }
}

impl std::error::Error for PlistValidationError {}

pub fn build_default_plist_meta_spec() -> PlistMetaSpec {
    let mut allowed_sample_rates_hz = BTreeSet::new();
    for rate in STANDARD_SAMPLE_RATES_HZ {
        allowed_sample_rates_hz.insert(rate);
    }
    let mut allowed_bit_depths = BTreeSet::new();
    for depth in ALLOWED_BIT_DEPTHS {
        allowed_bit_depths.insert(depth);
    }
    PlistMetaSpec {
        allowed_sample_rates_hz,
        allowed_bit_depths,
        max_numerator: MAX_TIME_SIG_NUMERATOR,
        max_denominator: MAX_TIME_SIG_DENOMINATOR,
        min_tempo_bpm: MIN_TEMPO_BPM,
        max_tempo_bpm: MAX_TEMPO_BPM,
        allow_pull_down_frame_rates: true,
        require_standard_keys: true,
        warn_unknown_extra_keys: true,
    }
}

pub fn standard_required_keys() -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for key in REQUIRED_PLIST_KEYS {
        keys.insert(key.to_string());
    }
    keys
}

pub fn extract_missing_required_keys(present: &BTreeSet<String>) -> BTreeSet<String> {
    let mut missing = BTreeSet::new();
    for key in REQUIRED_PLIST_KEYS {
        if !present.contains(key) {
            missing.insert(key.to_string());
        }
    }
    missing
}

pub fn is_valid_time_signature(numerator: u16, denominator: u16) -> bool {
    let numerator_ok = (1..=MAX_TIME_SIG_NUMERATOR).contains(&numerator);
    let denominator_ok = denominator >= 1
        && denominator <= MAX_TIME_SIG_DENOMINATOR
        && denominator.is_power_of_two();
    numerator_ok && denominator_ok
}

pub fn format_time_signature(ts: &LogicTimeSignature) -> String {
    format!("{}/{}", ts.numerator, ts.denominator)
}

pub fn parse_frame_rate_token(raw: &str) -> Result<LogicFrameRate, PlistValidationError> {
    let normalized = raw.trim().to_ascii_lowercase().replace([' ', '_'], "");
    match normalized.as_str() {
        "23.976" | "23.98" | "23976" | "23.976fps" | "23.98fps" => Ok(LogicFrameRate::Fps23976),
        "24" | "24.0" | "24.00" | "24fps" => Ok(LogicFrameRate::Fps24),
        "25" | "25.0" | "25.00" | "25fps" => Ok(LogicFrameRate::Fps25),
        "29.97d" | "29.97df" | "29.97drop" | "29.97fpsdf" => Ok(LogicFrameRate::Fps2997Drop),
        "29.97" | "29.97nd" | "29.97ndf" | "29.97nondrop" | "29.97fps" => {
            Ok(LogicFrameRate::Fps2997NonDrop)
        }
        "30" | "30.0" | "30.00" | "30nd" | "30ndf" | "30fps" => Ok(LogicFrameRate::Fps30),
        "30d" | "30df" | "30drop" => Ok(LogicFrameRate::Fps30Drop),
        "50" | "50.0" | "50.00" | "50fps" => Ok(LogicFrameRate::Fps50),
        "59.94d" | "59.94df" | "59.94drop" => Ok(LogicFrameRate::Fps5994Drop),
        "59.94" | "59.94nd" | "59.94ndf" | "59.94nondrop" | "59.94fps" => {
            Ok(LogicFrameRate::Fps5994NonDrop)
        }
        "60" | "60.0" | "60.00" | "60fps" => Ok(LogicFrameRate::Fps60),
        _ => Err(PlistValidationError::InvalidFrameRateToken(raw.to_string())),
    }
}

pub fn compute_samples_per_frame(
    sample_rate_hz: u32,
    frame_rate: LogicFrameRate,
) -> Result<f64, PlistValidationError> {
    if sample_rate_hz == 0 {
        return Err(PlistValidationError::InvalidSampleRate(
            sample_rate_hz.to_string(),
        ));
    }
    let (num, den) = frame_rate.rational();
    Ok((sample_rate_hz as f64) * (den as f64) / (num as f64))
}

pub fn compute_beat_duration_ms(
    tempo_bpm: f64,
    denominator: u16,
) -> Result<f64, PlistValidationError> {
    if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
        return Err(PlistValidationError::InvalidTempo(tempo_bpm.to_string()));
    }
    if denominator == 0 || !denominator.is_power_of_two() || denominator > MAX_TIME_SIG_DENOMINATOR
    {
        return Err(PlistValidationError::InvalidTimeSignature {
            numerator: 1,
            denominator,
        });
    }
    let quarter_ms = 60_000.0 / tempo_bpm;
    Ok(quarter_ms * (4.0 / denominator as f64))
}

pub fn validate_bundle_path(path: &str) -> Result<(), PlistValidationError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(PlistValidationError::EmptyBundlePath);
    }
    if trimmed.contains('\0') || trimmed.split(['/', '\\']).any(|seg| seg == "..") {
        return Err(PlistValidationError::UnsafeBundlePath(path.to_string()));
    }
    if !trimmed.to_ascii_lowercase().ends_with(".logicx") {
        return Err(PlistValidationError::InvalidBundleExtension(
            path.to_string(),
        ));
    }
    Ok(())
}

pub fn parse_logic_plist_entries(
    entries: &BTreeMap<String, String>,
) -> Result<ProjectInfoPlist, PlistValidationError> {
    for key in entries.keys() {
        if key.trim().is_empty() {
            return Err(PlistValidationError::EmptyKeyName);
        }
    }

    let mut required_keys_present = BTreeSet::new();
    for key in REQUIRED_PLIST_KEYS {
        if entries.contains_key(key) {
            required_keys_present.insert(key.to_string());
        } else {
            return Err(PlistValidationError::MissingRequiredKey(key.to_string()));
        }
    }

    let sample_rate_raw = entries
        .get("SampleRate")
        .map(String::as_str)
        .ok_or_else(|| PlistValidationError::MissingRequiredKey("SampleRate".to_string()))?;
    let sample_rate_hz = sample_rate_raw
        .trim()
        .parse::<u32>()
        .map_err(|_| PlistValidationError::InvalidSampleRate(sample_rate_raw.to_string()))?;
    if sample_rate_hz == 0 {
        return Err(PlistValidationError::InvalidSampleRate(
            sample_rate_raw.to_string(),
        ));
    }

    let num_raw = entries
        .get("TimeSignatureNumerator")
        .map(String::as_str)
        .ok_or_else(|| {
            PlistValidationError::MissingRequiredKey("TimeSignatureNumerator".to_string())
        })?;
    let den_raw = entries
        .get("TimeSignatureDenominator")
        .map(String::as_str)
        .ok_or_else(|| {
            PlistValidationError::MissingRequiredKey("TimeSignatureDenominator".to_string())
        })?;
    let numerator = num_raw
        .trim()
        .parse::<u16>()
        .map_err(|_| PlistValidationError::InvalidTimeSignatureField(num_raw.to_string()))?;
    let denominator = den_raw
        .trim()
        .parse::<u16>()
        .map_err(|_| PlistValidationError::InvalidTimeSignatureField(den_raw.to_string()))?;
    let time_signature = LogicTimeSignature::new(numerator, denominator)?;

    let frame_rate_raw = entries
        .get("FrameRate")
        .map(String::as_str)
        .ok_or_else(|| PlistValidationError::MissingRequiredKey("FrameRate".to_string()))?;
    let frame_rate = parse_frame_rate_token(frame_rate_raw)?;

    let tempo_raw = entries
        .get("Tempo")
        .map(String::as_str)
        .ok_or_else(|| PlistValidationError::MissingRequiredKey("Tempo".to_string()))?;
    let tempo_bpm = tempo_raw
        .trim()
        .parse::<f64>()
        .map_err(|_| PlistValidationError::InvalidTempo(tempo_raw.to_string()))?;
    if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
        return Err(PlistValidationError::InvalidTempo(tempo_raw.to_string()));
    }

    let bit_depth = match entries.get("BitDepth") {
        Some(raw) => {
            let parsed = raw
                .trim()
                .parse::<u16>()
                .map_err(|_| PlistValidationError::InvalidBitDepth(raw.to_string()))?;
            if !ALLOWED_BIT_DEPTHS.contains(&parsed) {
                return Err(PlistValidationError::InvalidBitDepth(raw.to_string()));
            }
            parsed
        }
        None => 24,
    };

    let bundle_path = entries
        .get("BundlePath")
        .cloned()
        .unwrap_or_else(|| "Untitled.logicx".to_string());
    validate_bundle_path(&bundle_path)?;

    let plist_version = entries
        .get("PlistVersion")
        .cloned()
        .unwrap_or_else(|| "1.0".to_string());

    let surround_format = entries.get("SurroundFormat").cloned();

    let mut known_keys = standard_required_keys();
    for opt_key in ["BitDepth", "BundlePath", "PlistVersion", "SurroundFormat"] {
        known_keys.insert(opt_key.to_string());
    }
    let mut extra_keys = BTreeMap::new();
    for (k, v) in entries {
        if !known_keys.contains(k) {
            extra_keys.insert(k.clone(), v.clone());
        }
    }

    Ok(ProjectInfoPlist {
        bundle_path,
        plist_version,
        sample_rate_hz,
        time_signature,
        frame_rate,
        tempo_bpm,
        bit_depth,
        surround_format,
        required_keys_present,
        extra_keys,
    })
}

pub fn validate_project_info(info: &ProjectInfoPlist, spec: &PlistMetaSpec) -> ValidationReport {
    let mut findings = Vec::new();

    if let Err(err) = validate_bundle_path(&info.bundle_path) {
        findings.push(ValidationFinding {
            field: "BundlePath".to_string(),
            severity: ValidationSeverity::Error,
            message: err.to_string(),
        });
    }

    if info.plist_version.trim().is_empty() {
        findings.push(ValidationFinding {
            field: "PlistVersion".to_string(),
            severity: ValidationSeverity::Warning,
            message: "属性表版本号为空，建议使用 1.0".to_string(),
        });
    }

    if spec.require_standard_keys {
        for missing in extract_missing_required_keys(&info.required_keys_present) {
            findings.push(ValidationFinding {
                field: missing.clone(),
                severity: ValidationSeverity::Error,
                message: format!("属性表缺少必需字段：{missing}"),
            });
        }
    }

    if !spec.allowed_sample_rates_hz.contains(&info.sample_rate_hz) {
        findings.push(ValidationFinding {
            field: "SampleRate".to_string(),
            severity: ValidationSeverity::Error,
            message: format!("采样率 {} Hz 不在允许清单内", info.sample_rate_hz),
        });
    }

    if !spec.allowed_bit_depths.contains(&info.bit_depth) {
        findings.push(ValidationFinding {
            field: "BitDepth".to_string(),
            severity: ValidationSeverity::Error,
            message: format!("位深 {} bit 不在允许清单内", info.bit_depth),
        });
    }

    let num = info.time_signature.numerator;
    let den = info.time_signature.denominator;
    if num == 0 || num > spec.max_numerator {
        findings.push(ValidationFinding {
            field: "TimeSignatureNumerator".to_string(),
            severity: ValidationSeverity::Error,
            message: format!("拍号分子 {num} 超出允许范围 1..={}", spec.max_numerator),
        });
    }
    if den == 0 || den > spec.max_denominator || !den.is_power_of_two() {
        findings.push(ValidationFinding {
            field: "TimeSignatureDenominator".to_string(),
            severity: ValidationSeverity::Error,
            message: format!(
                "拍号分母 {den} 必须为 1..={} 内的 2 的幂次",
                spec.max_denominator
            ),
        });
    }

    if !spec.allow_pull_down_frame_rates && info.frame_rate.is_pull_down() {
        findings.push(ValidationFinding {
            field: "FrameRate".to_string(),
            severity: ValidationSeverity::Error,
            message: format!(
                "当前规范禁止下拉帧率：{}",
                info.frame_rate.canonical_label()
            ),
        });
    }

    if info.frame_rate == LogicFrameRate::Fps30Drop {
        findings.push(ValidationFinding {
            field: "FrameRate".to_string(),
            severity: ValidationSeverity::Warning,
            message: "检测到非标准 30d 丢帧标识，建议核实是否为 29.97d".to_string(),
        });
    }

    if !info.tempo_bpm.is_finite()
        || info.tempo_bpm < spec.min_tempo_bpm
        || info.tempo_bpm > spec.max_tempo_bpm
    {
        findings.push(ValidationFinding {
            field: "Tempo".to_string(),
            severity: ValidationSeverity::Error,
            message: format!(
                "速度 {} BPM 超出允许范围 {}..={}",
                info.tempo_bpm, spec.min_tempo_bpm, spec.max_tempo_bpm
            ),
        });
    }

    if spec.warn_unknown_extra_keys {
        for key in info.extra_keys.keys() {
            if key.trim().is_empty() {
                findings.push(ValidationFinding {
                    field: "ExtraKeys".to_string(),
                    severity: ValidationSeverity::Error,
                    message: "扩展属性表中存在空键名".to_string(),
                });
            } else {
                findings.push(ValidationFinding {
                    field: key.clone(),
                    severity: ValidationSeverity::Warning,
                    message: format!("发现未纳入标准规范的扩展字段：{key}"),
                });
            }
        }
    }

    let error_count = findings
        .iter()
        .filter(|item| item.severity == ValidationSeverity::Error)
        .count();
    let warning_count = findings
        .iter()
        .filter(|item| item.severity == ValidationSeverity::Warning)
        .count();

    let samples_per_frame_approx =
        compute_samples_per_frame(info.sample_rate_hz, info.frame_rate).unwrap_or(0.0);
    let beat_duration_ms =
        compute_beat_duration_ms(info.tempo_bpm, info.time_signature.denominator).unwrap_or(0.0);

    ValidationReport {
        is_valid: error_count == 0,
        findings,
        error_count,
        warning_count,
        normalized_sample_rate_hz: info.sample_rate_hz,
        normalized_frame_rate_label: info.frame_rate.canonical_label().to_string(),
        samples_per_frame_approx,
        beat_duration_ms,
    }
}

pub fn diff_project_info_meta(
    expected: &ProjectInfoPlist,
    actual: &ProjectInfoPlist,
) -> BTreeMap<String, (String, String)> {
    let mut diffs = BTreeMap::new();
    if expected.sample_rate_hz != actual.sample_rate_hz {
        diffs.insert(
            "SampleRate".to_string(),
            (
                expected.sample_rate_hz.to_string(),
                actual.sample_rate_hz.to_string(),
            ),
        );
    }
    if expected.time_signature != actual.time_signature {
        diffs.insert(
            "TimeSignature".to_string(),
            (
                format_time_signature(&expected.time_signature),
                format_time_signature(&actual.time_signature),
            ),
        );
    }
    if expected.frame_rate != actual.frame_rate {
        diffs.insert(
            "FrameRate".to_string(),
            (
                expected.frame_rate.canonical_label().to_string(),
                actual.frame_rate.canonical_label().to_string(),
            ),
        );
    }
    if (expected.tempo_bpm - actual.tempo_bpm).abs() > 1e-6 {
        diffs.insert(
            "Tempo".to_string(),
            (
                format!("{:.3}", expected.tempo_bpm),
                format!("{:.3}", actual.tempo_bpm),
            ),
        );
    }
    if expected.bit_depth != actual.bit_depth {
        diffs.insert(
            "BitDepth".to_string(),
            (expected.bit_depth.to_string(), actual.bit_depth.to_string()),
        );
    }
    diffs
}

#[cfg(test)]
mod tests;
