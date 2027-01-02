use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SUPPORTED_FORMAT_VERSION: u32 = 1000;
const MAX_SUPPORTED_FORMAT_VERSION: u32 = 1199;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_TIME_SIG_NUMERATOR: u16 = 1;
const MAX_TIME_SIG_NUMERATOR: u16 = 64;
const MAX_AUDIO_REFERENCES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicPlistError {
    EmptyField {
        field: String,
    },
    UnsupportedMetadataVersion {
        found: u32,
        min_supported: u32,
        max_supported: u32,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
        reason: String,
    },
    InvalidTempo {
        bpm_display: String,
    },
    InvalidPathTraversal {
        path: String,
    },
    AbsoluteAudioPath {
        path: String,
    },
    UnsupportedAudioFormat {
        path: String,
        extension: String,
    },
    DuplicateAudioReference {
        path: String,
    },
    MissingBundledAudio {
        paths: Vec<String>,
    },
    AudioReferenceLimitExceeded {
        count: usize,
        max: usize,
    },
    InvalidPlistKeyValue {
        key: String,
        reason: String,
    },
}

impl fmt::Display for LogicPlistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => {
                write!(f, "必填字段为空：{field}")
            }
            Self::UnsupportedMetadataVersion {
                found,
                min_supported,
                max_supported,
            } => {
                write!(
                    f,
                    "不支持的元数据版本号 {found}，允许范围为 {min_supported}..={max_supported}"
                )
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的采样率：{sample_rate_hz} Hz")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
                reason,
            } => {
                write!(f, "非法拍号 {numerator}/{denominator}：{reason}")
            }
            Self::InvalidTempo { bpm_display } => {
                write!(
                    f,
                    "非法速度值 {bpm_display} BPM，允许范围为 {MIN_TEMPO_BPM}..={MAX_TEMPO_BPM}"
                )
            }
            Self::InvalidPathTraversal { path } => {
                write!(f, "音频路径包含非法跳转或分隔符：{path}")
            }
            Self::AbsoluteAudioPath { path } => {
                write!(f, "打包音频引用必须使用相对路径：{path}")
            }
            Self::UnsupportedAudioFormat { path, extension } => {
                write!(f, "不支持的音频格式（扩展名 {extension}）：{path}")
            }
            Self::DuplicateAudioReference { path } => {
                write!(f, "存在重复的音频引用路径：{path}")
            }
            Self::MissingBundledAudio { paths } => {
                write!(f, "缺少必需的打包音频文件：{}", paths.join(", "))
            }
            Self::AudioReferenceLimitExceeded { count, max } => {
                write!(f, "音频引用数量 {count} 超过上限 {max}")
            }
            Self::InvalidPlistKeyValue { key, reason } => {
                write!(f, "元数据键 {key} 的值无效：{reason}")
            }
        }
    }
}

impl std::error::Error for LogicPlistError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogicProjectVariant {
    Package,
    LegacyFolder,
    Alternative,
}

impl LogicProjectVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Package => "logicx_package",
            Self::LegacyFolder => "legacy_folder",
            Self::Alternative => "alternative",
        }
    }

    pub fn from_label(raw: &str) -> Result<Self, LogicPlistError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "logicx_package" | "package" | "logicx" => Ok(Self::Package),
            "legacy_folder" | "legacy" | "folder" | "logic" => Ok(Self::LegacyFolder),
            "alternative" | "alt" => Ok(Self::Alternative),
            _ => Err(LogicPlistError::InvalidPlistKeyValue {
                key: String::from("ProjectVariant"),
                reason: format!("未知项目形态：{raw}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogicMetadataTier {
    LogicProX,
    LogicPro11,
}

impl LogicMetadataTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LogicProX => "logic_pro_x",
            Self::LogicPro11 => "logic_pro_11",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogicMetadataVersion {
    pub major: u32,
    pub minor: u32,
    pub format_code: u32,
}

impl LogicMetadataVersion {
    pub fn new(major: u32, minor: u32, format_code: u32) -> Result<Self, LogicPlistError> {
        let version = Self {
            major,
            minor,
            format_code,
        };
        version.validate()?;
        Ok(version)
    }

    pub fn validate(&self) -> Result<(), LogicPlistError> {
        if !(MIN_SUPPORTED_FORMAT_VERSION..=MAX_SUPPORTED_FORMAT_VERSION)
            .contains(&self.format_code)
        {
            return Err(LogicPlistError::UnsupportedMetadataVersion {
                found: self.format_code,
                min_supported: MIN_SUPPORTED_FORMAT_VERSION,
                max_supported: MAX_SUPPORTED_FORMAT_VERSION,
            });
        }
        if self.major != 10 && self.major != 11 {
            return Err(LogicPlistError::UnsupportedMetadataVersion {
                found: self.format_code,
                min_supported: MIN_SUPPORTED_FORMAT_VERSION,
                max_supported: MAX_SUPPORTED_FORMAT_VERSION,
            });
        }
        let expected_major = self.format_code / 100;
        if expected_major != self.major {
            return Err(LogicPlistError::InvalidPlistKeyValue {
                key: String::from("FormatVersion"),
                reason: format!(
                    "主版本 {} 与格式代码 {} 不一致",
                    self.major, self.format_code
                ),
            });
        }
        Ok(())
    }

    pub fn tier(self) -> LogicMetadataTier {
        if self.major >= 11 {
            LogicMetadataTier::LogicPro11
        } else {
            LogicMetadataTier::LogicProX
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, LogicPlistError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(LogicPlistError::EmptyField {
                field: String::from("FormatVersion"),
            });
        }
        let format_code =
            trimmed
                .parse::<u32>()
                .map_err(|_| LogicPlistError::InvalidPlistKeyValue {
                    key: String::from("FormatVersion"),
                    reason: format!("无法解析为正整数：{trimmed}"),
                })?;
        let major = format_code / 100;
        let minor = format_code % 100;
        Self::new(major, minor, format_code)
    }

    pub fn format_code_string(self) -> String {
        self.format_code.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogicSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl LogicSampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, LogicPlistError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            _ => Err(LogicPlistError::UnsupportedSampleRate { sample_rate_hz: hz }),
        }
    }

    pub fn parse_plist_value(raw: &str) -> Result<Self, LogicPlistError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(LogicPlistError::EmptyField {
                field: String::from("SampleRate"),
            });
        }
        let hz = trimmed
            .parse::<u32>()
            .map_err(|_| LogicPlistError::InvalidPlistKeyValue {
                key: String::from("SampleRate"),
                reason: format!("无法解析采样率整数：{trimmed}"),
            })?;
        Self::from_hz(hz)
    }

    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn is_high_resolution(self) -> bool {
        self.as_hz() > 48_000
    }

    pub fn is_multiple_of_44100(self) -> bool {
        self.as_hz().is_multiple_of(44_100)
    }

    pub fn is_multiple_of_48000(self) -> bool {
        self.as_hz().is_multiple_of(48_000)
    }

    pub fn nyquist_hz(self) -> u32 {
        self.as_hz() / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogicTimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl LogicTimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, LogicPlistError> {
        if !(MIN_TIME_SIG_NUMERATOR..=MAX_TIME_SIG_NUMERATOR).contains(&numerator) {
            return Err(LogicPlistError::InvalidTimeSignature {
                numerator,
                denominator,
                reason: format!(
                    "分子必须在 {MIN_TIME_SIG_NUMERATOR}..={MAX_TIME_SIG_NUMERATOR} 范围内"
                ),
            });
        }
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(LogicPlistError::InvalidTimeSignature {
                numerator,
                denominator,
                reason: String::from("分母必须为 1、2、4、8、16 或 32"),
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn parse_plist_value(raw: &str) -> Result<Self, LogicPlistError> {
        let trimmed = raw.trim();
        let Some((num_raw, den_raw)) = trimmed.split_once('/') else {
            return Err(LogicPlistError::InvalidPlistKeyValue {
                key: String::from("TimeSignature"),
                reason: format!("缺少斜杠分隔符：{trimmed}"),
            });
        };
        let numerator =
            num_raw
                .trim()
                .parse::<u16>()
                .map_err(|_| LogicPlistError::InvalidPlistKeyValue {
                    key: String::from("TimeSignature"),
                    reason: format!("分子无法解析：{num_raw}"),
                })?;
        let denominator =
            den_raw
                .trim()
                .parse::<u16>()
                .map_err(|_| LogicPlistError::InvalidPlistKeyValue {
                    key: String::from("TimeSignature"),
                    reason: format!("分母无法解析：{den_raw}"),
                })?;
        Self::new(numerator, denominator)
    }

    pub fn is_compound(self) -> bool {
        self.numerator >= 6 && self.numerator.is_multiple_of(3) && self.denominator >= 8
    }

    pub fn quarter_notes_per_bar(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }

    pub fn canonical_label(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BundledAudioFormat {
    Wav,
    Aiff,
    Caf,
    Flac,
    Mp3,
    Aac,
}

impl BundledAudioFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim().to_ascii_lowercase().as_str() {
            "wav" | "wave" => Some(Self::Wav),
            "aif" | "aiff" => Some(Self::Aiff),
            "caf" => Some(Self::Caf),
            "flac" => Some(Self::Flac),
            "mp3" => Some(Self::Mp3),
            "aac" | "m4a" => Some(Self::Aac),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Aiff => "aiff",
            Self::Caf => "caf",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::Aac => "m4a",
        }
    }

    pub fn is_lossless(self) -> bool {
        matches!(self, Self::Wav | Self::Aiff | Self::Caf | Self::Flac)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundledAudioRef {
    pub relative_path: String,
    pub format: BundledAudioFormat,
    pub byte_size: u64,
    pub checksum_hex: Option<String>,
    pub required: bool,
}

impl BundledAudioRef {
    pub fn new(
        relative_path: String,
        byte_size: u64,
        checksum_hex: Option<String>,
        required: bool,
    ) -> Result<Self, LogicPlistError> {
        let format = validate_relative_audio_path(&relative_path)?;
        if let Some(ref digest) = checksum_hex {
            let trimmed = digest.trim();
            if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(LogicPlistError::InvalidPlistKeyValue {
                    key: String::from("AudioChecksum"),
                    reason: format!("校验和必须为非空十六进制字符串：{digest}"),
                });
            }
        }
        Ok(Self {
            relative_path,
            format,
            byte_size,
            checksum_hex,
            required,
        })
    }

    pub fn validate(&self) -> Result<(), LogicPlistError> {
        let detected = validate_relative_audio_path(&self.relative_path)?;
        if detected != self.format {
            return Err(LogicPlistError::UnsupportedAudioFormat {
                path: self.relative_path.clone(),
                extension: String::from(self.format.extension()),
            });
        }
        if let Some(ref digest) = self.checksum_hex {
            let trimmed = digest.trim();
            if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(LogicPlistError::InvalidPlistKeyValue {
                    key: String::from("AudioChecksum"),
                    reason: format!("校验和必须为非空十六进制字符串：{digest}"),
                });
            }
        }
        Ok(())
    }
}

fn validate_relative_audio_path(path: &str) -> Result<BundledAudioFormat, LogicPlistError> {
    if path.trim().is_empty() {
        return Err(LogicPlistError::EmptyField {
            field: String::from("AudioReferencePath"),
        });
    }
    if path.starts_with('/') {
        return Err(LogicPlistError::AbsoluteAudioPath {
            path: String::from(path),
        });
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(LogicPlistError::AbsoluteAudioPath {
            path: String::from(path),
        });
    }
    if path.contains('\\') || path.contains('\0') {
        return Err(LogicPlistError::InvalidPathTraversal {
            path: String::from(path),
        });
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(LogicPlistError::InvalidPathTraversal {
                path: String::from(path),
            });
        }
    }
    let filename = path.rsplit('/').next().unwrap_or(path);
    let Some((_, ext)) = filename.rsplit_once('.') else {
        return Err(LogicPlistError::UnsupportedAudioFormat {
            path: String::from(path),
            extension: String::new(),
        });
    };
    BundledAudioFormat::from_extension(ext).ok_or_else(|| LogicPlistError::UnsupportedAudioFormat {
        path: String::from(path),
        extension: String::from(ext),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundledAudioAudit {
    pub total_references: usize,
    pub total_bytes: u64,
    pub format_counts: BTreeMap<String, usize>,
    pub missing_required: BTreeSet<String>,
    pub missing_optional: BTreeSet<String>,
    pub unreferenced_bundled_files: BTreeSet<String>,
}

impl BundledAudioAudit {
    pub fn is_complete(&self) -> bool {
        self.missing_required.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogicPlistProjectSpec {
    pub project_name: String,
    pub variant: LogicProjectVariant,
    pub metadata_version: LogicMetadataVersion,
    pub sample_rate: LogicSampleRate,
    pub time_signature: LogicTimeSignature,
    pub tempo_bpm: f64,
    pub active_alternative: String,
    pub has_assets_audio: bool,
    pub audio_references: Vec<BundledAudioRef>,
    pub extra_keys: BTreeMap<String, String>,
}

impl LogicPlistProjectSpec {
    pub fn validate(&self) -> Result<(), LogicPlistError> {
        if self.project_name.trim().is_empty() {
            return Err(LogicPlistError::EmptyField {
                field: String::from("ProjectName"),
            });
        }
        if self.active_alternative.trim().is_empty() {
            return Err(LogicPlistError::EmptyField {
                field: String::from("ActiveAlternative"),
            });
        }
        self.metadata_version.validate()?;
        if !self.tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&self.tempo_bpm)
        {
            return Err(LogicPlistError::InvalidTempo {
                bpm_display: format!("{:.2}", self.tempo_bpm),
            });
        }
        if self.audio_references.len() > MAX_AUDIO_REFERENCES {
            return Err(LogicPlistError::AudioReferenceLimitExceeded {
                count: self.audio_references.len(),
                max: MAX_AUDIO_REFERENCES,
            });
        }
        let mut seen_paths = BTreeSet::new();
        for audio_ref in &self.audio_references {
            audio_ref.validate()?;
            if !seen_paths.insert(audio_ref.relative_path.as_str()) {
                return Err(LogicPlistError::DuplicateAudioReference {
                    path: audio_ref.relative_path.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn audit_bundled_audio(
        &self,
        present_files: &BTreeSet<String>,
    ) -> Result<BundledAudioAudit, LogicPlistError> {
        self.validate()?;
        let mut total_bytes: u64 = 0;
        let mut format_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut missing_required: BTreeSet<String> = BTreeSet::new();
        let mut missing_optional: BTreeSet<String> = BTreeSet::new();
        let mut referenced_paths: BTreeSet<String> = BTreeSet::new();

        for audio_ref in &self.audio_references {
            total_bytes = total_bytes.saturating_add(audio_ref.byte_size);
            let ext_key = String::from(audio_ref.format.extension());
            *format_counts.entry(ext_key).or_insert(0) += 1;
            referenced_paths.insert(audio_ref.relative_path.clone());
            if !present_files.contains(&audio_ref.relative_path) {
                if audio_ref.required {
                    missing_required.insert(audio_ref.relative_path.clone());
                } else {
                    missing_optional.insert(audio_ref.relative_path.clone());
                }
            }
        }

        let mut unreferenced_bundled_files = BTreeSet::new();
        for present in present_files {
            if !referenced_paths.contains(present) {
                unreferenced_bundled_files.insert(present.clone());
            }
        }

        Ok(BundledAudioAudit {
            total_references: self.audio_references.len(),
            total_bytes,
            format_counts,
            missing_required,
            missing_optional,
            unreferenced_bundled_files,
        })
    }

    pub fn require_complete_audio(
        &self,
        present_files: &BTreeSet<String>,
    ) -> Result<BundledAudioAudit, LogicPlistError> {
        let audit = self.audit_bundled_audio(present_files)?;
        if !audit.is_complete() {
            let paths = audit.missing_required.iter().cloned().collect::<Vec<_>>();
            return Err(LogicPlistError::MissingBundledAudio { paths });
        }
        Ok(audit)
    }

    pub fn from_plist_entries(
        entries: &BTreeMap<String, String>,
        audio_references: Vec<BundledAudioRef>,
    ) -> Result<Self, LogicPlistError> {
        let project_name = require_entry(entries, "ProjectName")?;
        let variant = match entries.get("ProjectVariant") {
            Some(v) => LogicProjectVariant::from_label(v)?,
            None => LogicProjectVariant::Package,
        };
        let format_raw = require_entry(entries, "FormatVersion")?;
        let metadata_version = LogicMetadataVersion::parse_code(&format_raw)?;
        let sample_rate_raw = require_entry(entries, "SampleRate")?;
        let sample_rate = LogicSampleRate::parse_plist_value(&sample_rate_raw)?;
        let time_sig_raw = require_entry(entries, "TimeSignature")?;
        let time_signature = LogicTimeSignature::parse_plist_value(&time_sig_raw)?;
        let tempo_raw = require_entry(entries, "TempoBPM")?;
        let tempo_bpm =
            tempo_raw
                .trim()
                .parse::<f64>()
                .map_err(|_| LogicPlistError::InvalidPlistKeyValue {
                    key: String::from("TempoBPM"),
                    reason: format!("无法解析为浮点速度值：{tempo_raw}"),
                })?;
        let active_alternative = entries
            .get("ActiveAlternative")
            .cloned()
            .unwrap_or_else(|| String::from("000"));
        let has_assets_audio = match entries.get("HasAssetsAudio") {
            Some(raw) => match raw.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" => true,
                "false" | "0" | "no" => false,
                _ => {
                    return Err(LogicPlistError::InvalidPlistKeyValue {
                        key: String::from("HasAssetsAudio"),
                        reason: format!("布尔值无效：{raw}"),
                    });
                }
            },
            None => !audio_references.is_empty(),
        };

        let known_keys: BTreeSet<&str> = [
            "ProjectName",
            "ProjectVariant",
            "FormatVersion",
            "SampleRate",
            "TimeSignature",
            "TempoBPM",
            "ActiveAlternative",
            "HasAssetsAudio",
        ]
        .into_iter()
        .collect();

        let mut extra_keys = BTreeMap::new();
        for (k, v) in entries {
            if !known_keys.contains(k.as_str()) {
                extra_keys.insert(k.clone(), v.clone());
            }
        }

        let spec = Self {
            project_name,
            variant,
            metadata_version,
            sample_rate,
            time_signature,
            tempo_bpm,
            active_alternative,
            has_assets_audio,
            audio_references,
            extra_keys,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn to_plist_entries(&self) -> BTreeMap<String, String> {
        let mut entries = self.extra_keys.clone();
        entries.insert(String::from("ProjectName"), self.project_name.clone());
        entries.insert(
            String::from("ProjectVariant"),
            String::from(self.variant.as_str()),
        );
        entries.insert(
            String::from("FormatVersion"),
            self.metadata_version.format_code_string(),
        );
        entries.insert(
            String::from("SampleRate"),
            self.sample_rate.as_hz().to_string(),
        );
        entries.insert(
            String::from("TimeSignature"),
            self.time_signature.canonical_label(),
        );
        entries.insert(String::from("TempoBPM"), format!("{:.2}", self.tempo_bpm));
        entries.insert(
            String::from("ActiveAlternative"),
            self.active_alternative.clone(),
        );
        entries.insert(
            String::from("HasAssetsAudio"),
            if self.has_assets_audio {
                String::from("true")
            } else {
                String::from("false")
            },
        );
        entries
    }

    pub fn summary_lines(&self) -> Vec<String> {
        vec![
            format!("项目名称：{}", self.project_name),
            format!("项目形态：{}", self.variant.as_str()),
            format!(
                "元数据版本：{}（{}）",
                self.metadata_version.format_code,
                self.metadata_version.tier().as_str()
            ),
            format!("采样率：{} Hz", self.sample_rate.as_hz()),
            format!("拍号：{}", self.time_signature.canonical_label()),
            format!("速度：{:.2} BPM", self.tempo_bpm),
            format!("音频引用数量：{}", self.audio_references.len()),
        ]
    }
}

fn require_entry(entries: &BTreeMap<String, String>, key: &str) -> Result<String, LogicPlistError> {
    match entries.get(key) {
        Some(value) if !value.trim().is_empty() => Ok(value.trim().to_string()),
        _ => Err(LogicPlistError::EmptyField {
            field: String::from(key),
        }),
    }
}

#[cfg(test)]
mod tests;
