use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const LOUDNESS_TARGET_SPEC_SCHEMA_VERSION: u32 = 1;
pub const MIN_VALID_LUFS: f64 = -70.0;
pub const MAX_VALID_LUFS: f64 = 0.0;
pub const MIN_VALID_TRUE_PEAK_DBTP: f64 = -120.0;
pub const MAX_VALID_TRUE_PEAK_DBTP: f64 = 12.0;
pub const MIN_VALID_LRA_LU: f64 = 0.0;
pub const MAX_VALID_LRA_LU: f64 = 60.0;
pub const MAX_VALID_TOLERANCE: f64 = 24.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoudnessTargetSpecError {
    EmptyField {
        field: &'static str,
    },
    NonFiniteMetric {
        field: &'static str,
    },
    OutOfRangeMetric {
        field: &'static str,
        value: String,
        min: String,
        max: String,
    },
    InvalidTolerance {
        field: &'static str,
        value: String,
    },
    InvalidToleranceOrder {
        field: &'static str,
        pass_tol: String,
        warn_tol: String,
    },
    InvalidLraRange {
        min_lu: String,
        max_lu: String,
    },
    UnknownPlatform {
        raw: String,
    },
    UnknownComplianceGrade {
        raw: String,
    },
    DuplicatePlatformTarget {
        platform_id: &'static str,
    },
    MissingPlatformTarget {
        platform_id: &'static str,
    },
    EmptyMatrix,
    UnsupportedSchemaVersion {
        version: u32,
    },
    JsonSyntax {
        position: usize,
        reason: String,
    },
    JsonSchema {
        field: String,
        reason: String,
    },
}

impl fmt::Display for LoudnessTargetSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => {
                write!(f, "字段“{field}”不能为空")
            }
            Self::NonFiniteMetric { field } => {
                write!(f, "指标“{field}”必须为有限数值（不能是 NaN 或无穷大）")
            }
            Self::OutOfRangeMetric {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "指标“{field}”的数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidTolerance { field, value } => {
                write!(
                    f,
                    "容差参数“{field}”的数值 {value} 无效，必须为 0.0 到 {MAX_VALID_TOLERANCE:.1} 之间的有限数值"
                )
            }
            Self::InvalidToleranceOrder {
                field,
                pass_tol,
                warn_tol,
            } => {
                write!(
                    f,
                    "容差参数“{field}”顺序无效：预警容差 {warn_tol} 不能小于通过容差 {pass_tol}"
                )
            }
            Self::InvalidLraRange { min_lu, max_lu } => {
                write!(
                    f,
                    "动态范围（LRA）建议区间无效：最小值 {min_lu} LU 不能大于最大值 {max_lu} LU"
                )
            }
            Self::UnknownPlatform { raw } => {
                write!(f, "未知的母带目标平台标识：“{raw}”")
            }
            Self::UnknownComplianceGrade { raw } => {
                write!(f, "未知的合规分级标识：“{raw}”")
            }
            Self::DuplicatePlatformTarget { platform_id } => {
                write!(f, "母带目标矩阵中存在重复的平台配置：“{platform_id}”")
            }
            Self::MissingPlatformTarget { platform_id } => {
                write!(f, "母带目标矩阵中缺少指定平台：“{platform_id}”")
            }
            Self::EmptyMatrix => {
                write!(f, "母带多平台响度目标矩阵不能为空")
            }
            Self::UnsupportedSchemaVersion { version } => {
                write!(
                    f,
                    "不支持的母带响度规范版本号：{version}（当前仅支持版本 {LOUDNESS_TARGET_SPEC_SCHEMA_VERSION}）"
                )
            }
            Self::JsonSyntax { position, reason } => {
                write!(f, "JSON 语法错误（字节位置 {position}）：{reason}")
            }
            Self::JsonSchema { field, reason } => {
                write!(f, "JSON 字段“{field}”校验失败：{reason}")
            }
        }
    }
}

impl std::error::Error for LoudnessTargetSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MasteringTargetPlatform {
    Spotify,
    AppleMusic,
    YouTube,
    EbuR128,
    AtscA85,
    Vinyl,
    Cd,
}

impl MasteringTargetPlatform {
    pub const ALL: [Self; 7] = [
        Self::Spotify,
        Self::AppleMusic,
        Self::YouTube,
        Self::EbuR128,
        Self::AtscA85,
        Self::Vinyl,
        Self::Cd,
    ];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::AppleMusic => "apple_music",
            Self::YouTube => "youtube",
            Self::EbuR128 => "ebu_r128",
            Self::AtscA85 => "atsc_a85",
            Self::Vinyl => "vinyl",
            Self::Cd => "cd",
        }
    }

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify 流媒体",
            Self::AppleMusic => "Apple Music 声学均衡",
            Self::YouTube => "YouTube 响度归一化",
            Self::EbuR128 => "EBU R128 广播电视",
            Self::AtscA85 => "ATSC A/85 北美广电",
            Self::Vinyl => "Vinyl 黑胶唱片",
            Self::Cd => "CD 实体红皮书",
        }
    }

    pub fn parse_id(raw: &str) -> Result<Self, LoudnessTargetSpecError> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "spotify" => Ok(Self::Spotify),
            "apple_music" | "applemusic" | "apple-music" => Ok(Self::AppleMusic),
            "youtube" => Ok(Self::YouTube),
            "ebu_r128" | "ebur128" | "ebu-r128" => Ok(Self::EbuR128),
            "atsc_a85" | "atsca85" | "atsc-a85" | "atsc_a/85" => Ok(Self::AtscA85),
            "vinyl" => Ok(Self::Vinyl),
            "cd" | "red_book_cd" => Ok(Self::Cd),
            _ => Err(LoudnessTargetSpecError::UnknownPlatform {
                raw: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComplianceGrade {
    Pass,
    Warn,
    Fail,
}

impl ComplianceGrade {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "预警",
            Self::Fail => "不通过",
        }
    }

    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Fail, _) | (_, Self::Fail) => Self::Fail,
            (Self::Warn, _) | (_, Self::Warn) => Self::Warn,
            (Self::Pass, Self::Pass) => Self::Pass,
        }
    }

    pub fn parse_id(raw: &str) -> Result<Self, LoudnessTargetSpecError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pass" => Ok(Self::Pass),
            "warn" | "warning" => Ok(Self::Warn),
            "fail" | "reject" => Ok(Self::Fail),
            _ => Err(LoudnessTargetSpecError::UnknownComplianceGrade {
                raw: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformLoudnessTarget {
    pub platform: MasteringTargetPlatform,
    pub target_lufs: f64,
    pub lufs_tolerance_lu: f64,
    pub lufs_warn_tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub true_peak_warn_tolerance_db: f64,
    pub recommended_lra_min_lu: f64,
    pub recommended_lra_max_lu: f64,
    pub normalization_enabled: bool,
    pub notes_zh: String,
}

impl PlatformLoudnessTarget {
    #[must_use]
    pub fn default_for(platform: MasteringTargetPlatform) -> Self {
        match platform {
            MasteringTargetPlatform::Spotify => Self {
                platform,
                target_lufs: -14.0,
                lufs_tolerance_lu: 1.0,
                lufs_warn_tolerance_lu: 2.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warn_tolerance_db: 0.5,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 14.0,
                normalization_enabled: true,
                notes_zh: "流媒体标准归一化目标，若响度偏高且压制有损编码建议预留更宽真峰值余量。"
                    .to_string(),
            },
            MasteringTargetPlatform::AppleMusic => Self {
                platform,
                target_lufs: -16.0,
                lufs_tolerance_lu: 1.0,
                lufs_warn_tolerance_lu: 2.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warn_tolerance_db: 0.5,
                recommended_lra_min_lu: 5.0,
                recommended_lra_max_lu: 15.0,
                normalization_enabled: true,
                notes_zh: "基于声学均衡（Sound Check）的流媒体目标，适合保留较自然动态。"
                    .to_string(),
            },
            MasteringTargetPlatform::YouTube => Self {
                platform,
                target_lufs: -14.0,
                lufs_tolerance_lu: 1.0,
                lufs_warn_tolerance_lu: 2.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warn_tolerance_db: 0.5,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 14.0,
                normalization_enabled: true,
                notes_zh: "平台仅对高于 -14 LUFS 的内容执行衰减归一化，不自动抬升低响度音频。"
                    .to_string(),
            },
            MasteringTargetPlatform::EbuR128 => Self {
                platform,
                target_lufs: -23.0,
                lufs_tolerance_lu: 0.5,
                lufs_warn_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warn_tolerance_db: 0.3,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 18.0,
                normalization_enabled: true,
                notes_zh: "欧洲广电标准，要求严格遵循 -23.0 LUFS 与 -1.0 dBTP 真峰值上限。"
                    .to_string(),
            },
            MasteringTargetPlatform::AtscA85 => Self {
                platform,
                target_lufs: -24.0,
                lufs_tolerance_lu: 1.0,
                lufs_warn_tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                true_peak_warn_tolerance_db: 0.5,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 18.0,
                normalization_enabled: true,
                notes_zh: "北美广电标准（CALM 法案基准），真峰值上限严格控制在 -2.0 dBTP。"
                    .to_string(),
            },
            MasteringTargetPlatform::Vinyl => Self {
                platform,
                target_lufs: -14.0,
                lufs_tolerance_lu: 2.0,
                lufs_warn_tolerance_lu: 4.0,
                max_true_peak_dbtp: -1.0,
                true_peak_warn_tolerance_db: 0.5,
                recommended_lra_min_lu: 7.0,
                recommended_lra_max_lu: 18.0,
                normalization_enabled: false,
                notes_zh: "黑胶刻纹母带需保留充沛动态范围并避免过度限幅与高频尖峰削波。"
                    .to_string(),
            },
            MasteringTargetPlatform::Cd => Self {
                platform,
                target_lufs: -9.0,
                lufs_tolerance_lu: 2.0,
                lufs_warn_tolerance_lu: 4.0,
                max_true_peak_dbtp: -0.3,
                true_peak_warn_tolerance_db: 0.3,
                recommended_lra_min_lu: 4.0,
                recommended_lra_max_lu: 12.0,
                normalization_enabled: false,
                notes_zh: "红皮书 CD 实体母带无自动响度归一化，需避免采样间峰值过载。".to_string(),
            },
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessTargetSpecError> {
        validate_metric_range(
            "target_lufs",
            self.target_lufs,
            MIN_VALID_LUFS,
            MAX_VALID_LUFS,
        )?;
        validate_tolerance("lufs_tolerance_lu", self.lufs_tolerance_lu)?;
        validate_tolerance("lufs_warn_tolerance_lu", self.lufs_warn_tolerance_lu)?;
        if self.lufs_warn_tolerance_lu < self.lufs_tolerance_lu {
            return Err(LoudnessTargetSpecError::InvalidToleranceOrder {
                field: "lufs_warn_tolerance_lu",
                pass_tol: format_f64_clean(self.lufs_tolerance_lu),
                warn_tol: format_f64_clean(self.lufs_warn_tolerance_lu),
            });
        }
        validate_metric_range(
            "max_true_peak_dbtp",
            self.max_true_peak_dbtp,
            MIN_VALID_TRUE_PEAK_DBTP,
            MAX_VALID_TRUE_PEAK_DBTP,
        )?;
        validate_tolerance(
            "true_peak_warn_tolerance_db",
            self.true_peak_warn_tolerance_db,
        )?;
        validate_metric_range(
            "recommended_lra_min_lu",
            self.recommended_lra_min_lu,
            MIN_VALID_LRA_LU,
            MAX_VALID_LRA_LU,
        )?;
        validate_metric_range(
            "recommended_lra_max_lu",
            self.recommended_lra_max_lu,
            MIN_VALID_LRA_LU,
            MAX_VALID_LRA_LU,
        )?;
        if self.recommended_lra_min_lu > self.recommended_lra_max_lu {
            return Err(LoudnessTargetSpecError::InvalidLraRange {
                min_lu: format_f64_clean(self.recommended_lra_min_lu),
                max_lu: format_f64_clean(self.recommended_lra_max_lu),
            });
        }
        Ok(())
    }

    fn normalized(mut self) -> Self {
        self.target_lufs = norm_zero(self.target_lufs);
        self.lufs_tolerance_lu = norm_zero(self.lufs_tolerance_lu);
        self.lufs_warn_tolerance_lu = norm_zero(self.lufs_warn_tolerance_lu);
        self.max_true_peak_dbtp = norm_zero(self.max_true_peak_dbtp);
        self.true_peak_warn_tolerance_db = norm_zero(self.true_peak_warn_tolerance_db);
        self.recommended_lra_min_lu = norm_zero(self.recommended_lra_min_lu);
        self.recommended_lra_max_lu = norm_zero(self.recommended_lra_max_lu);
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterLoudnessMeasurement {
    pub track_name: String,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
    pub short_term_max_lufs: Option<f64>,
}

impl MasterLoudnessMeasurement {
    pub fn validate(&self) -> Result<(), LoudnessTargetSpecError> {
        if self.track_name.trim().is_empty() {
            return Err(LoudnessTargetSpecError::EmptyField {
                field: "track_name",
            });
        }
        validate_metric_range(
            "integrated_lufs",
            self.integrated_lufs,
            MIN_VALID_LUFS,
            MAX_VALID_LUFS,
        )?;
        validate_metric_range(
            "true_peak_dbtp",
            self.true_peak_dbtp,
            MIN_VALID_TRUE_PEAK_DBTP,
            MAX_VALID_TRUE_PEAK_DBTP,
        )?;
        validate_metric_range(
            "loudness_range_lu",
            self.loudness_range_lu,
            MIN_VALID_LRA_LU,
            MAX_VALID_LRA_LU,
        )?;
        if let Some(st_max) = self.short_term_max_lufs {
            validate_metric_range(
                "short_term_max_lufs",
                st_max,
                MIN_VALID_LUFS,
                MAX_VALID_LUFS,
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformEvaluation {
    pub platform: MasteringTargetPlatform,
    pub loudness_grade: ComplianceGrade,
    pub true_peak_grade: ComplianceGrade,
    pub lra_grade: ComplianceGrade,
    pub overall_grade: ComplianceGrade,
    pub loudness_delta_lu: f64,
    pub true_peak_headroom_db: f64,
    pub lra_deviation_lu: f64,
    pub estimated_gain_adjust_db: f64,
    pub advice_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessMatrixReport {
    pub schema_version: u32,
    pub track_name: String,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
    pub short_term_max_lufs: Option<f64>,
    pub overall_grade: ComplianceGrade,
    pub pass_count: usize,
    pub warn_count: usize,
    pub fail_count: usize,
    pub evaluations: Vec<PlatformEvaluation>,
    pub summary_zh: String,
    pub fingerprint_fnv1a64: String,
}

impl LoudnessMatrixReport {
    #[must_use]
    pub fn verify_fingerprint(&self) -> bool {
        let expected = compute_report_fingerprint(self);
        self.fingerprint_fnv1a64 == expected
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        push_kv_u32(&mut out, "schema_version", self.schema_version, true);
        push_kv_str(&mut out, "track_name", &self.track_name, false);
        push_kv_f64(&mut out, "integrated_lufs", self.integrated_lufs, false);
        push_kv_f64(&mut out, "true_peak_dbtp", self.true_peak_dbtp, false);
        push_kv_f64(&mut out, "loudness_range_lu", self.loudness_range_lu, false);
        out.push_str(",\"short_term_max_lufs\":");
        match self.short_term_max_lufs {
            Some(v) => out.push_str(&format_f64_clean(v)),
            None => out.push_str("null"),
        }
        push_kv_str(&mut out, "overall_grade", self.overall_grade.id(), false);
        push_kv_usize(&mut out, "pass_count", self.pass_count, false);
        push_kv_usize(&mut out, "warn_count", self.warn_count, false);
        push_kv_usize(&mut out, "fail_count", self.fail_count, false);
        out.push_str(",\"evaluations\":[");
        for (idx, eval) in self.evaluations.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_kv_str(&mut out, "platform", eval.platform.id(), true);
            push_kv_str(&mut out, "loudness_grade", eval.loudness_grade.id(), false);
            push_kv_str(
                &mut out,
                "true_peak_grade",
                eval.true_peak_grade.id(),
                false,
            );
            push_kv_str(&mut out, "lra_grade", eval.lra_grade.id(), false);
            push_kv_str(&mut out, "overall_grade", eval.overall_grade.id(), false);
            push_kv_f64(&mut out, "loudness_delta_lu", eval.loudness_delta_lu, false);
            push_kv_f64(
                &mut out,
                "true_peak_headroom_db",
                eval.true_peak_headroom_db,
                false,
            );
            push_kv_f64(&mut out, "lra_deviation_lu", eval.lra_deviation_lu, false);
            push_kv_f64(
                &mut out,
                "estimated_gain_adjust_db",
                eval.estimated_gain_adjust_db,
                false,
            );
            push_kv_str(&mut out, "advice_zh", &eval.advice_zh, false);
            out.push('}');
        }
        out.push(']');
        push_kv_str(&mut out, "summary_zh", &self.summary_zh, false);
        push_kv_str(
            &mut out,
            "fingerprint_fnv1a64",
            &self.fingerprint_fnv1a64,
            false,
        );
        out.push('}');
        out
    }

    pub fn from_json(input: &str) -> Result<Self, LoudnessTargetSpecError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_root()?;
        let obj = value.as_object("root")?;

        let schema_version = require_u32(obj, "schema_version")?;
        if schema_version != LOUDNESS_TARGET_SPEC_SCHEMA_VERSION {
            return Err(LoudnessTargetSpecError::UnsupportedSchemaVersion {
                version: schema_version,
            });
        }
        let track_name = require_str(obj, "track_name")?.to_string();
        if track_name.trim().is_empty() {
            return Err(LoudnessTargetSpecError::EmptyField {
                field: "track_name",
            });
        }
        let integrated_lufs = require_f64(obj, "integrated_lufs")?;
        let true_peak_dbtp = require_f64(obj, "true_peak_dbtp")?;
        let loudness_range_lu = require_f64(obj, "loudness_range_lu")?;
        let short_term_max_lufs = optional_f64(obj, "short_term_max_lufs")?;
        let overall_grade = ComplianceGrade::parse_id(require_str(obj, "overall_grade")?)?;
        let pass_count = require_usize(obj, "pass_count")?;
        let warn_count = require_usize(obj, "warn_count")?;
        let fail_count = require_usize(obj, "fail_count")?;
        let summary_zh = require_str(obj, "summary_zh")?.to_string();
        let fingerprint_fnv1a64 = require_str(obj, "fingerprint_fnv1a64")?.to_string();

        let eval_values = require_array(obj, "evaluations")?;
        let mut evaluations = Vec::with_capacity(eval_values.len());
        let mut seen_platforms = BTreeSet::new();
        for (idx, item) in eval_values.iter().enumerate() {
            let field_prefix = format!("evaluations[{idx}]");
            let eobj = item.as_object(&field_prefix)?;
            let platform = MasteringTargetPlatform::parse_id(require_str(eobj, "platform")?)?;
            if !seen_platforms.insert(platform) {
                return Err(LoudnessTargetSpecError::DuplicatePlatformTarget {
                    platform_id: platform.id(),
                });
            }
            let loudness_grade = ComplianceGrade::parse_id(require_str(eobj, "loudness_grade")?)?;
            let true_peak_grade = ComplianceGrade::parse_id(require_str(eobj, "true_peak_grade")?)?;
            let lra_grade = ComplianceGrade::parse_id(require_str(eobj, "lra_grade")?)?;
            let eval_overall = ComplianceGrade::parse_id(require_str(eobj, "overall_grade")?)?;
            let loudness_delta_lu = norm_zero(require_f64(eobj, "loudness_delta_lu")?);
            let true_peak_headroom_db = norm_zero(require_f64(eobj, "true_peak_headroom_db")?);
            let lra_deviation_lu = norm_zero(require_f64(eobj, "lra_deviation_lu")?);
            let estimated_gain_adjust_db =
                norm_zero(require_f64(eobj, "estimated_gain_adjust_db")?);
            let advice_zh = require_str(eobj, "advice_zh")?.to_string();
            evaluations.push(PlatformEvaluation {
                platform,
                loudness_grade,
                true_peak_grade,
                lra_grade,
                overall_grade: eval_overall,
                loudness_delta_lu,
                true_peak_headroom_db,
                lra_deviation_lu,
                estimated_gain_adjust_db,
                advice_zh,
            });
        }

        let measurement = MasterLoudnessMeasurement {
            track_name: track_name.clone(),
            integrated_lufs: norm_zero(integrated_lufs),
            true_peak_dbtp: norm_zero(true_peak_dbtp),
            loudness_range_lu: norm_zero(loudness_range_lu),
            short_term_max_lufs: short_term_max_lufs.map(norm_zero),
        };
        measurement.validate()?;

        Ok(Self {
            schema_version,
            track_name,
            integrated_lufs: measurement.integrated_lufs,
            true_peak_dbtp: measurement.true_peak_dbtp,
            loudness_range_lu: measurement.loudness_range_lu,
            short_term_max_lufs: measurement.short_term_max_lufs,
            overall_grade,
            pass_count,
            warn_count,
            fail_count,
            evaluations,
            summary_zh,
            fingerprint_fnv1a64,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessTargetMatrix {
    pub schema_version: u32,
    pub targets: BTreeMap<MasteringTargetPlatform, PlatformLoudnessTarget>,
}

impl LoudnessTargetMatrix {
    #[must_use]
    pub fn default_matrix() -> Self {
        let mut targets = BTreeMap::new();
        for platform in MasteringTargetPlatform::ALL {
            targets.insert(platform, PlatformLoudnessTarget::default_for(platform));
        }
        Self {
            schema_version: LOUDNESS_TARGET_SPEC_SCHEMA_VERSION,
            targets,
        }
    }

    pub fn from_targets(
        targets: Vec<PlatformLoudnessTarget>,
    ) -> Result<Self, LoudnessTargetSpecError> {
        if targets.is_empty() {
            return Err(LoudnessTargetSpecError::EmptyMatrix);
        }
        let mut map = BTreeMap::new();
        for target in targets {
            let target = target.normalized();
            target.validate()?;
            if map.contains_key(&target.platform) {
                return Err(LoudnessTargetSpecError::DuplicatePlatformTarget {
                    platform_id: target.platform.id(),
                });
            }
            map.insert(target.platform, target);
        }
        Ok(Self {
            schema_version: LOUDNESS_TARGET_SPEC_SCHEMA_VERSION,
            targets: map,
        })
    }

    pub fn validate(&self) -> Result<(), LoudnessTargetSpecError> {
        if self.schema_version != LOUDNESS_TARGET_SPEC_SCHEMA_VERSION {
            return Err(LoudnessTargetSpecError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        if self.targets.is_empty() {
            return Err(LoudnessTargetSpecError::EmptyMatrix);
        }
        for (platform, target) in &self.targets {
            if *platform != target.platform {
                return Err(LoudnessTargetSpecError::DuplicatePlatformTarget {
                    platform_id: target.platform.id(),
                });
            }
            target.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub fn get(&self, platform: MasteringTargetPlatform) -> Option<&PlatformLoudnessTarget> {
        self.targets.get(&platform)
    }

    pub fn evaluate_platform(
        &self,
        platform: MasteringTargetPlatform,
        measurement: &MasterLoudnessMeasurement,
    ) -> Result<PlatformEvaluation, LoudnessTargetSpecError> {
        self.validate()?;
        measurement.validate()?;
        let target =
            self.targets
                .get(&platform)
                .ok_or(LoudnessTargetSpecError::MissingPlatformTarget {
                    platform_id: platform.id(),
                })?;
        Ok(evaluate_single_platform(target, measurement))
    }

    pub fn evaluate(
        &self,
        measurement: &MasterLoudnessMeasurement,
    ) -> Result<LoudnessMatrixReport, LoudnessTargetSpecError> {
        self.validate()?;
        measurement.validate()?;

        let mut evaluations = Vec::with_capacity(self.targets.len());
        let mut overall_grade = ComplianceGrade::Pass;
        let mut pass_count = 0_usize;
        let mut warn_count = 0_usize;
        let mut fail_count = 0_usize;

        for target in self.targets.values() {
            let eval = evaluate_single_platform(target, measurement);
            overall_grade = overall_grade.merge(eval.overall_grade);
            match eval.overall_grade {
                ComplianceGrade::Pass => pass_count += 1,
                ComplianceGrade::Warn => warn_count += 1,
                ComplianceGrade::Fail => fail_count += 1,
            }
            evaluations.push(eval);
        }

        let summary_zh = build_matrix_summary_zh(
            measurement.track_name.trim(),
            overall_grade,
            pass_count,
            warn_count,
            fail_count,
        );

        let mut report = LoudnessMatrixReport {
            schema_version: self.schema_version,
            track_name: measurement.track_name.trim().to_string(),
            integrated_lufs: norm_zero(measurement.integrated_lufs),
            true_peak_dbtp: norm_zero(measurement.true_peak_dbtp),
            loudness_range_lu: norm_zero(measurement.loudness_range_lu),
            short_term_max_lufs: measurement.short_term_max_lufs.map(norm_zero),
            overall_grade,
            pass_count,
            warn_count,
            fail_count,
            evaluations,
            summary_zh,
            fingerprint_fnv1a64: String::new(),
        };
        report.fingerprint_fnv1a64 = compute_report_fingerprint(&report);
        Ok(report)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        push_kv_u32(&mut out, "schema_version", self.schema_version, true);
        out.push_str(",\"targets\":[");
        for (idx, target) in self.targets.values().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_kv_str(&mut out, "platform", target.platform.id(), true);
            push_kv_f64(&mut out, "target_lufs", target.target_lufs, false);
            push_kv_f64(
                &mut out,
                "lufs_tolerance_lu",
                target.lufs_tolerance_lu,
                false,
            );
            push_kv_f64(
                &mut out,
                "lufs_warn_tolerance_lu",
                target.lufs_warn_tolerance_lu,
                false,
            );
            push_kv_f64(
                &mut out,
                "max_true_peak_dbtp",
                target.max_true_peak_dbtp,
                false,
            );
            push_kv_f64(
                &mut out,
                "true_peak_warn_tolerance_db",
                target.true_peak_warn_tolerance_db,
                false,
            );
            push_kv_f64(
                &mut out,
                "recommended_lra_min_lu",
                target.recommended_lra_min_lu,
                false,
            );
            push_kv_f64(
                &mut out,
                "recommended_lra_max_lu",
                target.recommended_lra_max_lu,
                false,
            );
            push_kv_bool(
                &mut out,
                "normalization_enabled",
                target.normalization_enabled,
                false,
            );
            push_kv_str(&mut out, "notes_zh", &target.notes_zh, false);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    pub fn from_json(input: &str) -> Result<Self, LoudnessTargetSpecError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_root()?;
        let obj = value.as_object("root")?;

        let schema_version = require_u32(obj, "schema_version")?;
        if schema_version != LOUDNESS_TARGET_SPEC_SCHEMA_VERSION {
            return Err(LoudnessTargetSpecError::UnsupportedSchemaVersion {
                version: schema_version,
            });
        }
        let target_values = require_array(obj, "targets")?;
        let mut targets = Vec::with_capacity(target_values.len());
        for (idx, item) in target_values.iter().enumerate() {
            let field_prefix = format!("targets[{idx}]");
            let tobj = item.as_object(&field_prefix)?;
            let platform = MasteringTargetPlatform::parse_id(require_str(tobj, "platform")?)?;
            targets.push(PlatformLoudnessTarget {
                platform,
                target_lufs: require_f64(tobj, "target_lufs")?,
                lufs_tolerance_lu: require_f64(tobj, "lufs_tolerance_lu")?,
                lufs_warn_tolerance_lu: require_f64(tobj, "lufs_warn_tolerance_lu")?,
                max_true_peak_dbtp: require_f64(tobj, "max_true_peak_dbtp")?,
                true_peak_warn_tolerance_db: require_f64(tobj, "true_peak_warn_tolerance_db")?,
                recommended_lra_min_lu: require_f64(tobj, "recommended_lra_min_lu")?,
                recommended_lra_max_lu: require_f64(tobj, "recommended_lra_max_lu")?,
                normalization_enabled: require_bool(tobj, "normalization_enabled")?,
                notes_zh: require_str(tobj, "notes_zh")?.to_string(),
            });
        }
        Self::from_targets(targets)
    }
}

fn evaluate_single_platform(
    target: &PlatformLoudnessTarget,
    measurement: &MasterLoudnessMeasurement,
) -> PlatformEvaluation {
    let loudness_delta_lu = norm_zero(measurement.integrated_lufs - target.target_lufs);
    let abs_delta = loudness_delta_lu.abs();
    let loudness_grade = if abs_delta <= target.lufs_tolerance_lu + 1e-9 {
        ComplianceGrade::Pass
    } else if abs_delta <= target.lufs_warn_tolerance_lu + 1e-9 {
        ComplianceGrade::Warn
    } else {
        ComplianceGrade::Fail
    };

    let true_peak_headroom_db = norm_zero(target.max_true_peak_dbtp - measurement.true_peak_dbtp);
    let true_peak_grade = if measurement.true_peak_dbtp <= target.max_true_peak_dbtp + 1e-9 {
        ComplianceGrade::Pass
    } else if measurement.true_peak_dbtp
        <= target.max_true_peak_dbtp + target.true_peak_warn_tolerance_db + 1e-9
    {
        ComplianceGrade::Warn
    } else {
        ComplianceGrade::Fail
    };

    let (lra_deviation_lu, lra_grade) =
        if measurement.loudness_range_lu < target.recommended_lra_min_lu - 1e-9 {
            (
                norm_zero(measurement.loudness_range_lu - target.recommended_lra_min_lu),
                ComplianceGrade::Warn,
            )
        } else if measurement.loudness_range_lu > target.recommended_lra_max_lu + 1e-9 {
            (
                norm_zero(measurement.loudness_range_lu - target.recommended_lra_max_lu),
                ComplianceGrade::Warn,
            )
        } else {
            (0.0, ComplianceGrade::Pass)
        };

    let overall_grade = loudness_grade.merge(true_peak_grade).merge(lra_grade);
    let estimated_gain_adjust_db = if target.normalization_enabled {
        norm_zero(target.target_lufs - measurement.integrated_lufs)
    } else {
        0.0
    };

    let advice_zh = build_platform_advice_zh(
        target,
        loudness_grade,
        true_peak_grade,
        lra_grade,
        loudness_delta_lu,
        true_peak_headroom_db,
        lra_deviation_lu,
    );

    PlatformEvaluation {
        platform: target.platform,
        loudness_grade,
        true_peak_grade,
        lra_grade,
        overall_grade,
        loudness_delta_lu,
        true_peak_headroom_db,
        lra_deviation_lu,
        estimated_gain_adjust_db,
        advice_zh,
    }
}

fn build_platform_advice_zh(
    target: &PlatformLoudnessTarget,
    loudness_grade: ComplianceGrade,
    true_peak_grade: ComplianceGrade,
    lra_grade: ComplianceGrade,
    loudness_delta_lu: f64,
    true_peak_headroom_db: f64,
    lra_deviation_lu: f64,
) -> String {
    let mut parts = Vec::new();
    match loudness_grade {
        ComplianceGrade::Pass => {}
        ComplianceGrade::Warn | ComplianceGrade::Fail => {
            if loudness_delta_lu > 0.0 {
                parts.push(format!(
                    "响度偏高 {loudness_delta_lu:.1} LU，建议适度降低母带输出"
                ));
            } else {
                parts.push(format!(
                    "响度偏低 {:.1} LU，建议适度提升整体响度",
                    loudness_delta_lu.abs()
                ));
            }
        }
    }
    match true_peak_grade {
        ComplianceGrade::Pass => {}
        ComplianceGrade::Warn | ComplianceGrade::Fail => {
            parts.push(format!(
                "真峰值超出上限 {:.2} dB，建议启用真峰值限幅器并压至 {:.1} dBTP 以下",
                true_peak_headroom_db.abs(),
                target.max_true_peak_dbtp
            ));
        }
    }
    match lra_grade {
        ComplianceGrade::Pass => {}
        ComplianceGrade::Warn | ComplianceGrade::Fail => {
            if lra_deviation_lu < 0.0 {
                parts.push(format!(
                    "动态范围（LRA）低于建议下限 {:.1} LU，可适当减少总线压缩",
                    lra_deviation_lu.abs()
                ));
            } else {
                parts.push(format!(
                    "动态范围（LRA）高于建议上限 {lra_deviation_lu:.1} LU，可适度收紧动态起伏"
                ));
            }
        }
    }
    if parts.is_empty() {
        format!(
            "{}：各项指标均符合母带交付规范。",
            target.platform.display_name_zh()
        )
    } else {
        format!(
            "{}：{}。",
            target.platform.display_name_zh(),
            parts.join("；")
        )
    }
}

fn build_matrix_summary_zh(
    track_name: &str,
    overall_grade: ComplianceGrade,
    pass_count: usize,
    warn_count: usize,
    fail_count: usize,
) -> String {
    let total = pass_count + warn_count + fail_count;
    format!(
        "曲目《{track_name}》完成 {total} 个平台响度合规评估，综合分级：{}（通过 {pass_count}，预警 {warn_count}，不通过 {fail_count}）。",
        overall_grade.display_name_zh()
    )
}

fn validate_metric_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), LoudnessTargetSpecError> {
    if !value.is_finite() {
        return Err(LoudnessTargetSpecError::NonFiniteMetric { field });
    }
    if value < min || value > max {
        return Err(LoudnessTargetSpecError::OutOfRangeMetric {
            field,
            value: format_f64_clean(value),
            min: format_f64_clean(min),
            max: format_f64_clean(max),
        });
    }
    Ok(())
}

fn validate_tolerance(field: &'static str, value: f64) -> Result<(), LoudnessTargetSpecError> {
    if !value.is_finite() || value < 0.0 || value > MAX_VALID_TOLERANCE {
        return Err(LoudnessTargetSpecError::InvalidTolerance {
            field,
            value: format_f64_clean(value),
        });
    }
    Ok(())
}

#[must_use]
fn norm_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn format_f64_clean(v: f64) -> String {
    let v = norm_zero(v);
    if v.is_nan() {
        return "NaN".to_string();
    }
    if !v.is_finite() {
        return if v.is_sign_positive() {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    let rounded = (v * 1_000_000.0).round() / 1_000_000.0;
    let rounded = norm_zero(rounded);
    let mut s = format!("{rounded:.6}");
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.push('0');
    }
    s
}

fn compute_report_fingerprint(report: &LoudnessMatrixReport) -> String {
    let mut canonical = report.clone();
    canonical.fingerprint_fnv1a64.clear();
    let encoded = canonical.to_json();
    let hash = fnv1a_64(encoded.as_bytes());
    format!("{hash:016x}")
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

fn push_escaped_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_key(out: &mut String, key: &str, first: bool) {
    if !first {
        out.push(',');
    }
    push_escaped_json_string(out, key);
    out.push(':');
}

fn push_kv_str(out: &mut String, key: &str, val: &str, first: bool) {
    push_key(out, key, first);
    push_escaped_json_string(out, val);
}

fn push_kv_f64(out: &mut String, key: &str, val: f64, first: bool) {
    push_key(out, key, first);
    out.push_str(&format_f64_clean(val));
}

fn push_kv_u32(out: &mut String, key: &str, val: u32, first: bool) {
    push_key(out, key, first);
    out.push_str(&val.to_string());
}

fn push_kv_usize(out: &mut String, key: &str, val: usize, first: bool) {
    push_key(out, key, first);
    out.push_str(&val.to_string());
}

fn push_kv_bool(out: &mut String, key: &str, val: bool, first: bool) {
    push_key(out, key, first);
    out.push_str(if val { "true" } else { "false" });
}

#[derive(Debug, Clone)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    fn as_object(
        &self,
        field: &str,
    ) -> Result<&BTreeMap<String, JsonValue>, LoudnessTargetSpecError> {
        match self {
            Self::Object(map) => Ok(map),
            _ => Err(LoudnessTargetSpecError::JsonSchema {
                field: field.to_string(),
                reason: "期望为 JSON 对象".to_string(),
            }),
        }
    }
}

struct JsonParser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn parse_root(&mut self) -> Result<JsonValue, LoudnessTargetSpecError> {
        self.skip_ws();
        let value = self.parse_value(0)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(self.syntax_err("JSON 末尾存在多余内容"));
        }
        Ok(value)
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, LoudnessTargetSpecError> {
        if depth > 64 {
            return Err(self.syntax_err("JSON 嵌套层级过深"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => {
                self.expect_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.expect_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.expect_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(_) => Err(self.syntax_err("遇到无法识别的 JSON 字符")),
            None => Err(self.syntax_err("JSON 内容意外结束")),
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, LoudnessTargetSpecError> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.syntax_err("对象键名必须为字符串"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.syntax_err("对象键名后缺少冒号"));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.syntax_err("对象字段后缺少逗号或右花括号")),
            }
        }
        Ok(JsonValue::Object(map))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, LoudnessTargetSpecError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let val = self.parse_value(depth)?;
            items.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.syntax_err("数组元素后缺少逗号或右方括号")),
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, LoudnessTargetSpecError> {
        if self.peek() != Some(b'"') {
            return Err(self.syntax_err("期望字符串起始双引号"));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self
                    .peek()
                    .ok_or_else(|| self.syntax_err("转义序列意外结束"))?;
                self.pos += 1;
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
                            self.expect_literal(b"\\u")?;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(self.syntax_err("UTF-16 代理对低位无效"));
                            }
                            let high_part = u32::from(code - 0xD800) << 10;
                            let low_part = u32::from(low - 0xDC00);
                            let scalar = 0x10000 + high_part + low_part;
                            let ch = char::from_u32(scalar)
                                .ok_or_else(|| self.syntax_err("Unicode 码点无效"))?;
                            out.push(ch);
                        } else {
                            let ch = char::from_u32(u32::from(code))
                                .ok_or_else(|| self.syntax_err("Unicode 码点无效"))?;
                            out.push(ch);
                        }
                    }
                    _ => return Err(self.syntax_err("不支持的 JSON 转义字符")),
                }
            } else if b < 0x20 {
                return Err(self.syntax_err("字符串中包含未转义的控制字符"));
            } else {
                let tail = self
                    .input
                    .get(self.pos..)
                    .ok_or_else(|| self.syntax_err("字符串 UTF-8 边界无效"))?;
                let ch = tail
                    .chars()
                    .next()
                    .ok_or_else(|| self.syntax_err("字符串意外结束"))?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(self.syntax_err("字符串缺少结束双引号"))
    }

    fn parse_hex4(&mut self) -> Result<u16, LoudnessTargetSpecError> {
        let end = self.pos.saturating_add(4);
        let slice = self
            .input
            .get(self.pos..end)
            .ok_or_else(|| self.syntax_err("\\u 转义长度不足 4 位"))?;
        let code = u16::from_str_radix(slice, 16)
            .map_err(|_| self.syntax_err("\\u 转义包含非十六进制字符"))?;
        self.pos = end;
        Ok(code)
    }

    fn parse_number(&mut self) -> Result<f64, LoudnessTargetSpecError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.syntax_err("数字格式无效")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.syntax_err("小数点后缺少数字"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.syntax_err("指数部分缺少数字"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let token = self
            .input
            .get(start..self.pos)
            .ok_or_else(|| self.syntax_err("数字切片边界无效"))?;
        let num = token
            .parse::<f64>()
            .map_err(|_| self.syntax_err("无法解析数值"))?;
        if !num.is_finite() {
            return Err(self.syntax_err("数值超出有限范围"));
        }
        Ok(norm_zero(num))
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Result<(), LoudnessTargetSpecError> {
        let end = self.pos.saturating_add(lit.len());
        match self.bytes.get(self.pos..end) {
            Some(slice) if slice == lit => {
                self.pos = end;
                Ok(())
            }
            _ => Err(self.syntax_err("JSON 关键字不匹配")),
        }
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn syntax_err(&self, reason: &str) -> LoudnessTargetSpecError {
        LoudnessTargetSpecError::JsonSyntax {
            position: self.pos,
            reason: reason.to_string(),
        }
    }
}

fn require_str<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<&'a str, LoudnessTargetSpecError> {
    match obj.get(field) {
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        Some(_) => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "期望为字符串类型".to_string(),
        }),
        None => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "缺少必填字段".to_string(),
        }),
    }
}

fn require_f64(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<f64, LoudnessTargetSpecError> {
    match obj.get(field) {
        Some(JsonValue::Number(v)) => Ok(*v),
        Some(_) => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "期望为数值类型".to_string(),
        }),
        None => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "缺少必填字段".to_string(),
        }),
    }
}

fn optional_f64(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Option<f64>, LoudnessTargetSpecError> {
    match obj.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Number(v)) => Ok(Some(*v)),
        Some(_) => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "期望为数值或 null".to_string(),
        }),
    }
}

fn require_u32(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<u32, LoudnessTargetSpecError> {
    let v = require_f64(obj, field)?;
    if v < 0.0 || v > f64::from(u32::MAX) || v.fract() != 0.0 {
        return Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "期望为非负整数".to_string(),
        });
    }
    Ok(v as u32)
}

fn require_usize(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<usize, LoudnessTargetSpecError> {
    let v = require_f64(obj, field)?;
    if v < 0.0 || v > 1_000_000.0 || v.fract() != 0.0 {
        return Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "期望为有效计数值".to_string(),
        });
    }
    Ok(v as usize)
}

fn require_bool(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<bool, LoudnessTargetSpecError> {
    match obj.get(field) {
        Some(JsonValue::Bool(v)) => Ok(*v),
        Some(_) => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "期望为布尔类型".to_string(),
        }),
        None => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "缺少必填字段".to_string(),
        }),
    }
}

fn require_array<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<&'a Vec<JsonValue>, LoudnessTargetSpecError> {
    match obj.get(field) {
        Some(JsonValue::Array(items)) => Ok(items),
        Some(_) => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "期望为数组类型".to_string(),
        }),
        None => Err(LoudnessTargetSpecError::JsonSchema {
            field: field.to_string(),
            reason: "缺少必填字段".to_string(),
        }),
    }
}

#[cfg(test)]
mod tests;
