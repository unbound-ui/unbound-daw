use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps50,
    Fps5994,
    Fps60,
}

impl PtxFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994 | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn is_pull_down(self) -> bool {
        matches!(
            self,
            Self::Fps23976 | Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps5994
        )
    }

    pub fn samples_per_frame(self, sample_rate_hz: u32) -> Result<u64, PtxClipListError> {
        validate_sample_rate(sample_rate_hz)?;
        let rate = u64::from(sample_rate_hz);
        let nominal = u64::from(self.nominal_fps());
        let (num, den) = if self.is_pull_down() {
            (rate.checked_mul(1001), nominal.checked_mul(1000))
        } else {
            (Some(rate), Some(nominal))
        };
        let n = num.ok_or(PtxClipListError::ArithmeticOverflow)?;
        let d = den.ok_or(PtxClipListError::ArithmeticOverflow)?;
        Ok(n / d)
    }

    pub fn separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PtxTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u16,
}

impl PtxTimecode {
    pub fn zero() -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            subframes: 0,
        }
    }

    pub fn new(hours: u8, minutes: u8, seconds: u8, frames: u8, subframes: u16) -> Self {
        Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
        }
    }

    pub fn validate(self, frame_rate: PtxFrameRate) -> Result<(), PtxClipListError> {
        if self.hours >= 24 {
            return Err(PtxClipListError::InvalidTimecode(format!(
                "小时超出范围 (0..=23): {}",
                self.hours
            )));
        }
        if self.minutes >= 60 {
            return Err(PtxClipListError::InvalidTimecode(format!(
                "分钟超出范围 (0..=59): {}",
                self.minutes
            )));
        }
        if self.seconds >= 60 {
            return Err(PtxClipListError::InvalidTimecode(format!(
                "秒超出范围 (0..=59): {}",
                self.seconds
            )));
        }
        let max_fps = frame_rate.nominal_fps();
        if u32::from(self.frames) >= max_fps {
            return Err(PtxClipListError::InvalidTimecode(format!(
                "帧号超出帧率上限 ({}): {}",
                max_fps, self.frames
            )));
        }
        if self.subframes >= 100 {
            return Err(PtxClipListError::InvalidTimecode(format!(
                "子帧超出范围 (0..=99): {}",
                self.subframes
            )));
        }
        if frame_rate.is_drop_frame()
            && self.seconds == 0
            && !self.minutes.is_multiple_of(10)
            && self.frames < 2
        {
            return Err(PtxClipListError::InvalidTimecode(format!(
                "丢帧时间码在非整十分钟零秒处不允许出现帧号 0 或 1: {:02}:{:02}:{:02};{:02}",
                self.hours, self.minutes, self.seconds, self.frames
            )));
        }
        Ok(())
    }

    pub fn to_total_frames(self, frame_rate: PtxFrameRate) -> Result<u64, PtxClipListError> {
        self.validate(frame_rate)?;
        let fps = u64::from(frame_rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let total_minutes = h
            .checked_mul(60)
            .and_then(|v| v.checked_add(m))
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        let base_seconds = total_minutes
            .checked_mul(60)
            .and_then(|v| v.checked_add(s))
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        let raw_frames = base_seconds
            .checked_mul(fps)
            .and_then(|v| v.checked_add(f))
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        if frame_rate.is_drop_frame() {
            let dropped = 2_u64
                .checked_mul(total_minutes.saturating_sub(total_minutes / 10))
                .ok_or(PtxClipListError::ArithmeticOverflow)?;
            Ok(raw_frames.saturating_sub(dropped))
        } else {
            Ok(raw_frames)
        }
    }

    pub fn to_sample_position(
        self,
        frame_rate: PtxFrameRate,
        sample_rate_hz: u32,
    ) -> Result<u64, PtxClipListError> {
        let total_frames = self.to_total_frames(frame_rate)?;
        let spf = frame_rate.samples_per_frame(sample_rate_hz)?;
        let whole_samples = total_frames
            .checked_mul(spf)
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        let sub_samples = spf
            .checked_mul(u64::from(self.subframes))
            .ok_or(PtxClipListError::ArithmeticOverflow)?
            / 100;
        whole_samples
            .checked_add(sub_samples)
            .ok_or(PtxClipListError::ArithmeticOverflow)
    }

    pub fn format_smpte(self, frame_rate: PtxFrameRate) -> Result<String, PtxClipListError> {
        self.validate(frame_rate)?;
        let sep = frame_rate.separator();
        Ok(format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxAudioFileFormat {
    Wav,
    Bwf,
    Aiff,
    Sd2,
    Flac,
    Mp3,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PtxAudioFileRef {
    pub file_id: u64,
    pub relative_path: String,
    pub format: PtxAudioFileFormat,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channels: u16,
    pub total_frames: u64,
    pub original_timecode: PtxTimecode,
    pub checksum_hex: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxClipKind {
    WholeFile,
    Subset,
    Elastic,
    Fade,
    Muted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PtxClipEntry {
    pub clip_id: u64,
    pub name: String,
    pub file_id: u64,
    pub kind: PtxClipKind,
    pub start_frame: u64,
    pub end_frame: u64,
    pub sync_point_offset_frames: u64,
    pub user_timecode_offset_samples: i64,
    pub channel_index: u16,
    pub is_online: bool,
    pub gain_centi_db: i32,
}

impl PtxClipEntry {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PtxIntegrityIssue {
    MissingAudioFile {
        clip_id: u64,
        file_id: u64,
    },
    RangeOutOfBounds {
        clip_id: u64,
        file_id: u64,
        clip_end: u64,
        file_total: u64,
    },
    InvalidChannelIndex {
        clip_id: u64,
        file_id: u64,
        channel_index: u16,
        file_channels: u16,
    },
    OfflineClip {
        clip_id: u64,
        name: String,
    },
    SampleRateMismatch {
        file_id: u64,
        file_rate_hz: u32,
        session_rate_hz: u32,
    },
    UnusedAudioFile {
        file_id: u64,
        relative_path: String,
    },
    InvalidSyncPoint {
        clip_id: u64,
        sync_point: u64,
        duration: u64,
    },
    NegativeTimelineOffset {
        clip_id: u64,
        base_sample: u64,
        offset: i64,
    },
    DuplicateChecksum {
        file_id: u64,
        duplicate_of: u64,
        checksum_hex: String,
    },
}

impl PtxIntegrityIssue {
    pub fn is_blocking(&self) -> bool {
        matches!(
            self,
            Self::MissingAudioFile { .. }
                | Self::RangeOutOfBounds { .. }
                | Self::InvalidChannelIndex { .. }
                | Self::InvalidSyncPoint { .. }
                | Self::NegativeTimelineOffset { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PtxIntegrityReport {
    pub total_files: usize,
    pub total_clips: usize,
    pub online_clips: usize,
    pub offline_clips: usize,
    pub issues: Vec<PtxIntegrityIssue>,
}

impl PtxIntegrityReport {
    pub fn has_blocking_errors(&self) -> bool {
        self.issues.iter().any(PtxIntegrityIssue::is_blocking)
    }

    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PtxClipListError {
    EmptySessionName,
    InvalidSampleRate(u32),
    InvalidBitDepth(u16),
    InvalidChannelCount(u16),
    InvalidTimecode(String),
    InvalidRelativePath(String),
    InvalidChecksum(String),
    DuplicateFileId(u64),
    DuplicateClipId(u64),
    EmptyClipName,
    InvalidClipRange { start: u64, end: u64 },
    InvalidSyncPoint { sync_point: u64, duration: u64 },
    UnknownFileId(u64),
    UnknownClipId(u64),
    TimelineOffsetUnderflow { base_sample: u64, offset: i64 },
    ArithmeticOverflow,
}

impl fmt::Display for PtxClipListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySessionName => write!(f, "工程名称不能为空"),
            Self::InvalidSampleRate(rate) => write!(f, "不支持的采样率: {rate} Hz"),
            Self::InvalidBitDepth(depth) => write!(f, "不支持的位深: {depth} bit"),
            Self::InvalidChannelCount(ch) => write!(f, "声道数无效: {ch}"),
            Self::InvalidTimecode(detail) => write!(f, "时间码无效: {detail}"),
            Self::InvalidRelativePath(path) => write!(f, "音频文件相对路径无效: {path}"),
            Self::InvalidChecksum(cs) => write!(f, "校验和格式无效: {cs}"),
            Self::DuplicateFileId(id) => write!(f, "音频文件标识重复: {id}"),
            Self::DuplicateClipId(id) => write!(f, "片段标识重复: {id}"),
            Self::EmptyClipName => write!(f, "片段名称不能为空"),
            Self::InvalidClipRange { start, end } => {
                write!(f, "片段帧范围无效: 起始 {start} 必须小于结束 {end}")
            }
            Self::InvalidSyncPoint {
                sync_point,
                duration,
            } => write!(f, "同步点偏移 {sync_point} 超出片段长度 {duration}"),
            Self::UnknownFileId(id) => write!(f, "未找到音频文件标识: {id}"),
            Self::UnknownClipId(id) => write!(f, "未找到片段标识: {id}"),
            Self::TimelineOffsetUnderflow {
                base_sample,
                offset,
            } => write!(
                f,
                "时间线偏移下溢: 基准采样 {base_sample} 叠加偏移 {offset} 小于 0"
            ),
            Self::ArithmeticOverflow => write!(f, "时间码或采样位置计算发生整数溢出"),
        }
    }
}

impl Error for PtxClipListError {}

fn validate_sample_rate(rate_hz: u32) -> Result<(), PtxClipListError> {
    match rate_hz {
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 => Ok(()),
        _ => Err(PtxClipListError::InvalidSampleRate(rate_hz)),
    }
}

fn validate_bit_depth(bit_depth: u16) -> Result<(), PtxClipListError> {
    match bit_depth {
        16 | 24 | 32 => Ok(()),
        _ => Err(PtxClipListError::InvalidBitDepth(bit_depth)),
    }
}

fn validate_relative_path(path: &str) -> Result<(), PtxClipListError> {
    if path.trim().is_empty() {
        return Err(PtxClipListError::InvalidRelativePath("路径为空".to_owned()));
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(PtxClipListError::InvalidRelativePath(format!(
            "禁止绝对路径: {path}"
        )));
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return Err(PtxClipListError::InvalidRelativePath(format!(
            "禁止盘符绝对路径: {path}"
        )));
    }
    if path.split(['/', '\\']).any(|seg| seg == "..") {
        return Err(PtxClipListError::InvalidRelativePath(format!(
            "禁止上级目录穿越: {path}"
        )));
    }
    Ok(())
}

fn validate_checksum_hex(checksum: &str) -> Result<(), PtxClipListError> {
    let valid_len = matches!(checksum.len(), 8 | 32 | 40 | 64);
    if !valid_len || !checksum.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(PtxClipListError::InvalidChecksum(checksum.to_owned()));
    }
    Ok(())
}

fn apply_signed_offset(base: u64, offset: i64) -> Result<u64, PtxClipListError> {
    if offset >= 0 {
        base.checked_add(offset.unsigned_abs())
            .ok_or(PtxClipListError::ArithmeticOverflow)
    } else {
        let delta = offset.unsigned_abs();
        if delta > base {
            Err(PtxClipListError::TimelineOffsetUnderflow {
                base_sample: base,
                offset,
            })
        } else {
            Ok(base - delta)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PtxClipListIndex {
    session_name: String,
    sample_rate_hz: u32,
    frame_rate: PtxFrameRate,
    session_start_tc: PtxTimecode,
    audio_files: BTreeMap<u64, PtxAudioFileRef>,
    clips: BTreeMap<u64, PtxClipEntry>,
    name_to_clip_ids: BTreeMap<String, BTreeSet<u64>>,
    file_to_clip_ids: BTreeMap<u64, BTreeSet<u64>>,
}

impl PtxClipListIndex {
    pub fn new(
        session_name: String,
        sample_rate_hz: u32,
        frame_rate: PtxFrameRate,
        session_start_tc: PtxTimecode,
    ) -> Result<Self, PtxClipListError> {
        if session_name.trim().is_empty() {
            return Err(PtxClipListError::EmptySessionName);
        }
        validate_sample_rate(sample_rate_hz)?;
        session_start_tc.validate(frame_rate)?;
        Ok(Self {
            session_name,
            sample_rate_hz,
            frame_rate,
            session_start_tc,
            audio_files: BTreeMap::new(),
            clips: BTreeMap::new(),
            name_to_clip_ids: BTreeMap::new(),
            file_to_clip_ids: BTreeMap::new(),
        })
    }

    pub fn session_name(&self) -> &str {
        &self.session_name
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn frame_rate(&self) -> PtxFrameRate {
        self.frame_rate
    }

    pub fn session_start_tc(&self) -> PtxTimecode {
        self.session_start_tc
    }

    pub fn register_audio_file(&mut self, file: PtxAudioFileRef) -> Result<(), PtxClipListError> {
        if self.audio_files.contains_key(&file.file_id) {
            return Err(PtxClipListError::DuplicateFileId(file.file_id));
        }
        validate_relative_path(&file.relative_path)?;
        validate_sample_rate(file.sample_rate_hz)?;
        validate_bit_depth(file.bit_depth)?;
        if file.channels == 0 {
            return Err(PtxClipListError::InvalidChannelCount(0));
        }
        file.original_timecode.validate(self.frame_rate)?;
        if let Some(ref cs) = file.checksum_hex {
            validate_checksum_hex(cs)?;
        }
        self.audio_files.insert(file.file_id, file);
        Ok(())
    }

    pub fn register_clip(&mut self, clip: PtxClipEntry) -> Result<(), PtxClipListError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(PtxClipListError::DuplicateClipId(clip.clip_id));
        }
        if clip.name.trim().is_empty() {
            return Err(PtxClipListError::EmptyClipName);
        }
        if clip.start_frame >= clip.end_frame {
            return Err(PtxClipListError::InvalidClipRange {
                start: clip.start_frame,
                end: clip.end_frame,
            });
        }
        let duration = clip.duration_frames();
        if clip.sync_point_offset_frames > duration {
            return Err(PtxClipListError::InvalidSyncPoint {
                sync_point: clip.sync_point_offset_frames,
                duration,
            });
        }
        self.name_to_clip_ids
            .entry(clip.name.clone())
            .or_default()
            .insert(clip.clip_id);
        self.file_to_clip_ids
            .entry(clip.file_id)
            .or_default()
            .insert(clip.clip_id);
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: u64) -> Result<PtxClipEntry, PtxClipListError> {
        let clip = self
            .clips
            .remove(&clip_id)
            .ok_or(PtxClipListError::UnknownClipId(clip_id))?;
        if let Some(ids) = self.name_to_clip_ids.get_mut(&clip.name) {
            ids.remove(&clip_id);
            if ids.is_empty() {
                self.name_to_clip_ids.remove(&clip.name);
            }
        }
        if let Some(ids) = self.file_to_clip_ids.get_mut(&clip.file_id) {
            ids.remove(&clip_id);
            if ids.is_empty() {
                self.file_to_clip_ids.remove(&clip.file_id);
            }
        }
        Ok(clip)
    }

    pub fn relink_audio_file_path(
        &mut self,
        file_id: u64,
        new_relative_path: String,
    ) -> Result<(), PtxClipListError> {
        validate_relative_path(&new_relative_path)?;
        let entry = self
            .audio_files
            .get_mut(&file_id)
            .ok_or(PtxClipListError::UnknownFileId(file_id))?;
        entry.relative_path = new_relative_path;
        Ok(())
    }

    pub fn audio_file(&self, file_id: u64) -> Option<&PtxAudioFileRef> {
        self.audio_files.get(&file_id)
    }

    pub fn clip(&self, clip_id: u64) -> Option<&PtxClipEntry> {
        self.clips.get(&clip_id)
    }

    pub fn clips_for_file(&self, file_id: u64) -> Vec<&PtxClipEntry> {
        let Some(ids) = self.file_to_clip_ids.get(&file_id) else {
            return Vec::new();
        };
        ids.iter().filter_map(|id| self.clips.get(id)).collect()
    }

    pub fn clips_by_name(&self, name: &str) -> Vec<&PtxClipEntry> {
        let Some(ids) = self.name_to_clip_ids.get(name) else {
            return Vec::new();
        };
        ids.iter().filter_map(|id| self.clips.get(id)).collect()
    }

    pub fn unused_audio_file_ids(&self) -> BTreeSet<u64> {
        self.audio_files
            .keys()
            .copied()
            .filter(|id| !self.file_to_clip_ids.contains_key(id))
            .collect()
    }

    pub fn compute_clip_timeline_sample(&self, clip_id: u64) -> Result<u64, PtxClipListError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(PtxClipListError::UnknownClipId(clip_id))?;
        let file = self
            .audio_files
            .get(&clip.file_id)
            .ok_or(PtxClipListError::UnknownFileId(clip.file_id))?;
        let origin_sample = file
            .original_timecode
            .to_sample_position(self.frame_rate, self.sample_rate_hz)?;
        let sync_frame = clip
            .start_frame
            .checked_add(clip.sync_point_offset_frames)
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        let base_sample = origin_sample
            .checked_add(sync_frame)
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        apply_signed_offset(base_sample, clip.user_timecode_offset_samples)
    }

    pub fn resolve_clip_range_with_offset(
        &self,
        clip_id: u64,
    ) -> Result<(u64, u64), PtxClipListError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(PtxClipListError::UnknownClipId(clip_id))?;
        let file = self
            .audio_files
            .get(&clip.file_id)
            .ok_or(PtxClipListError::UnknownFileId(clip.file_id))?;
        let origin_sample = file
            .original_timecode
            .to_sample_position(self.frame_rate, self.sample_rate_hz)?;
        let start_base = origin_sample
            .checked_add(clip.start_frame)
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        let end_base = origin_sample
            .checked_add(clip.end_frame)
            .ok_or(PtxClipListError::ArithmeticOverflow)?;
        let start = apply_signed_offset(start_base, clip.user_timecode_offset_samples)?;
        let end = apply_signed_offset(end_base, clip.user_timecode_offset_samples)?;
        Ok((start, end))
    }

    pub fn validate_integrity(&self) -> PtxIntegrityReport {
        let mut issues = Vec::new();
        let mut online_clips = 0_usize;
        let mut offline_clips = 0_usize;
        let mut seen_checksums: BTreeMap<String, u64> = BTreeMap::new();

        for file in self.audio_files.values() {
            if file.sample_rate_hz != self.sample_rate_hz {
                issues.push(PtxIntegrityIssue::SampleRateMismatch {
                    file_id: file.file_id,
                    file_rate_hz: file.sample_rate_hz,
                    session_rate_hz: self.sample_rate_hz,
                });
            }
            if !self.file_to_clip_ids.contains_key(&file.file_id) {
                issues.push(PtxIntegrityIssue::UnusedAudioFile {
                    file_id: file.file_id,
                    relative_path: file.relative_path.clone(),
                });
            }
            if let Some(ref cs) = file.checksum_hex {
                let normalized = cs.to_ascii_lowercase();
                if let Some(&first_id) = seen_checksums.get(&normalized) {
                    issues.push(PtxIntegrityIssue::DuplicateChecksum {
                        file_id: file.file_id,
                        duplicate_of: first_id,
                        checksum_hex: normalized,
                    });
                } else {
                    seen_checksums.insert(normalized, file.file_id);
                }
            }
        }

        for clip in self.clips.values() {
            if clip.is_online {
                online_clips += 1;
            } else {
                offline_clips += 1;
                issues.push(PtxIntegrityIssue::OfflineClip {
                    clip_id: clip.clip_id,
                    name: clip.name.clone(),
                });
            }

            let duration = clip.duration_frames();
            if clip.sync_point_offset_frames > duration {
                issues.push(PtxIntegrityIssue::InvalidSyncPoint {
                    clip_id: clip.clip_id,
                    sync_point: clip.sync_point_offset_frames,
                    duration,
                });
            }

            let Some(file) = self.audio_files.get(&clip.file_id) else {
                issues.push(PtxIntegrityIssue::MissingAudioFile {
                    clip_id: clip.clip_id,
                    file_id: clip.file_id,
                });
                continue;
            };

            if clip.end_frame > file.total_frames {
                issues.push(PtxIntegrityIssue::RangeOutOfBounds {
                    clip_id: clip.clip_id,
                    file_id: clip.file_id,
                    clip_end: clip.end_frame,
                    file_total: file.total_frames,
                });
            }

            if clip.channel_index >= file.channels {
                issues.push(PtxIntegrityIssue::InvalidChannelIndex {
                    clip_id: clip.clip_id,
                    file_id: clip.file_id,
                    channel_index: clip.channel_index,
                    file_channels: file.channels,
                });
            }

            if let Ok(origin) = file
                .original_timecode
                .to_sample_position(self.frame_rate, self.sample_rate_hz)
                && let Some(base) = origin.checked_add(clip.start_frame)
                && let Err(PtxClipListError::TimelineOffsetUnderflow {
                    base_sample,
                    offset,
                }) = apply_signed_offset(base, clip.user_timecode_offset_samples)
            {
                issues.push(PtxIntegrityIssue::NegativeTimelineOffset {
                    clip_id: clip.clip_id,
                    base_sample,
                    offset,
                });
            }
        }

        PtxIntegrityReport {
            total_files: self.audio_files.len(),
            total_clips: self.clips.len(),
            online_clips,
            offline_clips,
            issues,
        }
    }
}

#[cfg(test)]
mod tests;
