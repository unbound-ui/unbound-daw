use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_MANIFEST_ENTRIES: usize = 4096;
const MAX_RENDER_FRAMES: u64 = 48_000 * 600;
const SILENCE_DBFS_FLOOR: f64 = -144.0;
const DEFAULT_MAX_DC_OFFSET: f64 = 0.02;

#[derive(Clone, Debug, PartialEq)]
pub enum GoldenHashSpecError {
    EmptyIdentifier {
        field: &'static str,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedBlockSize {
        block_frames: u32,
    },
    UnsupportedChannelCount {
        channels: u16,
    },
    InvalidDurationFrames {
        frames: u64,
    },
    InvalidTolerance {
        field: &'static str,
        value: f64,
    },
    NonFiniteSample {
        channel: u16,
        frame: u64,
    },
    ChannelLengthMismatch {
        channel: u16,
        expected_frames: u64,
        actual_frames: u64,
    },
    BufferEmpty,
    DuplicateEntryId {
        entry_id: String,
    },
    EntryNotFound {
        entry_id: String,
    },
    InvalidHexDigest {
        detail: String,
    },
    UnsupportedSchemaVersion {
        version: u32,
    },
    InvalidLineFormat {
        line_number: usize,
        detail: String,
    },
    MissingRequiredField {
        field: &'static str,
    },
    InvalidNumericValue {
        field: &'static str,
        raw: String,
    },
    ManifestCapacityExceeded {
        max_entries: usize,
    },
    UnknownPluginCategory {
        raw: String,
    },
    UnknownRenderMode {
        raw: String,
    },
    UnknownToleranceTier {
        raw: String,
    },
    UnknownPlatformProfile {
        raw: String,
    },
}

impl fmt::Display for GoldenHashSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 `{field}` 不能为空"),
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的采样率：{sample_rate_hz} Hz")
            }
            Self::UnsupportedBlockSize { block_frames } => {
                write!(f, "不支持的缓冲块大小：{block_frames} 帧")
            }
            Self::UnsupportedChannelCount { channels } => {
                write!(f, "不支持的声道数：{channels}")
            }
            Self::InvalidDurationFrames { frames } => {
                write!(f, "渲染总帧数超出允许范围：{frames}")
            }
            Self::InvalidTolerance { field, value } => {
                write!(f, "容差字段 `{field}` 数值非法：{value}")
            }
            Self::NonFiniteSample { channel, frame } => {
                write!(f, "检测到非有限采样点：声道 {channel}，帧 {frame}")
            }
            Self::ChannelLengthMismatch {
                channel,
                expected_frames,
                actual_frames,
            } => write!(
                f,
                "声道 {channel} 长度不匹配：预期 {expected_frames} 帧，实际 {actual_frames} 帧"
            ),
            Self::BufferEmpty => write!(f, "音频缓冲不能为空"),
            Self::DuplicateEntryId { entry_id } => {
                write!(f, "存在重复的基准条目编号：{entry_id}")
            }
            Self::EntryNotFound { entry_id } => {
                write!(f, "未找到对应的基准条目：{entry_id}")
            }
            Self::InvalidHexDigest { detail } => {
                write!(f, "十六进制摘要格式无效：{detail}")
            }
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的清单协议版本：{version}")
            }
            Self::InvalidLineFormat {
                line_number,
                detail,
            } => write!(f, "第 {line_number} 行格式无效：{detail}"),
            Self::MissingRequiredField { field } => {
                write!(f, "缺少必填字段：{field}")
            }
            Self::InvalidNumericValue { field, raw } => {
                write!(f, "字段 `{field}` 的数值无法解析：{raw}")
            }
            Self::ManifestCapacityExceeded { max_entries } => {
                write!(f, "基准清单条目数量超过上限：{max_entries}")
            }
            Self::UnknownPluginCategory { raw } => {
                write!(f, "未知插件分类：{raw}")
            }
            Self::UnknownRenderMode { raw } => {
                write!(f, "未知渲染模式：{raw}")
            }
            Self::UnknownToleranceTier { raw } => {
                write!(f, "未知容差等级：{raw}")
            }
            Self::UnknownPlatformProfile { raw } => {
                write!(f, "未知平台档案：{raw}")
            }
        }
    }
}

impl Error for GoldenHashSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginCategory {
    Synth,
    Eq,
    Compressor,
    Limiter,
    Reverb,
    Delay,
    Saturator,
    Spatial,
    Meter,
    Utility,
}

impl PluginCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Synth => "synth",
            Self::Eq => "eq",
            Self::Compressor => "compressor",
            Self::Limiter => "limiter",
            Self::Reverb => "reverb",
            Self::Delay => "delay",
            Self::Saturator => "saturator",
            Self::Spatial => "spatial",
            Self::Meter => "meter",
            Self::Utility => "utility",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, GoldenHashSpecError> {
        match raw {
            "synth" => Ok(Self::Synth),
            "eq" => Ok(Self::Eq),
            "compressor" => Ok(Self::Compressor),
            "limiter" => Ok(Self::Limiter),
            "reverb" => Ok(Self::Reverb),
            "delay" => Ok(Self::Delay),
            "saturator" => Ok(Self::Saturator),
            "spatial" => Ok(Self::Spatial),
            "meter" => Ok(Self::Meter),
            "utility" => Ok(Self::Utility),
            other => Err(GoldenHashSpecError::UnknownPluginCategory {
                raw: other.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderMode {
    OfflineDeterministic,
    OfflineOversampled2x,
    OfflineOversampled4x,
    RealtimeEmulatedBlock,
}

impl RenderMode {
    pub fn as_code(self) -> u8 {
        match self {
            Self::OfflineDeterministic => 1,
            Self::OfflineOversampled2x => 2,
            Self::OfflineOversampled4x => 3,
            Self::RealtimeEmulatedBlock => 4,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::OfflineDeterministic => "offline_deterministic",
            Self::OfflineOversampled2x => "offline_oversampled_2x",
            Self::OfflineOversampled4x => "offline_oversampled_4x",
            Self::RealtimeEmulatedBlock => "realtime_emulated_block",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, GoldenHashSpecError> {
        match raw {
            "offline_deterministic" => Ok(Self::OfflineDeterministic),
            "offline_oversampled_2x" => Ok(Self::OfflineOversampled2x),
            "offline_oversampled_4x" => Ok(Self::OfflineOversampled4x),
            "realtime_emulated_block" => Ok(Self::RealtimeEmulatedBlock),
            other => Err(GoldenHashSpecError::UnknownRenderMode {
                raw: other.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToleranceTier {
    BitExact,
    CrossArchUlps,
    FastMathGuard,
}

impl ToleranceTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BitExact => "bit_exact",
            Self::CrossArchUlps => "cross_arch_ulps",
            Self::FastMathGuard => "fast_math_guard",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, GoldenHashSpecError> {
        match raw {
            "bit_exact" => Ok(Self::BitExact),
            "cross_arch_ulps" => Ok(Self::CrossArchUlps),
            "fast_math_guard" => Ok(Self::FastMathGuard),
            other => Err(GoldenHashSpecError::UnknownToleranceTier {
                raw: other.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformProfile {
    LinuxX86_64,
    WindowsX86_64,
    MacosArm64,
}

impl PlatformProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LinuxX86_64 => "linux_x86_64",
            Self::WindowsX86_64 => "windows_x86_64",
            Self::MacosArm64 => "macos_arm64",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, GoldenHashSpecError> {
        match raw {
            "linux_x86_64" => Ok(Self::LinuxX86_64),
            "windows_x86_64" => Ok(Self::WindowsX86_64),
            "macos_arm64" => Ok(Self::MacosArm64),
            other => Err(GoldenHashSpecError::UnknownPlatformProfile {
                raw: other.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CanonicalDigest {
    value: u64,
}

impl CanonicalDigest {
    pub fn new(value: u64) -> Self {
        Self { value }
    }

    pub fn value(self) -> u64 {
        self.value
    }

    pub fn to_hex(self) -> String {
        format!("{:016x}", self.value)
    }

    pub fn from_hex(raw: &str) -> Result<Self, GoldenHashSpecError> {
        if raw.len() != 16 {
            return Err(GoldenHashSpecError::InvalidHexDigest {
                detail: format!("长度必须为 16 个十六进制字符，实际为 {}", raw.len()),
            });
        }
        if !raw
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        {
            return Err(GoldenHashSpecError::InvalidHexDigest {
                detail: "仅允许小写十六进制字符 0-9 与 a-f".to_owned(),
            });
        }
        let parsed =
            u64::from_str_radix(raw, 16).map_err(|_| GoldenHashSpecError::InvalidHexDigest {
                detail: "无法解析为 64 位无符号整数".to_owned(),
            })?;
        Ok(Self { value: parsed })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderConfig {
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub channels: u16,
    pub total_frames: u64,
    pub prng_seed: u64,
    pub render_mode: RenderMode,
    pub tolerance_tier: ToleranceTier,
    pub platform: PlatformProfile,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToleranceBudget {
    pub max_abs_diff: f64,
    pub max_rms_diff: f64,
    pub max_dc_offset: f64,
    pub max_clip_samples: u64,
    pub require_bit_exact_hash: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoldenHashEntry {
    pub entry_id: String,
    pub plugin_id: String,
    pub plugin_version: String,
    pub category: PluginCategory,
    pub preset_name: String,
    pub config: RenderConfig,
    pub expected_digest: CanonicalDigest,
    pub expected_peak_abs: f64,
    pub expected_rms_dbfs: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoldenHashManifest {
    pub schema_version: u32,
    pub suite_name: String,
    pub entries: Vec<GoldenHashEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignalAcousticStats {
    pub peak_abs: f64,
    pub rms_linear: f64,
    pub rms_dbfs: f64,
    pub dc_offset: f64,
    pub clip_samples: u64,
    pub nan_inf_count: u64,
    pub total_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoldenHashComparison {
    pub entry_id: String,
    pub passed: bool,
    pub hash_matched: bool,
    pub expected_digest: CanonicalDigest,
    pub actual_digest: CanonicalDigest,
    pub max_abs_diff: f64,
    pub rms_diff: f64,
    pub dc_offset: f64,
    pub clip_samples: u64,
    pub failure_reasons: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SuiteAuditReport {
    pub suite_name: String,
    pub total_entries: usize,
    pub passed_entries: usize,
    pub failed_entries: usize,
    pub results: Vec<GoldenHashComparison>,
}

pub fn golden_hash_schema_version() -> u32 {
    1
}

pub fn default_tolerance_budget(tier: ToleranceTier) -> ToleranceBudget {
    match tier {
        ToleranceTier::BitExact => ToleranceBudget {
            max_abs_diff: 0.0,
            max_rms_diff: 0.0,
            max_dc_offset: DEFAULT_MAX_DC_OFFSET,
            max_clip_samples: 0,
            require_bit_exact_hash: true,
        },
        ToleranceTier::CrossArchUlps => ToleranceBudget {
            max_abs_diff: 1e-6,
            max_rms_diff: 1e-7,
            max_dc_offset: DEFAULT_MAX_DC_OFFSET,
            max_clip_samples: 0,
            require_bit_exact_hash: false,
        },
        ToleranceTier::FastMathGuard => ToleranceBudget {
            max_abs_diff: 1e-5,
            max_rms_diff: 1e-6,
            max_dc_offset: DEFAULT_MAX_DC_OFFSET,
            max_clip_samples: 0,
            require_bit_exact_hash: false,
        },
    }
}

pub fn validate_render_config(config: &RenderConfig) -> Result<(), GoldenHashSpecError> {
    if !matches!(
        config.sample_rate_hz,
        44_100 | 48_000 | 88_200 | 96_000 | 192_000
    ) {
        return Err(GoldenHashSpecError::UnsupportedSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if !matches!(config.block_frames, 32 | 64 | 128 | 256 | 512 | 1024 | 2048) {
        return Err(GoldenHashSpecError::UnsupportedBlockSize {
            block_frames: config.block_frames,
        });
    }
    if config.channels == 0 || config.channels > 16 {
        return Err(GoldenHashSpecError::UnsupportedChannelCount {
            channels: config.channels,
        });
    }
    if config.total_frames == 0 || config.total_frames > MAX_RENDER_FRAMES {
        return Err(GoldenHashSpecError::InvalidDurationFrames {
            frames: config.total_frames,
        });
    }
    Ok(())
}

pub fn validate_entry(entry: &GoldenHashEntry) -> Result<(), GoldenHashSpecError> {
    if entry.entry_id.trim().is_empty() {
        return Err(GoldenHashSpecError::EmptyIdentifier { field: "entry_id" });
    }
    if entry.plugin_id.trim().is_empty() {
        return Err(GoldenHashSpecError::EmptyIdentifier { field: "plugin_id" });
    }
    if entry.plugin_version.trim().is_empty() {
        return Err(GoldenHashSpecError::EmptyIdentifier {
            field: "plugin_version",
        });
    }
    if entry.preset_name.trim().is_empty() {
        return Err(GoldenHashSpecError::EmptyIdentifier {
            field: "preset_name",
        });
    }
    validate_render_config(&entry.config)?;
    if !entry.expected_peak_abs.is_finite() || entry.expected_peak_abs < 0.0 {
        return Err(GoldenHashSpecError::InvalidTolerance {
            field: "expected_peak_abs",
            value: entry.expected_peak_abs,
        });
    }
    if !entry.expected_rms_dbfs.is_finite() || entry.expected_rms_dbfs > 12.0 {
        return Err(GoldenHashSpecError::InvalidTolerance {
            field: "expected_rms_dbfs",
            value: entry.expected_rms_dbfs,
        });
    }
    Ok(())
}

pub fn validate_manifest(manifest: &GoldenHashManifest) -> Result<(), GoldenHashSpecError> {
    if manifest.schema_version != golden_hash_schema_version() {
        return Err(GoldenHashSpecError::UnsupportedSchemaVersion {
            version: manifest.schema_version,
        });
    }
    if manifest.suite_name.trim().is_empty() {
        return Err(GoldenHashSpecError::EmptyIdentifier {
            field: "suite_name",
        });
    }
    if manifest.entries.len() > MAX_MANIFEST_ENTRIES {
        return Err(GoldenHashSpecError::ManifestCapacityExceeded {
            max_entries: MAX_MANIFEST_ENTRIES,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for entry in &manifest.entries {
        validate_entry(entry)?;
        if !seen_ids.insert(entry.entry_id.as_str()) {
            return Err(GoldenHashSpecError::DuplicateEntryId {
                entry_id: entry.entry_id.clone(),
            });
        }
    }
    Ok(())
}

pub fn canonicalize_f32_bits(sample: f32) -> u32 {
    if sample == 0.0 {
        0.0_f32.to_bits()
    } else {
        sample.to_bits()
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn validate_planar_layout(
    channels: &[&[f32]],
    config: &RenderConfig,
) -> Result<(), GoldenHashSpecError> {
    validate_render_config(config)?;
    if channels.is_empty() {
        return Err(GoldenHashSpecError::BufferEmpty);
    }
    if channels.len() != usize::from(config.channels) {
        return Err(GoldenHashSpecError::UnsupportedChannelCount {
            channels: channels.len() as u16,
        });
    }
    for (channel_idx, samples) in channels.iter().enumerate() {
        let actual_frames = samples.len() as u64;
        if actual_frames != config.total_frames {
            return Err(GoldenHashSpecError::ChannelLengthMismatch {
                channel: channel_idx as u16,
                expected_frames: config.total_frames,
                actual_frames,
            });
        }
    }
    Ok(())
}

pub fn compute_planar_buffer_digest(
    channels: &[&[f32]],
    config: &RenderConfig,
) -> Result<CanonicalDigest, GoldenHashSpecError> {
    validate_planar_layout(channels, config)?;
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update(&mut hash, &golden_hash_schema_version().to_le_bytes());
    fnv1a_update(&mut hash, &config.sample_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &config.block_frames.to_le_bytes());
    fnv1a_update(&mut hash, &config.channels.to_le_bytes());
    fnv1a_update(&mut hash, &config.total_frames.to_le_bytes());
    fnv1a_update(&mut hash, &config.prng_seed.to_le_bytes());
    fnv1a_update(&mut hash, &[config.render_mode.as_code()]);

    for (channel_idx, samples) in channels.iter().enumerate() {
        for (frame_idx, sample) in samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(GoldenHashSpecError::NonFiniteSample {
                    channel: channel_idx as u16,
                    frame: frame_idx as u64,
                });
            }
            let bits = canonicalize_f32_bits(*sample);
            fnv1a_update(&mut hash, &bits.to_le_bytes());
        }
    }
    Ok(CanonicalDigest::new(hash))
}

pub fn compute_signal_stats(
    channels: &[&[f32]],
) -> Result<SignalAcousticStats, GoldenHashSpecError> {
    if channels.is_empty() {
        return Err(GoldenHashSpecError::BufferEmpty);
    }
    let expected_len = channels[0].len();
    if expected_len == 0 {
        return Err(GoldenHashSpecError::BufferEmpty);
    }
    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum = 0.0_f64;
    let mut clip_samples = 0_u64;
    let mut nan_inf_count = 0_u64;
    let mut total_samples = 0_u64;

    for (channel_idx, samples) in channels.iter().enumerate() {
        if samples.len() != expected_len {
            return Err(GoldenHashSpecError::ChannelLengthMismatch {
                channel: channel_idx as u16,
                expected_frames: expected_len as u64,
                actual_frames: samples.len() as u64,
            });
        }
        for sample in *samples {
            total_samples = total_samples.saturating_add(1);
            if !sample.is_finite() {
                nan_inf_count = nan_inf_count.saturating_add(1);
                continue;
            }
            let val = f64::from(*sample);
            let abs_val = val.abs();
            if abs_val > peak_abs {
                peak_abs = abs_val;
            }
            if abs_val > 1.0 {
                clip_samples = clip_samples.saturating_add(1);
            }
            sum += val;
            sum_sq += val * val;
        }
    }

    let finite_count = total_samples.saturating_sub(nan_inf_count);
    let (rms_linear, dc_offset) = if finite_count > 0 {
        let denom = finite_count as f64;
        ((sum_sq / denom).sqrt(), (sum / denom).abs())
    } else {
        (0.0, 0.0)
    };
    let rms_dbfs = if rms_linear > 0.0 {
        (20.0 * rms_linear.log10()).max(SILENCE_DBFS_FLOOR)
    } else {
        SILENCE_DBFS_FLOOR
    };

    Ok(SignalAcousticStats {
        peak_abs,
        rms_linear,
        rms_dbfs,
        dc_offset,
        clip_samples,
        nan_inf_count,
        total_samples,
    })
}

pub fn compare_buffer_against_reference(
    entry: &GoldenHashEntry,
    reference_channels: &[&[f32]],
    actual_channels: &[&[f32]],
) -> Result<GoldenHashComparison, GoldenHashSpecError> {
    validate_entry(entry)?;
    let expected_digest = compute_planar_buffer_digest(reference_channels, &entry.config)?;
    let actual_digest = compute_planar_buffer_digest(actual_channels, &entry.config)?;
    let stats = compute_signal_stats(actual_channels)?;
    let budget = default_tolerance_budget(entry.config.tolerance_tier);

    let mut max_abs_diff = 0.0_f64;
    let mut sum_sq_diff = 0.0_f64;
    let mut total_samples = 0_u64;

    for (ref_ch, act_ch) in reference_channels.iter().zip(actual_channels.iter()) {
        for (ref_sample, act_sample) in ref_ch.iter().zip(act_ch.iter()) {
            let diff = (f64::from(*act_sample) - f64::from(*ref_sample)).abs();
            if diff > max_abs_diff {
                max_abs_diff = diff;
            }
            sum_sq_diff += diff * diff;
            total_samples = total_samples.saturating_add(1);
        }
    }

    let rms_diff = if total_samples > 0 {
        (sum_sq_diff / total_samples as f64).sqrt()
    } else {
        0.0
    };
    let hash_matched = actual_digest == entry.expected_digest && actual_digest == expected_digest;
    let mut failure_reasons = Vec::new();

    if expected_digest != entry.expected_digest {
        failure_reasons.push(format!(
            "参考向量与清单摘要不一致：清单 {}，参考向量 {}",
            entry.expected_digest.to_hex(),
            expected_digest.to_hex()
        ));
    }
    if budget.require_bit_exact_hash && actual_digest != entry.expected_digest {
        failure_reasons.push(format!(
            "严格逐位哈希不匹配：预期 {}，实际 {}",
            entry.expected_digest.to_hex(),
            actual_digest.to_hex()
        ));
    }
    if max_abs_diff > budget.max_abs_diff {
        failure_reasons.push(format!(
            "最大绝对误差超限：实际 {max_abs_diff:.3e}，上限 {:.3e}",
            budget.max_abs_diff
        ));
    }
    if rms_diff > budget.max_rms_diff {
        failure_reasons.push(format!(
            "均方根误差超限：实际 {rms_diff:.3e}，上限 {:.3e}",
            budget.max_rms_diff
        ));
    }
    if stats.dc_offset > budget.max_dc_offset {
        failure_reasons.push(format!(
            "直流偏移超限：实际 {:.6}，上限 {:.6}",
            stats.dc_offset, budget.max_dc_offset
        ));
    }
    if stats.clip_samples > budget.max_clip_samples {
        failure_reasons.push(format!(
            "削波采样数超限：实际 {}，上限 {}",
            stats.clip_samples, budget.max_clip_samples
        ));
    }

    let passed = failure_reasons.is_empty();
    Ok(GoldenHashComparison {
        entry_id: entry.entry_id.clone(),
        passed,
        hash_matched,
        expected_digest: entry.expected_digest,
        actual_digest,
        max_abs_diff,
        rms_diff,
        dc_offset: stats.dc_offset,
        clip_samples: stats.clip_samples,
        failure_reasons,
    })
}

pub fn compare_digest_against_entry(
    entry: &GoldenHashEntry,
    actual_digest: CanonicalDigest,
    actual_stats: &SignalAcousticStats,
) -> Result<GoldenHashComparison, GoldenHashSpecError> {
    validate_entry(entry)?;
    let budget = default_tolerance_budget(entry.config.tolerance_tier);
    let hash_matched = actual_digest == entry.expected_digest;
    let mut failure_reasons = Vec::new();

    if actual_stats.nan_inf_count > 0 {
        failure_reasons.push(format!(
            "检测到非有限采样点数量：{}",
            actual_stats.nan_inf_count
        ));
    }
    if budget.require_bit_exact_hash && !hash_matched {
        failure_reasons.push(format!(
            "摘要不匹配：预期 {}，实际 {}",
            entry.expected_digest.to_hex(),
            actual_digest.to_hex()
        ));
    }
    if actual_stats.dc_offset > budget.max_dc_offset {
        failure_reasons.push(format!(
            "直流偏移超限：实际 {:.6}，上限 {:.6}",
            actual_stats.dc_offset, budget.max_dc_offset
        ));
    }
    if actual_stats.clip_samples > budget.max_clip_samples {
        failure_reasons.push(format!(
            "削波采样数超限：实际 {}，上限 {}",
            actual_stats.clip_samples, budget.max_clip_samples
        ));
    }
    let peak_diff = (actual_stats.peak_abs - entry.expected_peak_abs).abs();
    if !hash_matched && peak_diff > budget.max_abs_diff {
        failure_reasons.push(format!(
            "峰值与基准偏差超限：实际偏差 {peak_diff:.3e}，上限 {:.3e}",
            budget.max_abs_diff
        ));
    }

    let passed = failure_reasons.is_empty();
    Ok(GoldenHashComparison {
        entry_id: entry.entry_id.clone(),
        passed,
        hash_matched,
        expected_digest: entry.expected_digest,
        actual_digest,
        max_abs_diff: peak_diff,
        rms_diff: (actual_stats.rms_dbfs - entry.expected_rms_dbfs).abs(),
        dc_offset: actual_stats.dc_offset,
        clip_samples: actual_stats.clip_samples,
        failure_reasons,
    })
}

pub fn audit_suite_digests(
    manifest: &GoldenHashManifest,
    actuals: &BTreeMap<String, (CanonicalDigest, SignalAcousticStats)>,
) -> Result<SuiteAuditReport, GoldenHashSpecError> {
    validate_manifest(manifest)?;
    let mut results = Vec::with_capacity(manifest.entries.len());
    let mut passed_entries = 0_usize;
    let mut failed_entries = 0_usize;

    for entry in &manifest.entries {
        let Some((digest, stats)) = actuals.get(entry.entry_id.as_str()) else {
            return Err(GoldenHashSpecError::EntryNotFound {
                entry_id: entry.entry_id.clone(),
            });
        };
        let comparison = compare_digest_against_entry(entry, *digest, stats)?;
        if comparison.passed {
            passed_entries = passed_entries.saturating_add(1);
        } else {
            failed_entries = failed_entries.saturating_add(1);
        }
        results.push(comparison);
    }

    Ok(SuiteAuditReport {
        suite_name: manifest.suite_name.clone(),
        total_entries: manifest.entries.len(),
        passed_entries,
        failed_entries,
        results,
    })
}

pub fn serialize_manifest(manifest: &GoldenHashManifest) -> Result<String, GoldenHashSpecError> {
    validate_manifest(manifest)?;
    let mut sorted_entries = manifest.entries.clone();
    sorted_entries.sort_by(|left, right| left.entry_id.cmp(&right.entry_id));

    let mut out = String::new();
    out.push_str(&format!("schema_version={}\n", manifest.schema_version));
    out.push_str(&format!("suite_name={}\n", manifest.suite_name));
    for entry in sorted_entries {
        out.push_str("entry\t");
        out.push_str(&entry.entry_id);
        out.push('\t');
        out.push_str(&entry.plugin_id);
        out.push('\t');
        out.push_str(&entry.plugin_version);
        out.push('\t');
        out.push_str(entry.category.as_str());
        out.push('\t');
        out.push_str(&entry.preset_name);
        out.push('\t');
        out.push_str(&entry.config.sample_rate_hz.to_string());
        out.push('\t');
        out.push_str(&entry.config.block_frames.to_string());
        out.push('\t');
        out.push_str(&entry.config.channels.to_string());
        out.push('\t');
        out.push_str(&entry.config.total_frames.to_string());
        out.push('\t');
        out.push_str(&entry.config.prng_seed.to_string());
        out.push('\t');
        out.push_str(entry.config.render_mode.as_str());
        out.push('\t');
        out.push_str(entry.config.tolerance_tier.as_str());
        out.push('\t');
        out.push_str(entry.config.platform.as_str());
        out.push('\t');
        out.push_str(&entry.expected_digest.to_hex());
        out.push('\t');
        out.push_str(&format!("{:.9}", entry.expected_peak_abs));
        out.push('\t');
        out.push_str(&format!("{:.6}", entry.expected_rms_dbfs));
        out.push('\n');
    }
    Ok(out)
}

fn parse_u32_field(raw: &str, field: &'static str) -> Result<u32, GoldenHashSpecError> {
    raw.parse::<u32>()
        .map_err(|_| GoldenHashSpecError::InvalidNumericValue {
            field,
            raw: raw.to_owned(),
        })
}

fn parse_u16_field(raw: &str, field: &'static str) -> Result<u16, GoldenHashSpecError> {
    raw.parse::<u16>()
        .map_err(|_| GoldenHashSpecError::InvalidNumericValue {
            field,
            raw: raw.to_owned(),
        })
}

fn parse_u64_field(raw: &str, field: &'static str) -> Result<u64, GoldenHashSpecError> {
    raw.parse::<u64>()
        .map_err(|_| GoldenHashSpecError::InvalidNumericValue {
            field,
            raw: raw.to_owned(),
        })
}

fn parse_f64_field(raw: &str, field: &'static str) -> Result<f64, GoldenHashSpecError> {
    raw.parse::<f64>()
        .map_err(|_| GoldenHashSpecError::InvalidNumericValue {
            field,
            raw: raw.to_owned(),
        })
}

pub fn deserialize_manifest(input: &str) -> Result<GoldenHashManifest, GoldenHashSpecError> {
    let mut schema_version: Option<u32> = None;
    let mut suite_name: Option<String> = None;
    let mut entries = Vec::new();

    for (index, line) in input.lines().enumerate() {
        let line_number = index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("schema_version=") {
            schema_version = Some(parse_u32_field(rest, "schema_version")?);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("suite_name=") {
            suite_name = Some(rest.to_owned());
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("entry\t") {
            let parts: Vec<&str> = rest.split('\t').collect();
            if parts.len() != 16 {
                return Err(GoldenHashSpecError::InvalidLineFormat {
                    line_number,
                    detail: format!("条目字段数必须为 16，实际为 {}", parts.len()),
                });
            }
            let entry = GoldenHashEntry {
                entry_id: parts[0].to_owned(),
                plugin_id: parts[1].to_owned(),
                plugin_version: parts[2].to_owned(),
                category: PluginCategory::parse(parts[3])?,
                preset_name: parts[4].to_owned(),
                config: RenderConfig {
                    sample_rate_hz: parse_u32_field(parts[5], "sample_rate_hz")?,
                    block_frames: parse_u32_field(parts[6], "block_frames")?,
                    channels: parse_u16_field(parts[7], "channels")?,
                    total_frames: parse_u64_field(parts[8], "total_frames")?,
                    prng_seed: parse_u64_field(parts[9], "prng_seed")?,
                    render_mode: RenderMode::parse(parts[10])?,
                    tolerance_tier: ToleranceTier::parse(parts[11])?,
                    platform: PlatformProfile::parse(parts[12])?,
                },
                expected_digest: CanonicalDigest::from_hex(parts[13])?,
                expected_peak_abs: parse_f64_field(parts[14], "expected_peak_abs")?,
                expected_rms_dbfs: parse_f64_field(parts[15], "expected_rms_dbfs")?,
            };
            entries.push(entry);
            continue;
        }
        return Err(GoldenHashSpecError::InvalidLineFormat {
            line_number,
            detail: "未识别的记录前缀".to_owned(),
        });
    }

    let version = schema_version.ok_or(GoldenHashSpecError::MissingRequiredField {
        field: "schema_version",
    })?;
    let name = suite_name.ok_or(GoldenHashSpecError::MissingRequiredField {
        field: "suite_name",
    })?;
    let manifest = GoldenHashManifest {
        schema_version: version,
        suite_name: name,
        entries,
    };
    validate_manifest(&manifest)?;
    Ok(manifest)
}

pub fn synthesize_reference_sine(
    sample_rate_hz: u32,
    frames: usize,
    frequency_hz: f64,
    amplitude: f64,
) -> Result<Vec<f32>, GoldenHashSpecError> {
    if !matches!(sample_rate_hz, 44_100 | 48_000 | 88_200 | 96_000 | 192_000) {
        return Err(GoldenHashSpecError::UnsupportedSampleRate { sample_rate_hz });
    }
    if frames == 0 {
        return Err(GoldenHashSpecError::InvalidDurationFrames { frames: 0 });
    }
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return Err(GoldenHashSpecError::InvalidTolerance {
            field: "frequency_hz",
            value: frequency_hz,
        });
    }
    if !amplitude.is_finite() || !(0.0..=1.0).contains(&amplitude) {
        return Err(GoldenHashSpecError::InvalidTolerance {
            field: "amplitude",
            value: amplitude,
        });
    }
    let tau = std::f64::consts::TAU;
    let sr = f64::from(sample_rate_hz);
    let mut buffer = Vec::with_capacity(frames);
    for frame in 0..frames {
        let phase = tau * frequency_hz * (frame as f64) / sr;
        buffer.push((phase.sin() * amplitude) as f32);
    }
    Ok(buffer)
}

pub fn default_core_daw_manifest() -> Result<GoldenHashManifest, GoldenHashSpecError> {
    let sample_rate_hz = 48_000;
    let frames = 240_usize;
    let sine = synthesize_reference_sine(sample_rate_hz, frames, 1000.0, 0.5)?;
    let stats = compute_signal_stats(&[sine.as_slice(), sine.as_slice()])?;

    let eq_cfg = RenderConfig {
        sample_rate_hz,
        block_frames: 128,
        channels: 2,
        total_frames: frames as u64,
        prng_seed: 0x2026_1231_0001_u64,
        render_mode: RenderMode::OfflineDeterministic,
        tolerance_tier: ToleranceTier::BitExact,
        platform: PlatformProfile::LinuxX86_64,
    };
    let eq_digest = compute_planar_buffer_digest(&[sine.as_slice(), sine.as_slice()], &eq_cfg)?;

    let lim_cfg = RenderConfig {
        sample_rate_hz: 48_000,
        block_frames: 64,
        channels: 2,
        total_frames: frames as u64,
        prng_seed: 0x2026_1231_0002_u64,
        render_mode: RenderMode::OfflineOversampled4x,
        tolerance_tier: ToleranceTier::CrossArchUlps,
        platform: PlatformProfile::LinuxX86_64,
    };
    let lim_digest = compute_planar_buffer_digest(&[sine.as_slice(), sine.as_slice()], &lim_cfg)?;

    let manifest = GoldenHashManifest {
        schema_version: golden_hash_schema_version(),
        suite_name: "unbound_daw_core_plugin_golden_hash_v1".to_owned(),
        entries: vec![
            GoldenHashEntry {
                entry_id: "eq_parametric_48k_128".to_owned(),
                plugin_id: "unbound.eq.parametric".to_owned(),
                plugin_version: "1.0.0".to_owned(),
                category: PluginCategory::Eq,
                preset_name: "flat_reference".to_owned(),
                config: eq_cfg,
                expected_digest: eq_digest,
                expected_peak_abs: stats.peak_abs,
                expected_rms_dbfs: stats.rms_dbfs,
            },
            GoldenHashEntry {
                entry_id: "limiter_true_peak_48k_64".to_owned(),
                plugin_id: "unbound.limiter.true_peak".to_owned(),
                plugin_version: "1.0.0".to_owned(),
                category: PluginCategory::Limiter,
                preset_name: "ceiling_minus_1db".to_owned(),
                config: lim_cfg,
                expected_digest: lim_digest,
                expected_peak_abs: stats.peak_abs,
                expected_rms_dbfs: stats.rms_dbfs,
            },
        ],
    };
    validate_manifest(&manifest)?;
    Ok(manifest)
}
