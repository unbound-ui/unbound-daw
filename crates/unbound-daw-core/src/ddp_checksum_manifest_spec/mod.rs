use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const DDP_SPEC_VERSION: &str = "ddp_checksum_manifest_spec_v1";
pub const RED_BOOK_FPS: u32 = 75;
pub const RED_BOOK_SECONDS_PER_MINUTE: u32 = 60;
pub const RED_BOOK_FRAMES_PER_MINUTE: u32 = RED_BOOK_FPS * RED_BOOK_SECONDS_PER_MINUTE;
pub const RED_BOOK_SAMPLE_RATE_HZ: u64 = 44_100;
pub const RED_BOOK_SAMPLES_PER_FRAME: u64 = 588;
pub const RED_BOOK_SECTOR_BYTES: u64 = 2_352;
pub const RED_BOOK_MAX_TRACKS: usize = 99;
pub const RED_BOOK_MIN_TRACK_FRAMES: u32 = 4 * RED_BOOK_FPS;
pub const RED_BOOK_TRACK1_MIN_PREGAP_FRAMES: u32 = 2 * RED_BOOK_FPS;
pub const RED_BOOK_LEGACY_WARN_FRAMES: u32 = 74 * RED_BOOK_FRAMES_PER_MINUTE;
pub const RED_BOOK_STANDARD_CAPACITY_FRAMES: u32 = 80 * RED_BOOK_FRAMES_PER_MINUTE;
pub const RED_BOOK_MAX_REPRESENTABLE_FRAMES: u32 = 100 * RED_BOOK_FRAMES_PER_MINUTE;

pub const DDP_ID_SIZE: usize = 128;
pub const DDP_FILE_ID: &str = "DDPID";
pub const DDP_FILE_MS: &str = "DDPMS";
pub const DDP_FILE_PQ: &str = "PQDESCR";
pub const DDP_FILE_CDTEXT: &str = "CDTEXT.BIN";
pub const DDP_FILE_IMAGE: &str = "IMAGE.DAT";
pub const DDP_OPTIONAL_SIDECAR_MD5: &str = "checksum.md5";

pub const DDP_REQUIRED_FILES: [&str; 5] = [
    DDP_FILE_ID,
    DDP_FILE_MS,
    DDP_FILE_PQ,
    DDP_FILE_CDTEXT,
    DDP_FILE_IMAGE,
];

const CRC32_IEEE_POLY: u32 = 0xEDB8_8320;
const FNV1A_64_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01B3;

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DdpSpecError {
    InvalidMsf {
        raw: String,
        reason: String,
    },
    MsfOverflow {
        base_frames: u32,
        delta_frames: u32,
    },
    MsfOrderInvalid {
        start: String,
        end: String,
    },
    InvalidIsrc {
        raw: String,
        reason: String,
    },
    InvalidUpcEan {
        raw: String,
        reason: String,
    },
    EmptyTrackList,
    TooManyTracks {
        count: usize,
    },
    BoundaryAuditBlocked {
        blocker_count: usize,
        first_message: String,
    },
    MissingRequiredFile {
        name: String,
    },
    InvalidDdpFileSize {
        name: String,
        actual: usize,
        reason: String,
    },
    InvalidMd5Sidecar {
        raw: String,
    },
}

impl fmt::Display for DdpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMsf { raw, reason } => {
                write!(f, "时间码“{raw}”无效：{reason}")
            }
            Self::MsfOverflow {
                base_frames,
                delta_frames,
            } => {
                write!(
                    f,
                    "时间码帧数累加超出可表示上限：基准 {base_frames} 帧，增量 {delta_frames} 帧"
                )
            }
            Self::MsfOrderInvalid { start, end } => {
                write!(f, "时间码顺序非法：起始 {start} 晚于结束 {end}")
            }
            Self::InvalidIsrc { raw, reason } => {
                write!(f, "ISRC 编码“{raw}”无效：{reason}")
            }
            Self::InvalidUpcEan { raw, reason } => {
                write!(f, "UPC/EAN 编码“{raw}”无效：{reason}")
            }
            Self::EmptyTrackList => write!(f, "专辑曲目列表不能为空"),
            Self::TooManyTracks { count } => {
                write!(f, "专辑曲目数量超出 Red Book 上限 99 首：当前 {count} 首")
            }
            Self::BoundaryAuditBlocked {
                blocker_count,
                first_message,
            } => {
                write!(
                    f,
                    "Red Book 边界审计未通过（{blocker_count} 项阻断）：{first_message}"
                )
            }
            Self::MissingRequiredFile { name } => {
                write!(f, "DDP 交付包缺少必需文件：{name}")
            }
            Self::InvalidDdpFileSize {
                name,
                actual,
                reason,
            } => {
                write!(f, "DDP 文件“{name}”长度（{actual} 字节）非法：{reason}")
            }
            Self::InvalidMd5Sidecar { raw } => {
                write!(f, "附属 MD5 校验摘要格式无效（需为 32 位十六进制）：{raw}")
            }
        }
    }
}

impl Error for DdpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MsfTimecode {
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl MsfTimecode {
    pub const ZERO: Self = Self {
        minutes: 0,
        seconds: 0,
        frames: 0,
    };

    pub const STANDARD_CAPACITY_LAST: Self = Self {
        minutes: 79,
        seconds: 59,
        frames: 74,
    };

    pub fn new(minutes: u8, seconds: u8, frames: u8) -> Result<Self, DdpSpecError> {
        if minutes > 99 {
            return Err(DdpSpecError::InvalidMsf {
                raw: format!("{minutes:02}:{seconds:02}:{frames:02}"),
                reason: "分钟值不能超过 99".to_string(),
            });
        }
        if seconds >= 60 {
            return Err(DdpSpecError::InvalidMsf {
                raw: format!("{minutes:02}:{seconds:02}:{frames:02}"),
                reason: "秒值必须在 0 至 59 之间".to_string(),
            });
        }
        if frames >= 75 {
            return Err(DdpSpecError::InvalidMsf {
                raw: format!("{minutes:02}:{seconds:02}:{frames:02}"),
                reason: "帧值必须在 0 至 74 之间".to_string(),
            });
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn from_frames(total_frames: u32) -> Result<Self, DdpSpecError> {
        if total_frames >= RED_BOOK_MAX_REPRESENTABLE_FRAMES {
            return Err(DdpSpecError::InvalidMsf {
                raw: total_frames.to_string(),
                reason: "总帧数超出 99:59:74 表示上限".to_string(),
            });
        }
        let minutes = total_frames / RED_BOOK_FRAMES_PER_MINUTE;
        let rem = total_frames % RED_BOOK_FRAMES_PER_MINUTE;
        let seconds = rem / RED_BOOK_FPS;
        let frames = rem % RED_BOOK_FPS;
        Ok(Self {
            minutes: minutes as u8,
            seconds: seconds as u8,
            frames: frames as u8,
        })
    }

    pub fn parse_msf(raw: &str) -> Result<Self, DdpSpecError> {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() != 3 {
            return Err(DdpSpecError::InvalidMsf {
                raw: raw.to_string(),
                reason: "必须采用 MM:SS:FF 三段格式".to_string(),
            });
        }
        for part in &parts {
            if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(DdpSpecError::InvalidMsf {
                    raw: raw.to_string(),
                    reason: "每一段必须为两位 ASCII 数字".to_string(),
                });
            }
        }
        let minutes = parts[0]
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidMsf {
                raw: raw.to_string(),
                reason: "分钟字段解析失败".to_string(),
            })?;
        let seconds = parts[1]
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidMsf {
                raw: raw.to_string(),
                reason: "秒字段解析失败".to_string(),
            })?;
        let frames = parts[2]
            .parse::<u8>()
            .map_err(|_| DdpSpecError::InvalidMsf {
                raw: raw.to_string(),
                reason: "帧字段解析失败".to_string(),
            })?;
        Self::new(minutes, seconds, frames)
    }

    pub const fn to_frames(self) -> u32 {
        (self.minutes as u32) * RED_BOOK_FRAMES_PER_MINUTE
            + (self.seconds as u32) * RED_BOOK_FPS
            + (self.frames as u32)
    }

    pub const fn to_samples(self) -> u64 {
        (self.to_frames() as u64) * RED_BOOK_SAMPLES_PER_FRAME
    }

    pub const fn to_sector_byte_offset(self) -> u64 {
        (self.to_frames() as u64) * RED_BOOK_SECTOR_BYTES
    }

    pub fn format_msf(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }

    pub fn checked_add_frames(self, delta: u32) -> Result<Self, DdpSpecError> {
        let base = self.to_frames();
        let sum = base.checked_add(delta).ok_or(DdpSpecError::MsfOverflow {
            base_frames: base,
            delta_frames: delta,
        })?;
        if sum >= RED_BOOK_MAX_REPRESENTABLE_FRAMES {
            return Err(DdpSpecError::MsfOverflow {
                base_frames: base,
                delta_frames: delta,
            });
        }
        Self::from_frames(sum)
    }

    pub fn frames_until(self, later: Self) -> Result<u32, DdpSpecError> {
        let a = self.to_frames();
        let b = later.to_frames();
        if b < a {
            return Err(DdpSpecError::MsfOrderInvalid {
                start: self.format_msf(),
                end: later.format_msf(),
            });
        }
        Ok(b - a)
    }
}

pub fn validate_isrc(raw: &str) -> Result<String, DdpSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DdpSpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "编码为空".to_string(),
        });
    }

    let compact: String = if trimmed.contains('-') {
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 4
            || parts[0].len() != 2
            || parts[1].len() != 3
            || parts[2].len() != 2
            || parts[3].len() != 5
        {
            return Err(DdpSpecError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "连字符分段必须符合 2-3-2-5 结构".to_string(),
            });
        }
        parts.concat()
    } else {
        trimmed.to_string()
    };

    if compact.len() != 12 || !compact.is_ascii() {
        return Err(DdpSpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "去除连字符后长度必须为 12 位有效字符".to_string(),
        });
    }

    let bytes = compact.as_bytes();
    if !bytes[0].is_ascii_uppercase() || !bytes[1].is_ascii_uppercase() {
        return Err(DdpSpecError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "前 2 位国家码必须为大写拉丁字母".to_string(),
        });
    }

    for &b in &bytes[2..5] {
        if !(b.is_ascii_uppercase() || b.is_ascii_digit()) {
            return Err(DdpSpecError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "第 3 至 5 位注册者码必须为大写字母或数字".to_string(),
            });
        }
    }

    for &b in &bytes[5..7] {
        if !b.is_ascii_digit() {
            return Err(DdpSpecError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "第 6 至 7 位年份码必须为数字".to_string(),
            });
        }
    }

    for &b in &bytes[7..12] {
        if !b.is_ascii_digit() {
            return Err(DdpSpecError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "后 5 位顺序号必须为数字".to_string(),
            });
        }
    }

    Ok(compact)
}

pub fn format_isrc_hyphenated(raw: &str) -> Result<String, DdpSpecError> {
    let normalized = validate_isrc(raw)?;
    Ok(format!(
        "{}-{}-{}-{}",
        &normalized[0..2],
        &normalized[2..5],
        &normalized[5..7],
        &normalized[7..12]
    ))
}

pub fn compute_gs1_check_digit(body_digits: &str) -> Result<u8, DdpSpecError> {
    if body_digits.len() != 11 && body_digits.len() != 12 {
        return Err(DdpSpecError::InvalidUpcEan {
            raw: body_digits.to_string(),
            reason: "计算校验位时主体长度必须为 11 位（UPC-A）或 12 位（EAN-13）".to_string(),
        });
    }
    if !body_digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DdpSpecError::InvalidUpcEan {
            raw: body_digits.to_string(),
            reason: "编码主体只能包含 ASCII 数字".to_string(),
        });
    }
    let mut sum: u32 = 0;
    for (idx, b) in body_digits.bytes().rev().enumerate() {
        let digit = (b - b'0') as u32;
        let weight = if idx % 2 == 0 { 3 } else { 1 };
        sum += digit * weight;
    }
    let check = (10 - (sum % 10)) % 10;
    Ok(check as u8)
}

pub fn validate_upc_ean(raw: &str) -> Result<String, DdpSpecError> {
    let compact: String = raw
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace() && *ch != '-')
        .collect();
    if compact.is_empty() {
        return Err(DdpSpecError::InvalidUpcEan {
            raw: raw.to_string(),
            reason: "编码为空".to_string(),
        });
    }
    if compact.len() != 12 && compact.len() != 13 {
        return Err(DdpSpecError::InvalidUpcEan {
            raw: raw.to_string(),
            reason: "长度必须为 12 位（UPC-A）或 13 位（EAN-13）".to_string(),
        });
    }
    if !compact.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DdpSpecError::InvalidUpcEan {
            raw: raw.to_string(),
            reason: "只能包含数字字符".to_string(),
        });
    }
    let body = &compact[..compact.len() - 1];
    let actual_digit = compact.as_bytes()[compact.len() - 1] - b'0';
    let expected_digit = compute_gs1_check_digit(body)?;
    if actual_digit != expected_digit {
        return Err(DdpSpecError::InvalidUpcEan {
            raw: raw.to_string(),
            reason: format!("校验位不匹配：实际为 {actual_digit}，应为 {expected_digit}"),
        });
    }
    Ok(compact)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackIndexBoundary {
    pub track_number: u8,
    pub isrc: String,
    pub index_00: MsfTimecode,
    pub index_01: MsfTimecode,
    pub track_end: MsfTimecode,
    pub has_explicit_pregap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Blocker,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditIssue {
    pub code: String,
    pub severity: AuditSeverity,
    pub track_number: Option<u8>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryAuditReport {
    pub issues: Vec<AuditIssue>,
    pub total_duration: MsfTimecode,
    pub track_count: usize,
    pub passed: bool,
    pub blocker_count: usize,
    pub warning_count: usize,
}

pub fn audit_album_boundaries(
    tracks: &[TrackIndexBoundary],
    max_capacity: MsfTimecode,
) -> Result<BoundaryAuditReport, DdpSpecError> {
    if tracks.is_empty() {
        return Err(DdpSpecError::EmptyTrackList);
    }
    if tracks.len() > RED_BOOK_MAX_TRACKS {
        return Err(DdpSpecError::TooManyTracks {
            count: tracks.len(),
        });
    }

    let mut issues = Vec::new();
    let mut seen_isrcs = BTreeSet::new();
    let mut prev_end: Option<MsfTimecode> = None;

    for (pos, track) in tracks.iter().enumerate() {
        let expected_num = (pos + 1) as u8;
        if track.track_number != expected_num {
            issues.push(AuditIssue {
                code: "TRACK_NUMBER_SEQUENCE".to_string(),
                severity: AuditSeverity::Blocker,
                track_number: Some(track.track_number),
                message: format!(
                    "曲目编号不连续：第 {} 首应为编号 {expected_num}，实际为 {}",
                    pos + 1,
                    track.track_number
                ),
            });
        }

        match validate_isrc(&track.isrc) {
            Ok(normalized) => {
                if !seen_isrcs.insert(normalized.clone()) {
                    issues.push(AuditIssue {
                        code: "DUPLICATE_ISRC".to_string(),
                        severity: AuditSeverity::Blocker,
                        track_number: Some(track.track_number),
                        message: format!("第 {} 首 ISRC 重复：{normalized}", track.track_number),
                    });
                }
            }
            Err(err) => {
                issues.push(AuditIssue {
                    code: "INVALID_ISRC".to_string(),
                    severity: AuditSeverity::Blocker,
                    track_number: Some(track.track_number),
                    message: format!("第 {} 首 {err}", track.track_number),
                });
            }
        }

        let f00 = track.index_00.to_frames();
        let f01 = track.index_01.to_frames();
        let fend = track.track_end.to_frames();

        if pos == 0 {
            if f00 != 0 {
                issues.push(AuditIssue {
                    code: "TRACK1_INDEX00_NONZERO".to_string(),
                    severity: AuditSeverity::Blocker,
                    track_number: Some(track.track_number),
                    message: format!(
                        "首曲索引 00 必须从 00:00:00 开始，实际为 {}",
                        track.index_00.format_msf()
                    ),
                });
            }
            if f01 < f00 || f01 - f00 < RED_BOOK_TRACK1_MIN_PREGAP_FRAMES {
                issues.push(AuditIssue {
                    code: "TRACK1_PREGAP_TOO_SHORT".to_string(),
                    severity: AuditSeverity::Blocker,
                    track_number: Some(track.track_number),
                    message: "首曲索引 00 至 01 的前导静音不得少于 00:02:00（150 帧）".to_string(),
                });
            }
        } else if let Some(expected_start) = prev_end {
            let expected_frames = expected_start.to_frames();
            if f00 < expected_frames {
                issues.push(AuditIssue {
                    code: "TRACK_OVERLAP".to_string(),
                    severity: AuditSeverity::Blocker,
                    track_number: Some(track.track_number),
                    message: format!(
                        "第 {} 首索引 00（{}）早于上一曲结束（{}），存在时间重叠",
                        track.track_number,
                        track.index_00.format_msf(),
                        expected_start.format_msf()
                    ),
                });
            } else if f00 > expected_frames {
                issues.push(AuditIssue {
                    code: "UNINDEXED_GAP".to_string(),
                    severity: AuditSeverity::Blocker,
                    track_number: Some(track.track_number),
                    message: format!(
                        "第 {} 首索引 00（{}）晚于上一曲结束（{}），存在未索引空隙",
                        track.track_number,
                        track.index_00.format_msf(),
                        expected_start.format_msf()
                    ),
                });
            }
        }

        if f01 < f00 {
            issues.push(AuditIssue {
                code: "INDEX_ORDER_INVALID".to_string(),
                severity: AuditSeverity::Blocker,
                track_number: Some(track.track_number),
                message: format!(
                    "第 {} 首索引 01（{}）早于索引 00（{}）",
                    track.track_number,
                    track.index_01.format_msf(),
                    track.index_00.format_msf()
                ),
            });
        } else {
            let gap_frames = f01 - f00;
            if pos > 0 && gap_frames > 0 && !track.has_explicit_pregap {
                issues.push(AuditIssue {
                    code: "PREGAP_FLAG_MISMATCH".to_string(),
                    severity: AuditSeverity::Warning,
                    track_number: Some(track.track_number),
                    message: format!(
                        "第 {} 首存在 {gap_frames} 帧曲间静音但未标记显式间隙",
                        track.track_number
                    ),
                });
            } else if pos > 0 && gap_frames == 0 && track.has_explicit_pregap {
                issues.push(AuditIssue {
                    code: "PREGAP_ZERO_LENGTH".to_string(),
                    severity: AuditSeverity::Info,
                    track_number: Some(track.track_number),
                    message: format!(
                        "第 {} 首标记了显式间隙但索引 00 与 01 重合（无缝衔接）",
                        track.track_number
                    ),
                });
            }
        }

        if fend <= f01 {
            issues.push(AuditIssue {
                code: "TRACK_END_BEFORE_INDEX01".to_string(),
                severity: AuditSeverity::Blocker,
                track_number: Some(track.track_number),
                message: format!(
                    "第 {} 首结束时间（{}）必须晚于索引 01（{}）",
                    track.track_number,
                    track.track_end.format_msf(),
                    track.index_01.format_msf()
                ),
            });
        } else if fend - f01 < RED_BOOK_MIN_TRACK_FRAMES {
            issues.push(AuditIssue {
                code: "TRACK_TOO_SHORT".to_string(),
                severity: AuditSeverity::Blocker,
                track_number: Some(track.track_number),
                message: format!(
                    "第 {} 首有效节目时长不足 00:04:00（300 帧）：当前 {} 帧",
                    track.track_number,
                    fend - f01
                ),
            });
        }

        prev_end = Some(track.track_end);
    }

    let total_duration = prev_end.unwrap_or(MsfTimecode::ZERO);
    let total_frames = total_duration.to_frames();
    let max_frames = max_capacity.to_frames();
    if total_frames > max_frames {
        issues.push(AuditIssue {
            code: "DISC_CAPACITY_EXCEEDED".to_string(),
            severity: AuditSeverity::Blocker,
            track_number: None,
            message: format!(
                "专辑总时长（{}）超出容量上限（{}）",
                total_duration.format_msf(),
                max_capacity.format_msf()
            ),
        });
    } else if total_frames > RED_BOOK_LEGACY_WARN_FRAMES {
        issues.push(AuditIssue {
            code: "LEGACY_CD74_WARNING".to_string(),
            severity: AuditSeverity::Warning,
            track_number: None,
            message: format!(
                "专辑总时长（{}）超过 74:00:00，需确认压盘厂支持 80 分钟盘片",
                total_duration.format_msf()
            ),
        });
    }

    let blocker_count = issues
        .iter()
        .filter(|i| i.severity == AuditSeverity::Blocker)
        .count();
    let warning_count = issues
        .iter()
        .filter(|i| i.severity == AuditSeverity::Warning)
        .count();

    Ok(BoundaryAuditReport {
        issues,
        total_duration,
        track_count: tracks.len(),
        passed: blocker_count == 0,
        blocker_count,
        warning_count,
    })
}

pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in bytes {
        crc ^= byte as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_IEEE_POLY;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut h = SHA256_H0;
    let mut w = [0_u32; 64];

    for chunk in padded.chunks_exact(64) {
        for (i, slot) in w.iter_mut().take(16).enumerate() {
            let offset = i * 4;
            *slot = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0_u8; 32];
    for (i, word) in h.iter().enumerate() {
        let bytes = word.to_be_bytes();
        let offset = i * 4;
        out[offset] = bytes[0];
        out[offset + 1] = bytes[1];
        out[offset + 2] = bytes[2];
        out[offset + 3] = bytes[3];
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256_bytes(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        let hi = byte >> 4;
        let lo = byte & 0x0F;
        out.push(nibble_to_hex(hi));
        out.push(nibble_to_hex(lo));
    }
    out
}

const fn nibble_to_hex(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'a' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn is_valid_hex_string(raw: &str, expected_len: usize) -> bool {
    raw.len() == expected_len && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

fn constant_time_eq_ascii(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn escape_json_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpFileEntry {
    pub name: String,
    pub byte_len: u64,
    pub crc32: u32,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpChecksumManifest {
    pub spec_version: String,
    pub album_upc_ean: String,
    pub total_duration_msf: String,
    pub total_frames: u32,
    pub track_count: u8,
    pub files: BTreeMap<String, DdpFileEntry>,
    pub track_isrcs: BTreeMap<u8, String>,
    pub optional_md5_sidecar: Option<String>,
    pub manifest_fnv1a64: u64,
    pub manifest_digest_sha256: String,
}

pub fn canonical_manifest_payload(manifest: &DdpChecksumManifest) -> String {
    let mut buf = String::new();
    buf.push_str("spec_version=");
    buf.push_str(&manifest.spec_version);
    buf.push('\n');
    buf.push_str("album_upc_ean=");
    buf.push_str(&manifest.album_upc_ean);
    buf.push('\n');
    buf.push_str("total_duration_msf=");
    buf.push_str(&manifest.total_duration_msf);
    buf.push('\n');
    buf.push_str(&format!("total_frames={}\n", manifest.total_frames));
    buf.push_str(&format!("track_count={}\n", manifest.track_count));
    if let Some(md5) = &manifest.optional_md5_sidecar {
        buf.push_str("optional_md5_sidecar=");
        buf.push_str(md5);
        buf.push('\n');
    }
    for (track_no, isrc) in &manifest.track_isrcs {
        buf.push_str(&format!("track:{track_no:02}={isrc}\n"));
    }
    for (name, entry) in &manifest.files {
        buf.push_str(&format!(
            "file:{name}|len={}|crc32={:08x}|sha256={}\n",
            entry.byte_len, entry.crc32, entry.sha256
        ));
    }
    buf
}

pub fn canonical_manifest_json(manifest: &DdpChecksumManifest) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!(
        "\"spec_version\":\"{}\",\"album_upc_ean\":\"{}\",\"total_duration_msf\":\"{}\",\"total_frames\":{},\"track_count\":{},",
        escape_json_string(&manifest.spec_version),
        escape_json_string(&manifest.album_upc_ean),
        escape_json_string(&manifest.total_duration_msf),
        manifest.total_frames,
        manifest.track_count,
    ));
    out.push_str("\"track_isrcs\":{");
    for (idx, (track_no, isrc)) in manifest.track_isrcs.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "\"{track_no:02}\":\"{}\"",
            escape_json_string(isrc)
        ));
    }
    out.push_str("},\"files\":{");
    for (idx, (name, entry)) in manifest.files.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "\"{}\":{{\"name\":\"{}\",\"byte_len\":{},\"crc32\":\"{:08x}\",\"sha256\":\"{}\"}}",
            escape_json_string(name),
            escape_json_string(&entry.name),
            entry.byte_len,
            entry.crc32,
            escape_json_string(&entry.sha256),
        ));
    }
    out.push('}');
    if let Some(md5) = &manifest.optional_md5_sidecar {
        out.push_str(&format!(
            ",\"optional_md5_sidecar\":\"{}\"",
            escape_json_string(md5)
        ));
    } else {
        out.push_str(",\"optional_md5_sidecar\":null");
    }
    out.push_str(&format!(
        ",\"manifest_fnv1a64\":\"{:016x}\",\"manifest_digest_sha256\":\"{}\"}}",
        manifest.manifest_fnv1a64,
        escape_json_string(&manifest.manifest_digest_sha256),
    ));
    out
}

pub fn build_ddp_manifest(
    album_upc_ean: &str,
    tracks: &[TrackIndexBoundary],
    file_payloads: &BTreeMap<String, Vec<u8>>,
    optional_md5_sidecar: Option<&str>,
) -> Result<DdpChecksumManifest, DdpSpecError> {
    let normalized_upc = validate_upc_ean(album_upc_ean)?;
    let audit = audit_album_boundaries(tracks, MsfTimecode::STANDARD_CAPACITY_LAST)?;
    if !audit.passed {
        let first_message = audit
            .issues
            .iter()
            .find(|issue| issue.severity == AuditSeverity::Blocker)
            .map(|issue| issue.message.clone())
            .unwrap_or_else(|| "存在阻断级边界错误".to_string());
        return Err(DdpSpecError::BoundaryAuditBlocked {
            blocker_count: audit.blocker_count,
            first_message,
        });
    }

    for &required in &DDP_REQUIRED_FILES {
        if !file_payloads.contains_key(required) {
            return Err(DdpSpecError::MissingRequiredFile {
                name: required.to_string(),
            });
        }
    }

    if let Some(ddp_id) = file_payloads.get(DDP_FILE_ID)
        && ddp_id.len() != DDP_ID_SIZE
    {
        return Err(DdpSpecError::InvalidDdpFileSize {
            name: DDP_FILE_ID.to_string(),
            actual: ddp_id.len(),
            reason: "DDPID 必须严格为 128 字节".to_string(),
        });
    }

    if let Some(image) = file_payloads.get(DDP_FILE_IMAGE)
        && (image.is_empty() || (image.len() as u64) % RED_BOOK_SECTOR_BYTES != 0)
    {
        return Err(DdpSpecError::InvalidDdpFileSize {
            name: DDP_FILE_IMAGE.to_string(),
            actual: image.len(),
            reason: "IMAGE.DAT 必须非空且为 2352 字节扇区的整数倍".to_string(),
        });
    }

    let normalized_md5 = match optional_md5_sidecar {
        Some(raw) => {
            let trimmed = raw.trim().to_ascii_lowercase();
            if !is_valid_hex_string(&trimmed, 32) {
                return Err(DdpSpecError::InvalidMd5Sidecar {
                    raw: raw.to_string(),
                });
            }
            Some(trimmed)
        }
        None => None,
    };

    let mut track_isrcs = BTreeMap::new();
    for track in tracks {
        let normalized_isrc = validate_isrc(&track.isrc)?;
        track_isrcs.insert(track.track_number, normalized_isrc);
    }

    let mut files = BTreeMap::new();
    for (name, bytes) in file_payloads {
        files.insert(
            name.clone(),
            DdpFileEntry {
                name: name.clone(),
                byte_len: bytes.len() as u64,
                crc32: crc32_ieee(bytes),
                sha256: sha256_hex(bytes),
            },
        );
    }

    let mut manifest = DdpChecksumManifest {
        spec_version: DDP_SPEC_VERSION.to_string(),
        album_upc_ean: normalized_upc,
        total_duration_msf: audit.total_duration.format_msf(),
        total_frames: audit.total_duration.to_frames(),
        track_count: audit.track_count as u8,
        files,
        track_isrcs,
        optional_md5_sidecar: normalized_md5,
        manifest_fnv1a64: 0,
        manifest_digest_sha256: String::new(),
    };

    let payload = canonical_manifest_payload(&manifest);
    manifest.manifest_fnv1a64 = fnv1a_64(payload.as_bytes());
    manifest.manifest_digest_sha256 = sha256_hex(payload.as_bytes());

    Ok(manifest)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TamperKind {
    SpecVersionMismatch,
    MissingRequiredFile,
    UnexpectedFile,
    SizeMismatch,
    Crc32Mismatch,
    Sha256Mismatch,
    ManifestFnvMismatch,
    ManifestDigestMismatch,
    OptionalMd5FormatInvalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TamperFinding {
    pub kind: TamperKind,
    pub file_name: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TamperAuditReport {
    pub intact: bool,
    pub findings: Vec<TamperFinding>,
}

pub fn verify_ddp_manifest(
    manifest: &DdpChecksumManifest,
    actual_payloads: &BTreeMap<String, Vec<u8>>,
) -> TamperAuditReport {
    let mut findings = Vec::new();

    if manifest.spec_version != DDP_SPEC_VERSION {
        findings.push(TamperFinding {
            kind: TamperKind::SpecVersionMismatch,
            file_name: None,
            message: format!(
                "清单版本不匹配：期望 {DDP_SPEC_VERSION}，实际 {}",
                manifest.spec_version
            ),
        });
    }

    if let Some(md5) = &manifest.optional_md5_sidecar
        && !is_valid_hex_string(md5, 32)
    {
        findings.push(TamperFinding {
            kind: TamperKind::OptionalMd5FormatInvalid,
            file_name: Some(DDP_OPTIONAL_SIDECAR_MD5.to_string()),
            message: format!("附属 MD5 摘要格式非法：{md5}"),
        });
    }

    for &required in &DDP_REQUIRED_FILES {
        if !manifest.files.contains_key(required) || !actual_payloads.contains_key(required) {
            findings.push(TamperFinding {
                kind: TamperKind::MissingRequiredFile,
                file_name: Some(required.to_string()),
                message: format!("缺少必需 DDP 文件：{required}"),
            });
        }
    }

    for (name, expected) in &manifest.files {
        match actual_payloads.get(name) {
            None => {
                if !DDP_REQUIRED_FILES.contains(&name.as_str()) {
                    findings.push(TamperFinding {
                        kind: TamperKind::MissingRequiredFile,
                        file_name: Some(name.clone()),
                        message: format!("缺少清单记录的文件：{name}"),
                    });
                }
            }
            Some(bytes) => {
                let actual_len = bytes.len() as u64;
                if actual_len != expected.byte_len {
                    findings.push(TamperFinding {
                        kind: TamperKind::SizeMismatch,
                        file_name: Some(name.clone()),
                        message: format!(
                            "文件“{name}”长度被篡改：期望 {} 字节，实际 {actual_len} 字节",
                            expected.byte_len
                        ),
                    });
                }
                let actual_crc = crc32_ieee(bytes);
                if actual_crc != expected.crc32 {
                    findings.push(TamperFinding {
                        kind: TamperKind::Crc32Mismatch,
                        file_name: Some(name.clone()),
                        message: format!(
                            "文件“{name}”CRC-32 校验失败：期望 {:08x}，实际 {actual_crc:08x}",
                            expected.crc32
                        ),
                    });
                }
                let actual_sha = sha256_hex(bytes);
                if !constant_time_eq_ascii(&actual_sha, &expected.sha256) {
                    findings.push(TamperFinding {
                        kind: TamperKind::Sha256Mismatch,
                        file_name: Some(name.clone()),
                        message: format!("文件“{name}”SHA-256 校验失败，内容可能被篡改"),
                    });
                }
            }
        }
    }

    for name in actual_payloads.keys() {
        if !manifest.files.contains_key(name) {
            findings.push(TamperFinding {
                kind: TamperKind::UnexpectedFile,
                file_name: Some(name.clone()),
                message: format!("检测到清单未登记的额外文件：{name}"),
            });
        }
    }

    let payload = canonical_manifest_payload(manifest);
    let recomputed_fnv = fnv1a_64(payload.as_bytes());
    if recomputed_fnv != manifest.manifest_fnv1a64 {
        findings.push(TamperFinding {
            kind: TamperKind::ManifestFnvMismatch,
            file_name: None,
            message: format!(
                "清单 FNV-1a 摘要不匹配：期望 {:016x}，实际 {recomputed_fnv:016x}",
                manifest.manifest_fnv1a64
            ),
        });
    }

    let recomputed_sha = sha256_hex(payload.as_bytes());
    if !constant_time_eq_ascii(&recomputed_sha, &manifest.manifest_digest_sha256) {
        findings.push(TamperFinding {
            kind: TamperKind::ManifestDigestMismatch,
            file_name: None,
            message: "清单总 SHA-256 封印摘要不匹配，元数据可能被篡改".to_string(),
        });
    }

    TamperAuditReport {
        intact: findings.is_empty(),
        findings,
    }
}

#[cfg(test)]
mod tests;
