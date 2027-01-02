use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 64;
const MAX_REGION_NAME_BYTES: usize = 31;
const MAX_REGIONS: usize = 4_096;
const STR_ID_SAMPLE_SIZE: u16 = 1_000;
const STR_ID_SAMPLE_RATE: u16 = 1_001;
const STR_ID_CHANNELS: u16 = 1_002;
const SUPPORTED_DDRL_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sd2SampleBitDepth {
    Bit8,
    Bit16,
    Bit24,
    Bit32,
}

impl Sd2SampleBitDepth {
    pub fn from_bytes_per_sample(bytes: u8) -> Result<Self, Sd2ValidationError> {
        match bytes {
            1 => Ok(Self::Bit8),
            2 => Ok(Self::Bit16),
            3 => Ok(Self::Bit24),
            4 => Ok(Self::Bit32),
            other => Err(Sd2ValidationError::UnsupportedBitDepth {
                bits: u16::from(other).saturating_mul(8),
            }),
        }
    }

    pub fn from_bits(bits: u16) -> Result<Self, Sd2ValidationError> {
        match bits {
            8 => Ok(Self::Bit8),
            16 => Ok(Self::Bit16),
            24 => Ok(Self::Bit24),
            32 => Ok(Self::Bit32),
            other => Err(Sd2ValidationError::UnsupportedBitDepth { bits: other }),
        }
    }

    pub fn bits(self) -> u16 {
        match self {
            Self::Bit8 => 8,
            Self::Bit16 => 16,
            Self::Bit24 => 24,
            Self::Bit32 => 32,
        }
    }

    pub fn bytes_per_sample(self) -> u8 {
        match self {
            Self::Bit8 => 1,
            Self::Bit16 => 2,
            Self::Bit24 => 3,
            Self::Bit32 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sd2ChannelLayout {
    Mono,
    Stereo,
    Surround,
    Multichannel(u16),
}

impl Sd2ChannelLayout {
    pub fn from_count(channels: u16) -> Result<Self, Sd2ValidationError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(Sd2ValidationError::ChannelCountOutOfRange {
                channels,
                max_channels: MAX_CHANNELS,
            });
        }
        Ok(match channels {
            1 => Self::Mono,
            2 => Self::Stereo,
            6 | 8 => Self::Surround,
            n => Self::Multichannel(n),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2RawStrEntry {
    pub resource_id: u16,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2RegionMarker {
    pub region_id: u32,
    pub start_frame: u64,
    pub stop_frame: u64,
    pub sync_frame: u64,
    pub timestamp: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sd2ResourceForkMeta {
    pub sample_rate_hz: u32,
    pub sample_rate_fractional_hz: f64,
    pub sample_size_bytes: u8,
    pub channels: u16,
    pub ddrl_version: u16,
    pub regions: Vec<Sd2RegionMarker>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sd2ValidationReport {
    pub bit_depth: Sd2SampleBitDepth,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub channel_layout: Sd2ChannelLayout,
    pub frame_byte_size: u64,
    pub total_frames: u64,
    pub duration_seconds: f64,
    pub valid_regions: Vec<Sd2RegionMarker>,
    pub unique_region_names: BTreeSet<String>,
    pub region_id_index: BTreeMap<u32, String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Sd2ValidationError {
    MissingRequiredStrResource {
        resource_id: u16,
        field_name: &'static str,
    },
    DuplicateStrResource {
        resource_id: u16,
    },
    InvalidSampleSize {
        raw: String,
    },
    UnsupportedBitDepth {
        bits: u16,
    },
    InvalidSampleRate {
        raw: String,
    },
    SampleRateOutOfRange {
        sample_rate_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    InvalidChannelCount {
        raw: String,
    },
    ChannelCountOutOfRange {
        channels: u16,
        max_channels: u16,
    },
    InvalidDdrlVersion {
        version: u16,
    },
    EmptyRegionName {
        region_id: u32,
    },
    RegionNameTooLong {
        region_id: u32,
        byte_len: usize,
        max_len: usize,
    },
    RegionNameHasControlChar {
        region_id: u32,
    },
    DuplicateRegionId {
        region_id: u32,
    },
    InvalidRegionRange {
        region_id: u32,
        start_frame: u64,
        stop_frame: u64,
    },
    RegionSyncOutOfBounds {
        region_id: u32,
        sync_frame: u64,
        start_frame: u64,
        stop_frame: u64,
    },
    RegionExceedsDataFork {
        region_id: u32,
        stop_frame: u64,
        total_frames: u64,
    },
    DataForkUnaligned {
        data_fork_bytes: u64,
        frame_byte_size: u64,
    },
    TooManyRegions {
        count: usize,
        max_regions: usize,
    },
}

impl fmt::Display for Sd2ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRequiredStrResource {
                resource_id,
                field_name,
            } => write!(
                f,
                "缺少必需的字符串资源（编号 {resource_id}，字段 {field_name}）"
            ),
            Self::DuplicateStrResource { resource_id } => {
                write!(f, "字符串资源编号重复：{resource_id}")
            }
            Self::InvalidSampleSize { raw } => {
                write!(f, "采样字节宽度格式无效：{raw}")
            }
            Self::UnsupportedBitDepth { bits } => {
                write!(f, "不支持的采样位深：{bits} 位")
            }
            Self::InvalidSampleRate { raw } => {
                write!(f, "采样率数值格式无效：{raw}")
            }
            Self::SampleRateOutOfRange {
                sample_rate_hz,
                min_hz,
                max_hz,
            } => write!(
                f,
                "采样率超出允许范围：{sample_rate_hz}（允许 {min_hz} 至 {max_hz}）"
            ),
            Self::InvalidChannelCount { raw } => {
                write!(f, "声道数格式无效：{raw}")
            }
            Self::ChannelCountOutOfRange {
                channels,
                max_channels,
            } => write!(
                f,
                "声道数超出允许范围：{channels}（允许 1 至 {max_channels}）"
            ),
            Self::InvalidDdrlVersion { version } => {
                write!(f, "不支持的区域列表版本号：{version}")
            }
            Self::EmptyRegionName { region_id } => {
                write!(f, "区域名称为空（编号 {region_id}）")
            }
            Self::RegionNameTooLong {
                region_id,
                byte_len,
                max_len,
            } => write!(
                f,
                "区域名称过长（编号 {region_id}，长度 {byte_len}，上限 {max_len}）"
            ),
            Self::RegionNameHasControlChar { region_id } => {
                write!(f, "区域名称包含非法控制字符（编号 {region_id}）")
            }
            Self::DuplicateRegionId { region_id } => {
                write!(f, "区域标记编号重复：{region_id}")
            }
            Self::InvalidRegionRange {
                region_id,
                start_frame,
                stop_frame,
            } => write!(
                f,
                "区域起止帧非法（编号 {region_id}，起始 {start_frame}，结束 {stop_frame}）"
            ),
            Self::RegionSyncOutOfBounds {
                region_id,
                sync_frame,
                start_frame,
                stop_frame,
            } => write!(
                f,
                "区域同步点超出起止范围（编号 {region_id}，同步 {sync_frame}，范围 {start_frame} 至 {stop_frame}）"
            ),
            Self::RegionExceedsDataFork {
                region_id,
                stop_frame,
                total_frames,
            } => write!(
                f,
                "区域结束帧超出音频数据分支总帧数（编号 {region_id}，结束 {stop_frame}，总帧数 {total_frames}）"
            ),
            Self::DataForkUnaligned {
                data_fork_bytes,
                frame_byte_size,
            } => write!(
                f,
                "音频数据分支长度未按帧对齐（字节数 {data_fork_bytes}，单帧字节数 {frame_byte_size}）"
            ),
            Self::TooManyRegions { count, max_regions } => {
                write!(f, "区域标记数量超出上限：{count}（上限 {max_regions}）")
            }
        }
    }
}

impl Error for Sd2ValidationError {}

pub fn compute_frame_byte_size(bit_depth: Sd2SampleBitDepth, channels: u16) -> u64 {
    u64::from(bit_depth.bytes_per_sample()).saturating_mul(u64::from(channels))
}

pub fn parse_sd2_str_resources(
    entries: &[Sd2RawStrEntry],
) -> Result<(u8, u32, f64, u16), Sd2ValidationError> {
    let mut map: BTreeMap<u16, &str> = BTreeMap::new();
    for entry in entries {
        if map
            .insert(entry.resource_id, entry.value.as_str())
            .is_some()
        {
            return Err(Sd2ValidationError::DuplicateStrResource {
                resource_id: entry.resource_id,
            });
        }
    }

    let raw_size = map
        .get(&STR_ID_SAMPLE_SIZE)
        .ok_or(Sd2ValidationError::MissingRequiredStrResource {
            resource_id: STR_ID_SAMPLE_SIZE,
            field_name: "采样字节宽度",
        })?
        .trim();
    let sample_size_bytes =
        raw_size
            .parse::<u8>()
            .map_err(|_| Sd2ValidationError::InvalidSampleSize {
                raw: raw_size.to_string(),
            })?;
    let _ = Sd2SampleBitDepth::from_bytes_per_sample(sample_size_bytes)?;

    let raw_rate = map
        .get(&STR_ID_SAMPLE_RATE)
        .ok_or(Sd2ValidationError::MissingRequiredStrResource {
            resource_id: STR_ID_SAMPLE_RATE,
            field_name: "采样率",
        })?
        .trim();
    let rate_f64 = raw_rate
        .parse::<f64>()
        .map_err(|_| Sd2ValidationError::InvalidSampleRate {
            raw: raw_rate.to_string(),
        })?;
    if !rate_f64.is_finite() || rate_f64 <= 0.0 || rate_f64 > f64::from(u32::MAX) {
        return Err(Sd2ValidationError::InvalidSampleRate {
            raw: raw_rate.to_string(),
        });
    }
    let sample_rate_hz = rate_f64.round() as u32;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(Sd2ValidationError::SampleRateOutOfRange {
            sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }

    let raw_channels = map
        .get(&STR_ID_CHANNELS)
        .ok_or(Sd2ValidationError::MissingRequiredStrResource {
            resource_id: STR_ID_CHANNELS,
            field_name: "声道数",
        })?
        .trim();
    let channels =
        raw_channels
            .parse::<u16>()
            .map_err(|_| Sd2ValidationError::InvalidChannelCount {
                raw: raw_channels.to_string(),
            })?;
    let _ = Sd2ChannelLayout::from_count(channels)?;

    Ok((sample_size_bytes, sample_rate_hz, rate_f64, channels))
}

pub fn validate_sd2_resource_fork(
    meta: &Sd2ResourceForkMeta,
    data_fork_bytes: u64,
) -> Result<Sd2ValidationReport, Sd2ValidationError> {
    let bit_depth = Sd2SampleBitDepth::from_bytes_per_sample(meta.sample_size_bytes)?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&meta.sample_rate_hz) {
        return Err(Sd2ValidationError::SampleRateOutOfRange {
            sample_rate_hz: meta.sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }
    if !meta.sample_rate_fractional_hz.is_finite() || meta.sample_rate_fractional_hz <= 0.0 {
        return Err(Sd2ValidationError::InvalidSampleRate {
            raw: format!("{}", meta.sample_rate_fractional_hz),
        });
    }
    let channel_layout = Sd2ChannelLayout::from_count(meta.channels)?;

    if meta.ddrl_version != SUPPORTED_DDRL_VERSION {
        return Err(Sd2ValidationError::InvalidDdrlVersion {
            version: meta.ddrl_version,
        });
    }
    if meta.regions.len() > MAX_REGIONS {
        return Err(Sd2ValidationError::TooManyRegions {
            count: meta.regions.len(),
            max_regions: MAX_REGIONS,
        });
    }

    let frame_byte_size = compute_frame_byte_size(bit_depth, meta.channels);
    if frame_byte_size == 0 || !data_fork_bytes.is_multiple_of(frame_byte_size) {
        return Err(Sd2ValidationError::DataForkUnaligned {
            data_fork_bytes,
            frame_byte_size,
        });
    }
    let total_frames = data_fork_bytes / frame_byte_size;

    let mut warnings = Vec::new();
    let frac_delta = (meta.sample_rate_fractional_hz - f64::from(meta.sample_rate_hz)).abs();
    if frac_delta > 0.5 {
        warnings.push(format!(
            "小数采样率与整数采样率偏差较大：{:.4} 与 {}",
            meta.sample_rate_fractional_hz, meta.sample_rate_hz
        ));
    }

    let mut seen_ids = BTreeSet::new();
    let mut unique_region_names = BTreeSet::new();
    let mut region_id_index = BTreeMap::new();
    let mut valid_regions = Vec::with_capacity(meta.regions.len());

    for region in &meta.regions {
        if !seen_ids.insert(region.region_id) {
            return Err(Sd2ValidationError::DuplicateRegionId {
                region_id: region.region_id,
            });
        }
        let trimmed = region.name.trim();
        if trimmed.is_empty() {
            return Err(Sd2ValidationError::EmptyRegionName {
                region_id: region.region_id,
            });
        }
        if region.name.len() > MAX_REGION_NAME_BYTES {
            return Err(Sd2ValidationError::RegionNameTooLong {
                region_id: region.region_id,
                byte_len: region.name.len(),
                max_len: MAX_REGION_NAME_BYTES,
            });
        }
        if region.name.chars().any(char::is_control) {
            return Err(Sd2ValidationError::RegionNameHasControlChar {
                region_id: region.region_id,
            });
        }
        if region.start_frame >= region.stop_frame {
            return Err(Sd2ValidationError::InvalidRegionRange {
                region_id: region.region_id,
                start_frame: region.start_frame,
                stop_frame: region.stop_frame,
            });
        }
        if region.sync_frame < region.start_frame || region.sync_frame > region.stop_frame {
            return Err(Sd2ValidationError::RegionSyncOutOfBounds {
                region_id: region.region_id,
                sync_frame: region.sync_frame,
                start_frame: region.start_frame,
                stop_frame: region.stop_frame,
            });
        }
        if region.stop_frame > total_frames {
            return Err(Sd2ValidationError::RegionExceedsDataFork {
                region_id: region.region_id,
                stop_frame: region.stop_frame,
                total_frames,
            });
        }
        unique_region_names.insert(trimmed.to_string());
        region_id_index.insert(region.region_id, trimmed.to_string());
        valid_regions.push(region.clone());
    }

    let overlaps = find_overlapping_regions(&valid_regions);
    if !overlaps.is_empty() {
        warnings.push(format!("检测到 {} 对相互重叠的区域标记", overlaps.len()));
    }

    let duration_seconds = total_frames as f64 / f64::from(meta.sample_rate_hz);

    Ok(Sd2ValidationReport {
        bit_depth,
        sample_rate_hz: meta.sample_rate_hz,
        channels: meta.channels,
        channel_layout,
        frame_byte_size,
        total_frames,
        duration_seconds,
        valid_regions,
        unique_region_names,
        region_id_index,
        warnings,
    })
}

pub fn validate_sd2_from_raw_str(
    entries: &[Sd2RawStrEntry],
    ddrl_version: u16,
    regions: &[Sd2RegionMarker],
    data_fork_bytes: u64,
) -> Result<Sd2ValidationReport, Sd2ValidationError> {
    let (sample_size_bytes, sample_rate_hz, sample_rate_fractional_hz, channels) =
        parse_sd2_str_resources(entries)?;
    let meta = Sd2ResourceForkMeta {
        sample_rate_hz,
        sample_rate_fractional_hz,
        sample_size_bytes,
        channels,
        ddrl_version,
        regions: regions.to_vec(),
    };
    validate_sd2_resource_fork(&meta, data_fork_bytes)
}

pub fn find_overlapping_regions(regions: &[Sd2RegionMarker]) -> Vec<(u32, u32)> {
    let mut sorted: Vec<&Sd2RegionMarker> = regions.iter().collect();
    sorted.sort_by_key(|r| (r.start_frame, r.stop_frame, r.region_id));
    let mut pairs = Vec::new();
    for i in 0..sorted.len() {
        for j in (i + 1)..sorted.len() {
            if sorted[j].start_frame < sorted[i].stop_frame {
                let first = sorted[i].region_id.min(sorted[j].region_id);
                let second = sorted[i].region_id.max(sorted[j].region_id);
                pairs.push((first, second));
            } else {
                break;
            }
        }
    }
    pairs.sort();
    pairs
}

pub fn summarize_region_durations(report: &Sd2ValidationReport) -> BTreeMap<u32, u64> {
    let mut summary = BTreeMap::new();
    for region in &report.valid_regions {
        summary.insert(
            region.region_id,
            region.stop_frame.saturating_sub(region.start_frame),
        );
    }
    summary
}

#[cfg(test)]
mod tests;
