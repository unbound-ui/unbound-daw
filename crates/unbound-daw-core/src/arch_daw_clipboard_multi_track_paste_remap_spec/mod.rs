use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CLIP_CHANNELS: u16 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationLaneId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UndoTransactionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    AudioMono,
    AudioStereo,
    MidiInstrument,
    AutomationOnly,
    BusReturn,
    Master,
}

impl TrackKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioMono => "单声道音频轨",
            Self::AudioStereo => "立体声音频轨",
            Self::MidiInstrument => "MIDI 乐器轨",
            Self::AutomationOnly => "纯自动化轨",
            Self::BusReturn => "总线返回轨",
            Self::Master => "主输出轨",
        }
    }

    pub fn accepts_audio(self) -> bool {
        matches!(self, Self::AudioMono | Self::AudioStereo)
    }

    pub fn accepts_midi(self) -> bool {
        matches!(self, Self::MidiInstrument)
    }

    pub fn accepts_automation(self) -> bool {
        true
    }

    pub fn is_audio_kind(self) -> bool {
        matches!(self, Self::AudioMono | Self::AudioStereo)
    }

    pub fn default_channels(self) -> u16 {
        match self {
            Self::AudioMono => 1,
            Self::AudioStereo | Self::BusReturn | Self::Master => 2,
            Self::MidiInstrument | Self::AutomationOnly => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentKind {
    Audio,
    Midi,
    Automation,
}

impl ContentKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Midi => "MIDI",
            Self::Automation => "自动化",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationCurveKind {
    Step,
    Linear,
    Smooth,
}

impl AutomationCurveKind {
    pub fn code(self) -> u8 {
        match self {
            Self::Step => 0,
            Self::Linear => 1,
            Self::Smooth => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackMatchMode {
    StrictKindOnly,
    CompatibleFallback,
    ExplicitMapOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutoCreatePolicy {
    Forbid,
    CreateMissingOnly,
    AlwaysCreateNew,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockedTrackPolicy {
    ErrorOnLocked,
    SkipLockedEntry,
    RedirectToNewTrack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PasteArbitrationMode {
    Overwrite,
    InsertRipple,
    BlendMerge,
}

impl PasteArbitrationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Overwrite => "覆盖仲裁",
            Self::InsertRipple => "插入波纹仲裁",
            Self::BlendMerge => "混合合并仲裁",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationMergePolicy {
    ReplaceInRange,
    KeepExisting,
    PreferIncomingOnSameOffset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasteRemapError {
    EmptyPackage,
    InvalidSampleRate(u32),
    SampleRateMismatch {
        package_hz: u32,
        timeline_hz: u32,
    },
    DuplicateSlotIndex(usize),
    InvalidSampleRange {
        start: u64,
        length: u64,
    },
    ArithmeticOverflow(&'static str),
    InvalidChannelCount(u16),
    InvalidFadeBounds {
        fade_in: u64,
        fade_out: u64,
        length: u64,
    },
    InvalidMidiPitch(u8),
    InvalidMidiVelocity(u8),
    InvalidMidiChannel(u8),
    InvalidAutomationPointOffset {
        offset: u64,
        length: u64,
    },
    EmptyTrackName,
    EmptyAssetKey,
    EmptyParameterName,
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    AnchorTrackNotFound(TrackId),
    ExplicitTargetNotFound {
        source_track_id: TrackId,
        target_track_id: TrackId,
    },
    DuplicateTargetTrackAssignment(TrackId),
    IncompatibleTrackKind {
        source_track_id: TrackId,
        source_kind: TrackKind,
        target_track_id: TrackId,
        target_kind: TrackKind,
        reason: &'static str,
    },
    TargetTrackLocked {
        source_track_id: TrackId,
        target_track_id: TrackId,
    },
    NoMatchingTrackAutoCreateForbidden {
        source_track_id: TrackId,
        source_kind: TrackKind,
    },
    MaxNewTracksExceeded {
        needed: usize,
        limit: usize,
    },
    UndoStackEmpty,
    UndoTransactionNotFound(UndoTransactionId),
    UndoFingerprintMismatch {
        tx_id: UndoTransactionId,
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for PasteRemapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPackage => write!(f, "剪贴板包不能为空，至少需要包含一条源轨道条目"),
            Self::InvalidSampleRate(hz) => {
                write!(
                    f,
                    "采样率 {hz} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::SampleRateMismatch {
                package_hz,
                timeline_hz,
            } => write!(
                f,
                "剪贴板采样率 {package_hz} Hz 与目标时间轴采样率 {timeline_hz} Hz 不一致"
            ),
            Self::DuplicateSlotIndex(idx) => write!(f, "剪贴板条目槽位索引 {idx} 重复"),
            Self::InvalidSampleRange { start, length } => {
                write!(
                    f,
                    "非法采样区间：起点 {start}，长度 {length}（长度必须大于 0 且不可溢出）"
                )
            }
            Self::ArithmeticOverflow(op) => write!(f, "采样位置计算发生整数溢出：{op}"),
            Self::InvalidChannelCount(ch) => {
                write!(f, "音频声道数 {ch} 超出有效范围（1..={MAX_CLIP_CHANNELS}）")
            }
            Self::InvalidFadeBounds {
                fade_in,
                fade_out,
                length,
            } => write!(
                f,
                "淡入淡出长度越界：淡入 {fade_in} + 淡出 {fade_out} > 片段长度 {length}"
            ),
            Self::InvalidMidiPitch(p) => {
                write!(f, "MIDI 音高 {p} 超出有效范围（0..={MAX_MIDI_VALUE}）")
            }
            Self::InvalidMidiVelocity(v) => {
                write!(f, "MIDI 力度 {v} 超出有效范围（0..={MAX_MIDI_VALUE}）")
            }
            Self::InvalidMidiChannel(c) => {
                write!(f, "MIDI 通道 {c} 超出有效范围（0..={MAX_MIDI_CHANNEL}）")
            }
            Self::InvalidAutomationPointOffset { offset, length } => {
                write!(f, "自动化控制点偏移 {offset} 超出区间长度 {length}")
            }
            Self::EmptyTrackName => write!(f, "轨道名称不能为空"),
            Self::EmptyAssetKey => write!(f, "音频素材键名不能为空"),
            Self::EmptyParameterName => write!(f, "自动化参数名称不能为空"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "剪贴板包校验和不匹配：预期 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::AnchorTrackNotFound(id) => write!(f, "未找到锚点目标轨道 {:?}", id),
            Self::ExplicitTargetNotFound {
                source_track_id,
                target_track_id,
            } => write!(
                f,
                "显式重映射失败：源轨道 {:?} 指定的目标轨道 {:?} 不存在",
                source_track_id, target_track_id
            ),
            Self::DuplicateTargetTrackAssignment(id) => {
                write!(f, "多个源轨道被同时重映射到同一目标轨道 {:?}", id)
            }
            Self::IncompatibleTrackKind {
                source_track_id,
                source_kind,
                target_track_id,
                target_kind,
                reason,
            } => write!(
                f,
                "轨道类型不兼容：源轨道 {:?}（{}）无法粘贴到目标轨道 {:?}（{}），原因：{reason}",
                source_track_id,
                source_kind.label_zh(),
                target_track_id,
                target_kind.label_zh()
            ),
            Self::TargetTrackLocked {
                source_track_id,
                target_track_id,
            } => write!(
                f,
                "目标轨道 {:?} 已锁定，无法接收源轨道 {:?} 的粘贴内容",
                target_track_id, source_track_id
            ),
            Self::NoMatchingTrackAutoCreateForbidden {
                source_track_id,
                source_kind,
            } => write!(
                f,
                "未找到与源轨道 {:?}（{}）匹配的目标轨道，且当前策略禁止自动新建轨道",
                source_track_id,
                source_kind.label_zh()
            ),
            Self::MaxNewTracksExceeded { needed, limit } => {
                write!(f, "需要自动新建 {needed} 条轨道，超过上限 {limit}")
            }
            Self::UndoStackEmpty => write!(f, "撤销日志为空，没有可回滚的粘贴事务"),
            Self::UndoTransactionNotFound(tx_id) => {
                write!(f, "未在撤销日志中找到目标事务 {:?}", tx_id)
            }
            Self::UndoFingerprintMismatch {
                tx_id,
                expected,
                actual,
            } => write!(
                f,
                "撤销事务 {:?} 前状态指纹不一致：预期 {expected:#018x}，实际 {actual:#018x}",
                tx_id
            ),
        }
    }
}

impl Error for PasteRemapError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRange {
    pub start: u64,
    pub length: u64,
}

impl SampleRange {
    pub fn new(start: u64, length: u64) -> Result<Self, PasteRemapError> {
        if length == 0 {
            return Err(PasteRemapError::InvalidSampleRange { start, length });
        }
        if start.checked_add(length).is_none() {
            return Err(PasteRemapError::InvalidSampleRange { start, length });
        }
        Ok(Self { start, length })
    }

    pub fn end(self) -> Result<u64, PasteRemapError> {
        self.start
            .checked_add(self.length)
            .ok_or(PasteRemapError::ArithmeticOverflow("计算采样区间终点"))
    }

    pub fn overlaps(self, other: Self) -> Result<bool, PasteRemapError> {
        let a_end = self.end()?;
        let b_end = other.end()?;
        Ok(self.start < b_end && other.start < a_end)
    }

    pub fn shift_forward(self, delta: u64) -> Result<Self, PasteRemapError> {
        let new_start = self
            .start
            .checked_add(delta)
            .ok_or(PasteRemapError::ArithmeticOverflow("后移采样区间起点"))?;
        Self::new(new_start, self.length)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioClipPayload {
    pub source_clip_id: ClipId,
    pub asset_key: String,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub relative_range: SampleRange,
    pub gain_milli_db: i32,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
}

impl AudioClipPayload {
    pub fn validate(&self) -> Result<(), PasteRemapError> {
        if self.asset_key.trim().is_empty() {
            return Err(PasteRemapError::EmptyAssetKey);
        }
        if self.channels == 0 || self.channels > MAX_CLIP_CHANNELS {
            return Err(PasteRemapError::InvalidChannelCount(self.channels));
        }
        validate_sample_rate(self.sample_rate_hz)?;
        self.relative_range.end()?;
        let total_fade = self
            .fade_in_samples
            .checked_add(self.fade_out_samples)
            .ok_or(PasteRemapError::ArithmeticOverflow("计算淡入淡出总长度"))?;
        if total_fade > self.relative_range.length {
            return Err(PasteRemapError::InvalidFadeBounds {
                fade_in: self.fade_in_samples,
                fade_out: self.fade_out_samples,
                length: self.relative_range.length,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiNoteEvent {
    pub offset_samples: u64,
    pub duration_samples: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self, clip_length: u64) -> Result<(), PasteRemapError> {
        if self.pitch > MAX_MIDI_VALUE {
            return Err(PasteRemapError::InvalidMidiPitch(self.pitch));
        }
        if self.velocity > MAX_MIDI_VALUE {
            return Err(PasteRemapError::InvalidMidiVelocity(self.velocity));
        }
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(PasteRemapError::InvalidMidiChannel(self.channel));
        }
        if self.duration_samples == 0 {
            return Err(PasteRemapError::InvalidSampleRange {
                start: self.offset_samples,
                length: self.duration_samples,
            });
        }
        let end = self
            .offset_samples
            .checked_add(self.duration_samples)
            .ok_or(PasteRemapError::ArithmeticOverflow(
                "计算 MIDI 音符结束偏移",
            ))?;
        if end > clip_length {
            return Err(PasteRemapError::InvalidSampleRange {
                start: self.offset_samples,
                length: self.duration_samples,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiClipPayload {
    pub source_clip_id: ClipId,
    pub relative_range: SampleRange,
    pub transpose_semitones: i8,
    pub notes: Vec<MidiNoteEvent>,
}

impl MidiClipPayload {
    pub fn validate(&self) -> Result<(), PasteRemapError> {
        self.relative_range.end()?;
        for note in &self.notes {
            note.validate(self.relative_range.length)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AutomationPoint {
    pub offset_samples: u64,
    pub value_milli: i64,
    pub curve_kind: AutomationCurveKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationSegmentPayload {
    pub source_lane_id: AutomationLaneId,
    pub parameter_id: ParameterId,
    pub parameter_name: String,
    pub relative_range: SampleRange,
    pub points: Vec<AutomationPoint>,
}

impl AutomationSegmentPayload {
    pub fn validate(&self) -> Result<(), PasteRemapError> {
        if self.parameter_name.trim().is_empty() {
            return Err(PasteRemapError::EmptyParameterName);
        }
        self.relative_range.end()?;
        for pt in &self.points {
            if pt.offset_samples > self.relative_range.length {
                return Err(PasteRemapError::InvalidAutomationPointOffset {
                    offset: pt.offset_samples,
                    length: self.relative_range.length,
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardTrackEntry {
    pub slot_index: usize,
    pub source_track_id: TrackId,
    pub source_track_name: String,
    pub source_track_kind: TrackKind,
    pub audio_clips: Vec<AudioClipPayload>,
    pub midi_clips: Vec<MidiClipPayload>,
    pub automation_segments: Vec<AutomationSegmentPayload>,
}

impl ClipboardTrackEntry {
    pub fn content_kinds(&self) -> BTreeSet<ContentKind> {
        let mut set = BTreeSet::new();
        if !self.audio_clips.is_empty() {
            set.insert(ContentKind::Audio);
        }
        if !self.midi_clips.is_empty() {
            set.insert(ContentKind::Midi);
        }
        if !self.automation_segments.is_empty() {
            set.insert(ContentKind::Automation);
        }
        set
    }

    pub fn validate(&self) -> Result<(), PasteRemapError> {
        if self.source_track_name.trim().is_empty() {
            return Err(PasteRemapError::EmptyTrackName);
        }
        for clip in &self.audio_clips {
            clip.validate()?;
        }
        for clip in &self.midi_clips {
            clip.validate()?;
        }
        for seg in &self.automation_segments {
            seg.validate()?;
        }
        Ok(())
    }

    pub fn total_span_end(&self) -> Result<u64, PasteRemapError> {
        let mut max_end = 0u64;
        for clip in &self.audio_clips {
            let end = clip.relative_range.end()?;
            if end > max_end {
                max_end = end;
            }
        }
        for clip in &self.midi_clips {
            let end = clip.relative_range.end()?;
            if end > max_end {
                max_end = end;
            }
        }
        for seg in &self.automation_segments {
            let end = seg.relative_range.end()?;
            if end > max_end {
                max_end = end;
            }
        }
        Ok(max_end)
    }

    pub fn required_track_kind(&self) -> TrackKind {
        let kinds = self.content_kinds();
        if kinds.contains(&ContentKind::Midi) {
            TrackKind::MidiInstrument
        } else if kinds.contains(&ContentKind::Audio) {
            let has_multi_ch = self.audio_clips.iter().any(|c| c.channels > 1);
            if has_multi_ch {
                TrackKind::AudioStereo
            } else {
                TrackKind::AudioMono
            }
        } else if kinds.contains(&ContentKind::Automation) {
            self.source_track_kind
        } else {
            self.source_track_kind
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardPackage {
    pub package_id: PackageId,
    pub origin_sample_rate_hz: u32,
    pub anchor_sample: u64,
    pub entries: Vec<ClipboardTrackEntry>,
    pub checksum_fnv64: u64,
}

impl ClipboardPackage {
    pub fn build(
        package_id: PackageId,
        origin_sample_rate_hz: u32,
        anchor_sample: u64,
        entries: Vec<ClipboardTrackEntry>,
    ) -> Result<Self, PasteRemapError> {
        let mut pkg = Self {
            package_id,
            origin_sample_rate_hz,
            anchor_sample,
            entries,
            checksum_fnv64: 0,
        };
        pkg.validate_structure()?;
        pkg.checksum_fnv64 = pkg.compute_checksum();
        Ok(pkg)
    }

    pub fn validate_structure(&self) -> Result<(), PasteRemapError> {
        validate_sample_rate(self.origin_sample_rate_hz)?;
        if self.entries.is_empty() {
            return Err(PasteRemapError::EmptyPackage);
        }
        let mut seen_slots = BTreeSet::new();
        for entry in &self.entries {
            if !seen_slots.insert(entry.slot_index) {
                return Err(PasteRemapError::DuplicateSlotIndex(entry.slot_index));
            }
            entry.validate()?;
        }
        Ok(())
    }

    pub fn verify_checksum(&self) -> Result<(), PasteRemapError> {
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv64 {
            return Err(PasteRemapError::ChecksumMismatch {
                expected: self.checksum_fnv64,
                actual,
            });
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_u64(&mut h, self.package_id.0);
        fnv_u32(&mut h, self.origin_sample_rate_hz);
        fnv_u64(&mut h, self.anchor_sample);
        fnv_u64(&mut h, self.entries.len() as u64);
        for entry in &self.entries {
            fnv_u64(&mut h, entry.slot_index as u64);
            fnv_u64(&mut h, entry.source_track_id.0);
            fnv_str(&mut h, &entry.source_track_name);
            fnv_str(&mut h, entry.source_track_kind.label_zh());
            fnv_u64(&mut h, entry.audio_clips.len() as u64);
            for clip in &entry.audio_clips {
                fnv_u64(&mut h, clip.source_clip_id.0);
                fnv_str(&mut h, &clip.asset_key);
                fnv_u16(&mut h, clip.channels);
                fnv_u32(&mut h, clip.sample_rate_hz);
                fnv_u64(&mut h, clip.relative_range.start);
                fnv_u64(&mut h, clip.relative_range.length);
                fnv_i32(&mut h, clip.gain_milli_db);
                fnv_u64(&mut h, clip.fade_in_samples);
                fnv_u64(&mut h, clip.fade_out_samples);
            }
            fnv_u64(&mut h, entry.midi_clips.len() as u64);
            for clip in &entry.midi_clips {
                fnv_u64(&mut h, clip.source_clip_id.0);
                fnv_u64(&mut h, clip.relative_range.start);
                fnv_u64(&mut h, clip.relative_range.length);
                fnv_u8(&mut h, clip.transpose_semitones as u8);
                fnv_u64(&mut h, clip.notes.len() as u64);
                for note in &clip.notes {
                    fnv_u64(&mut h, note.offset_samples);
                    fnv_u64(&mut h, note.duration_samples);
                    fnv_u8(&mut h, note.pitch);
                    fnv_u8(&mut h, note.velocity);
                    fnv_u8(&mut h, note.channel);
                }
            }
            fnv_u64(&mut h, entry.automation_segments.len() as u64);
            for seg in &entry.automation_segments {
                fnv_u64(&mut h, seg.source_lane_id.0);
                fnv_u64(&mut h, seg.parameter_id.0);
                fnv_str(&mut h, &seg.parameter_name);
                fnv_u64(&mut h, seg.relative_range.start);
                fnv_u64(&mut h, seg.relative_range.length);
                fnv_u64(&mut h, seg.points.len() as u64);
                for pt in &seg.points {
                    fnv_u64(&mut h, pt.offset_samples);
                    fnv_i64(&mut h, pt.value_milli);
                    fnv_u8(&mut h, pt.curve_kind.code());
                }
            }
        }
        h
    }

    pub fn total_span(&self) -> Result<u64, PasteRemapError> {
        let mut max_end = 0u64;
        for entry in &self.entries {
            let end = entry.total_span_end()?;
            if end > max_end {
                max_end = end;
            }
        }
        Ok(max_end)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioClipRecord {
    pub id: ClipId,
    pub asset_key: String,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub range: SampleRange,
    pub gain_milli_db: i32,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiClipRecord {
    pub id: ClipId,
    pub range: SampleRange,
    pub transpose_semitones: i8,
    pub notes: Vec<MidiNoteEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationSegmentRecord {
    pub id: AutomationLaneId,
    pub parameter_id: ParameterId,
    pub parameter_name: String,
    pub range: SampleRange,
    pub points: Vec<AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetTrack {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub locked: bool,
    pub muted: bool,
    pub audio_clips: BTreeMap<ClipId, AudioClipRecord>,
    pub midi_clips: BTreeMap<ClipId, MidiClipRecord>,
    pub automation_segments: BTreeMap<AutomationLaneId, AutomationSegmentRecord>,
}

impl TargetTrack {
    pub fn empty(id: TrackId, name: String, kind: TrackKind) -> Self {
        Self {
            id,
            name,
            kind,
            locked: false,
            muted: false,
            audio_clips: BTreeMap::new(),
            midi_clips: BTreeMap::new(),
            automation_segments: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineState {
    pub sample_rate_hz: u32,
    pub track_order: Vec<TrackId>,
    pub tracks: BTreeMap<TrackId, TargetTrack>,
    pub next_track_id: u64,
    pub next_clip_id: u64,
    pub next_lane_id: u64,
    pub next_tx_id: u64,
}

impl TimelineState {
    pub fn new(sample_rate_hz: u32) -> Result<Self, PasteRemapError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            track_order: Vec::new(),
            tracks: BTreeMap::new(),
            next_track_id: 1,
            next_clip_id: 1,
            next_lane_id: 1,
            next_tx_id: 1,
        })
    }

    pub fn add_track(&mut self, name: String, kind: TrackKind) -> Result<TrackId, PasteRemapError> {
        if name.trim().is_empty() {
            return Err(PasteRemapError::EmptyTrackName);
        }
        let id = TrackId(self.next_track_id);
        self.next_track_id = self
            .next_track_id
            .checked_add(1)
            .ok_or(PasteRemapError::ArithmeticOverflow("分配轨道编号"))?;
        self.tracks.insert(id, TargetTrack::empty(id, name, kind));
        self.track_order.push(id);
        Ok(id)
    }

    pub fn allocate_clip_id(&mut self) -> Result<ClipId, PasteRemapError> {
        let id = ClipId(self.next_clip_id);
        self.next_clip_id = self
            .next_clip_id
            .checked_add(1)
            .ok_or(PasteRemapError::ArithmeticOverflow("分配片段编号"))?;
        Ok(id)
    }

    pub fn allocate_lane_id(&mut self) -> Result<AutomationLaneId, PasteRemapError> {
        let id = AutomationLaneId(self.next_lane_id);
        self.next_lane_id = self
            .next_lane_id
            .checked_add(1)
            .ok_or(PasteRemapError::ArithmeticOverflow("分配自动化泳道编号"))?;
        Ok(id)
    }

    pub fn allocate_tx_id(&mut self) -> Result<UndoTransactionId, PasteRemapError> {
        let id = UndoTransactionId(self.next_tx_id);
        self.next_tx_id = self
            .next_tx_id
            .checked_add(1)
            .ok_or(PasteRemapError::ArithmeticOverflow("分配撤销事务编号"))?;
        Ok(id)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_u32(&mut h, self.sample_rate_hz);
        fnv_u64(&mut h, self.track_order.len() as u64);
        for tid in &self.track_order {
            fnv_u64(&mut h, tid.0);
        }
        fnv_u64(&mut h, self.tracks.len() as u64);
        for (tid, track) in &self.tracks {
            fnv_u64(&mut h, tid.0);
            fnv_str(&mut h, &track.name);
            fnv_str(&mut h, track.kind.label_zh());
            fnv_u8(&mut h, u8::from(track.locked));
            fnv_u8(&mut h, u8::from(track.muted));
            fnv_u64(&mut h, track.audio_clips.len() as u64);
            for (cid, c) in &track.audio_clips {
                fnv_u64(&mut h, cid.0);
                fnv_str(&mut h, &c.asset_key);
                fnv_u16(&mut h, c.channels);
                fnv_u32(&mut h, c.sample_rate_hz);
                fnv_u64(&mut h, c.range.start);
                fnv_u64(&mut h, c.range.length);
                fnv_i32(&mut h, c.gain_milli_db);
                fnv_u64(&mut h, c.fade_in_samples);
                fnv_u64(&mut h, c.fade_out_samples);
            }
            fnv_u64(&mut h, track.midi_clips.len() as u64);
            for (cid, c) in &track.midi_clips {
                fnv_u64(&mut h, cid.0);
                fnv_u64(&mut h, c.range.start);
                fnv_u64(&mut h, c.range.length);
                fnv_u8(&mut h, c.transpose_semitones as u8);
                fnv_u64(&mut h, c.notes.len() as u64);
                for n in &c.notes {
                    fnv_u64(&mut h, n.offset_samples);
                    fnv_u64(&mut h, n.duration_samples);
                    fnv_u8(&mut h, n.pitch);
                    fnv_u8(&mut h, n.velocity);
                    fnv_u8(&mut h, n.channel);
                }
            }
            fnv_u64(&mut h, track.automation_segments.len() as u64);
            for (lid, seg) in &track.automation_segments {
                fnv_u64(&mut h, lid.0);
                fnv_u64(&mut h, seg.parameter_id.0);
                fnv_str(&mut h, &seg.parameter_name);
                fnv_u64(&mut h, seg.range.start);
                fnv_u64(&mut h, seg.range.length);
                fnv_u64(&mut h, seg.points.len() as u64);
                for pt in &seg.points {
                    fnv_u64(&mut h, pt.offset_samples);
                    fnv_i64(&mut h, pt.value_milli);
                    fnv_u8(&mut h, pt.curve_kind.code());
                }
            }
        }
        fnv_u64(&mut h, self.next_track_id);
        fnv_u64(&mut h, self.next_clip_id);
        fnv_u64(&mut h, self.next_lane_id);
        h
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasteOptions {
    pub anchor_track_id: TrackId,
    pub paste_start_sample: u64,
    pub match_mode: TrackMatchMode,
    pub auto_create: AutoCreatePolicy,
    pub locked_policy: LockedTrackPolicy,
    pub arbitration: PasteArbitrationMode,
    pub automation_merge: AutomationMergePolicy,
    pub explicit_remap: BTreeMap<TrackId, TrackId>,
    pub allow_sample_rate_mismatch: bool,
    pub max_new_tracks: usize,
}

impl PasteOptions {
    pub fn default_at(anchor_track_id: TrackId, paste_start_sample: u64) -> Self {
        Self {
            anchor_track_id,
            paste_start_sample,
            match_mode: TrackMatchMode::CompatibleFallback,
            auto_create: AutoCreatePolicy::CreateMissingOnly,
            locked_policy: LockedTrackPolicy::ErrorOnLocked,
            arbitration: PasteArbitrationMode::Overwrite,
            automation_merge: AutomationMergePolicy::PreferIncomingOnSameOffset,
            explicit_remap: BTreeMap::new(),
            allow_sample_rate_mismatch: false,
            max_new_tracks: 64,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemapAction {
    MatchedExisting {
        target_track_id: TrackId,
        compatible_conversion: bool,
        warning_zh: Option<String>,
    },
    CreateNew {
        planned_kind: TrackKind,
        planned_name: String,
        insert_after: Option<TrackId>,
    },
    SkippedLocked {
        locked_target_id: TrackId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackMappingPlan {
    pub slot_index: usize,
    pub source_track_id: TrackId,
    pub source_track_name: String,
    pub source_track_kind: TrackKind,
    pub content_kinds: BTreeSet<ContentKind>,
    pub action: RemapAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictResolutionRecord {
    pub track_id: TrackId,
    pub content_kind: ContentKind,
    pub mode: PasteArbitrationMode,
    pub affected_existing_count: usize,
    pub shifted_existing_count: usize,
    pub trimmed_existing_count: usize,
    pub removed_existing_count: usize,
    pub merged_points_count: usize,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastePlan {
    pub package_id: PackageId,
    pub paste_start_sample: u64,
    pub package_span: u64,
    pub track_mappings: Vec<TrackMappingPlan>,
    pub new_tracks_needed: usize,
    pub warnings_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasteExecutionReport {
    pub tx_id: UndoTransactionId,
    pub plan: PastePlan,
    pub created_track_ids: Vec<TrackId>,
    pub conflicts: Vec<ConflictResolutionRecord>,
    pub inserted_audio_clips: usize,
    pub inserted_midi_clips: usize,
    pub inserted_automation_segments: usize,
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoEntry {
    pub tx_id: UndoTransactionId,
    pub package_id: PackageId,
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
    pub previous_track_order: Vec<TrackId>,
    pub previous_tracks: BTreeMap<TrackId, TargetTrack>,
    pub previous_next_track_id: u64,
    pub previous_next_clip_id: u64,
    pub previous_next_lane_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoJournal {
    pub max_depth: usize,
    pub entries: Vec<UndoEntry>,
}

impl UndoJournal {
    pub fn new(max_depth: usize) -> Self {
        Self {
            max_depth,
            entries: Vec::new(),
        }
    }

    pub fn push(&mut self, entry: UndoEntry) {
        if self.max_depth == 0 {
            return;
        }
        if self.entries.len() >= self.max_depth {
            self.entries.remove(0);
        }
        self.entries.push(entry);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

fn validate_sample_rate(hz: u32) -> Result<(), PasteRemapError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
        return Err(PasteRemapError::InvalidSampleRate(hz));
    }
    Ok(())
}

fn fnv_byte(h: &mut u64, b: u8) {
    *h ^= u64::from(b);
    *h = h.wrapping_mul(FNV_PRIME);
}

fn fnv_u8(h: &mut u64, v: u8) {
    fnv_byte(h, v);
}

fn fnv_u16(h: &mut u64, v: u16) {
    for b in v.to_le_bytes() {
        fnv_byte(h, b);
    }
}

fn fnv_u32(h: &mut u64, v: u32) {
    for b in v.to_le_bytes() {
        fnv_byte(h, b);
    }
}

fn fnv_i32(h: &mut u64, v: i32) {
    for b in v.to_le_bytes() {
        fnv_byte(h, b);
    }
}

fn fnv_u64(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        fnv_byte(h, b);
    }
}

fn fnv_i64(h: &mut u64, v: i64) {
    for b in v.to_le_bytes() {
        fnv_byte(h, b);
    }
}

fn fnv_str(h: &mut u64, s: &str) {
    fnv_u64(h, s.len() as u64);
    for b in s.as_bytes() {
        fnv_byte(h, *b);
    }
}

fn check_track_compatibility(
    entry: &ClipboardTrackEntry,
    target_kind: TrackKind,
    match_mode: TrackMatchMode,
) -> Result<(bool, Option<String>), &'static str> {
    let contents = entry.content_kinds();
    let has_audio = contents.contains(&ContentKind::Audio);
    let has_midi = contents.contains(&ContentKind::Midi);
    let has_auto = contents.contains(&ContentKind::Automation);

    if has_audio && !target_kind.accepts_audio() {
        return Err("目标轨道不支持音频片段");
    }
    if has_midi && !target_kind.accepts_midi() {
        return Err("目标轨道不支持 MIDI 片段");
    }
    if has_auto && !target_kind.accepts_automation() {
        return Err("目标轨道不支持自动化数据");
    }

    if entry.source_track_kind == target_kind {
        return Ok((false, None));
    }

    match match_mode {
        TrackMatchMode::StrictKindOnly => Err("严格模式要求源轨道与目标轨道类型完全一致"),
        TrackMatchMode::CompatibleFallback | TrackMatchMode::ExplicitMapOnly => {
            if entry.source_track_kind == TrackKind::AudioMono
                && target_kind == TrackKind::AudioStereo
            {
                return Ok((
                    true,
                    Some("单声道音频已兼容提升映射至立体声轨道（双声道平衡复制）".to_string()),
                ));
            }
            if entry.source_track_kind == TrackKind::AudioStereo
                && target_kind == TrackKind::AudioMono
            {
                return Ok((
                    true,
                    Some("立体声音频已兼容降混映射至单声道轨道".to_string()),
                ));
            }
            if !has_audio && !has_midi && has_auto {
                return Ok((
                    true,
                    Some("纯自动化内容已兼容重映射至目标轨道参数泳道".to_string()),
                ));
            }
            if entry.source_track_kind == TrackKind::BusReturn
                && target_kind == TrackKind::Master
                && !has_audio
                && !has_midi
            {
                return Ok((true, Some("总线返回自动化已兼容映射至主输出轨".to_string())));
            }
            Err("源轨道内容无法与目标轨道类型建立兼容映射")
        }
    }
}

pub fn build_paste_plan(
    timeline: &TimelineState,
    package: &ClipboardPackage,
    options: &PasteOptions,
) -> Result<PastePlan, PasteRemapError> {
    package.validate_structure()?;
    package.verify_checksum()?;

    if package.origin_sample_rate_hz != timeline.sample_rate_hz
        && !options.allow_sample_rate_mismatch
    {
        return Err(PasteRemapError::SampleRateMismatch {
            package_hz: package.origin_sample_rate_hz,
            timeline_hz: timeline.sample_rate_hz,
        });
    }

    let anchor_pos = timeline
        .track_order
        .iter()
        .position(|id| *id == options.anchor_track_id)
        .ok_or(PasteRemapError::AnchorTrackNotFound(
            options.anchor_track_id,
        ))?;

    let package_span = package.total_span()?;
    options
        .paste_start_sample
        .checked_add(package_span)
        .ok_or(PasteRemapError::ArithmeticOverflow("校验粘贴区间终点"))?;

    let mut sorted_entries: Vec<&ClipboardTrackEntry> = package.entries.iter().collect();
    sorted_entries.sort_by_key(|e| e.slot_index);

    let mut used_targets = BTreeSet::new();
    let mut track_mappings = Vec::with_capacity(sorted_entries.len());
    let mut warnings_zh = Vec::new();
    let mut new_tracks_needed = 0usize;

    if package.origin_sample_rate_hz != timeline.sample_rate_hz {
        warnings_zh.push(format!(
            "采样率不一致：剪贴板 {} Hz -> 目标时间轴 {} Hz（已允许跨采样率映射）",
            package.origin_sample_rate_hz, timeline.sample_rate_hz
        ));
    }

    let mut last_insert_anchor = Some(options.anchor_track_id);

    for entry in sorted_entries {
        let content_kinds = entry.content_kinds();

        if options.auto_create == AutoCreatePolicy::AlwaysCreateNew {
            new_tracks_needed += 1;
            let planned_kind = entry.required_track_kind();
            let planned_name = format!("{}_粘贴", entry.source_track_name);
            track_mappings.push(TrackMappingPlan {
                slot_index: entry.slot_index,
                source_track_id: entry.source_track_id,
                source_track_name: entry.source_track_name.clone(),
                source_track_kind: entry.source_track_kind,
                content_kinds,
                action: RemapAction::CreateNew {
                    planned_kind,
                    planned_name,
                    insert_after: last_insert_anchor,
                },
            });
            continue;
        }

        if let Some(&explicit_tid) = options.explicit_remap.get(&entry.source_track_id) {
            let target = timeline.tracks.get(&explicit_tid).ok_or(
                PasteRemapError::ExplicitTargetNotFound {
                    source_track_id: entry.source_track_id,
                    target_track_id: explicit_tid,
                },
            )?;
            if !used_targets.insert(explicit_tid) {
                return Err(PasteRemapError::DuplicateTargetTrackAssignment(
                    explicit_tid,
                ));
            }
            if target.locked {
                match options.locked_policy {
                    LockedTrackPolicy::ErrorOnLocked => {
                        return Err(PasteRemapError::TargetTrackLocked {
                            source_track_id: entry.source_track_id,
                            target_track_id: explicit_tid,
                        });
                    }
                    LockedTrackPolicy::SkipLockedEntry => {
                        warnings_zh.push(format!(
                            "目标轨道 {:?}（{}）已锁定，已跳过源轨道 {:?}",
                            explicit_tid, target.name, entry.source_track_id
                        ));
                        track_mappings.push(TrackMappingPlan {
                            slot_index: entry.slot_index,
                            source_track_id: entry.source_track_id,
                            source_track_name: entry.source_track_name.clone(),
                            source_track_kind: entry.source_track_kind,
                            content_kinds,
                            action: RemapAction::SkippedLocked {
                                locked_target_id: explicit_tid,
                            },
                        });
                        continue;
                    }
                    LockedTrackPolicy::RedirectToNewTrack => {
                        new_tracks_needed += 1;
                        let planned_kind = entry.required_track_kind();
                        let planned_name = format!("{}_解锁副本", entry.source_track_name);
                        warnings_zh.push(format!(
                            "目标轨道 {:?} 已锁定，已重定向自动新建轨道 {}",
                            explicit_tid, planned_name
                        ));
                        track_mappings.push(TrackMappingPlan {
                            slot_index: entry.slot_index,
                            source_track_id: entry.source_track_id,
                            source_track_name: entry.source_track_name.clone(),
                            source_track_kind: entry.source_track_kind,
                            content_kinds,
                            action: RemapAction::CreateNew {
                                planned_kind,
                                planned_name,
                                insert_after: Some(explicit_tid),
                            },
                        });
                        continue;
                    }
                }
            }
            let (compatible_conversion, warning_opt) =
                check_track_compatibility(entry, target.kind, options.match_mode).map_err(
                    |reason| PasteRemapError::IncompatibleTrackKind {
                        source_track_id: entry.source_track_id,
                        source_kind: entry.source_track_kind,
                        target_track_id: explicit_tid,
                        target_kind: target.kind,
                        reason,
                    },
                )?;
            if let Some(ref w) = warning_opt {
                warnings_zh.push(w.clone());
            }
            last_insert_anchor = Some(explicit_tid);
            track_mappings.push(TrackMappingPlan {
                slot_index: entry.slot_index,
                source_track_id: entry.source_track_id,
                source_track_name: entry.source_track_name.clone(),
                source_track_kind: entry.source_track_kind,
                content_kinds,
                action: RemapAction::MatchedExisting {
                    target_track_id: explicit_tid,
                    compatible_conversion,
                    warning_zh: warning_opt,
                },
            });
            continue;
        }

        if options.match_mode == TrackMatchMode::ExplicitMapOnly {
            match options.auto_create {
                AutoCreatePolicy::Forbid => {
                    return Err(PasteRemapError::NoMatchingTrackAutoCreateForbidden {
                        source_track_id: entry.source_track_id,
                        source_kind: entry.source_track_kind,
                    });
                }
                AutoCreatePolicy::CreateMissingOnly | AutoCreatePolicy::AlwaysCreateNew => {
                    new_tracks_needed += 1;
                    let planned_kind = entry.required_track_kind();
                    let planned_name = format!("{}_新建", entry.source_track_name);
                    track_mappings.push(TrackMappingPlan {
                        slot_index: entry.slot_index,
                        source_track_id: entry.source_track_id,
                        source_track_name: entry.source_track_name.clone(),
                        source_track_kind: entry.source_track_kind,
                        content_kinds,
                        action: RemapAction::CreateNew {
                            planned_kind,
                            planned_name,
                            insert_after: last_insert_anchor,
                        },
                    });
                    continue;
                }
            }
        }

        let mut matched: Option<(TrackId, bool, Option<String>)> = None;
        let mut locked_candidate: Option<TrackId> = None;

        for &candidate_tid in &timeline.track_order[anchor_pos..] {
            if used_targets.contains(&candidate_tid) {
                continue;
            }
            let Some(candidate) = timeline.tracks.get(&candidate_tid) else {
                continue;
            };
            if let Ok((compat, warn_opt)) =
                check_track_compatibility(entry, candidate.kind, options.match_mode)
            {
                if candidate.locked {
                    if locked_candidate.is_none() {
                        locked_candidate = Some(candidate_tid);
                    }
                    continue;
                }
                matched = Some((candidate_tid, compat, warn_opt));
                break;
            }
        }

        if let Some((tid, compatible_conversion, warning_opt)) = matched {
            used_targets.insert(tid);
            last_insert_anchor = Some(tid);
            if let Some(ref w) = warning_opt {
                warnings_zh.push(w.clone());
            }
            track_mappings.push(TrackMappingPlan {
                slot_index: entry.slot_index,
                source_track_id: entry.source_track_id,
                source_track_name: entry.source_track_name.clone(),
                source_track_kind: entry.source_track_kind,
                content_kinds,
                action: RemapAction::MatchedExisting {
                    target_track_id: tid,
                    compatible_conversion,
                    warning_zh: warning_opt,
                },
            });
            continue;
        }

        if let Some(locked_tid) = locked_candidate {
            match options.locked_policy {
                LockedTrackPolicy::ErrorOnLocked => {
                    return Err(PasteRemapError::TargetTrackLocked {
                        source_track_id: entry.source_track_id,
                        target_track_id: locked_tid,
                    });
                }
                LockedTrackPolicy::SkipLockedEntry => {
                    warnings_zh.push(format!(
                        "候选轨道 {:?} 已锁定，已跳过源轨道 {:?}",
                        locked_tid, entry.source_track_id
                    ));
                    track_mappings.push(TrackMappingPlan {
                        slot_index: entry.slot_index,
                        source_track_id: entry.source_track_id,
                        source_track_name: entry.source_track_name.clone(),
                        source_track_kind: entry.source_track_kind,
                        content_kinds,
                        action: RemapAction::SkippedLocked {
                            locked_target_id: locked_tid,
                        },
                    });
                    continue;
                }
                LockedTrackPolicy::RedirectToNewTrack => {
                    new_tracks_needed += 1;
                    let planned_kind = entry.required_track_kind();
                    let planned_name = format!("{}_解锁副本", entry.source_track_name);
                    warnings_zh.push(format!(
                        "候选轨道 {:?} 已锁定，已重定向自动新建轨道 {}",
                        locked_tid, planned_name
                    ));
                    track_mappings.push(TrackMappingPlan {
                        slot_index: entry.slot_index,
                        source_track_id: entry.source_track_id,
                        source_track_name: entry.source_track_name.clone(),
                        source_track_kind: entry.source_track_kind,
                        content_kinds,
                        action: RemapAction::CreateNew {
                            planned_kind,
                            planned_name,
                            insert_after: Some(locked_tid),
                        },
                    });
                    continue;
                }
            }
        }

        match options.auto_create {
            AutoCreatePolicy::Forbid => {
                return Err(PasteRemapError::NoMatchingTrackAutoCreateForbidden {
                    source_track_id: entry.source_track_id,
                    source_kind: entry.source_track_kind,
                });
            }
            AutoCreatePolicy::CreateMissingOnly | AutoCreatePolicy::AlwaysCreateNew => {
                new_tracks_needed += 1;
                let planned_kind = entry.required_track_kind();
                let planned_name = format!("{}_新建", entry.source_track_name);
                track_mappings.push(TrackMappingPlan {
                    slot_index: entry.slot_index,
                    source_track_id: entry.source_track_id,
                    source_track_name: entry.source_track_name.clone(),
                    source_track_kind: entry.source_track_kind,
                    content_kinds,
                    action: RemapAction::CreateNew {
                        planned_kind,
                        planned_name,
                        insert_after: last_insert_anchor,
                    },
                });
            }
        }
    }

    if new_tracks_needed > options.max_new_tracks {
        return Err(PasteRemapError::MaxNewTracksExceeded {
            needed: new_tracks_needed,
            limit: options.max_new_tracks,
        });
    }

    Ok(PastePlan {
        package_id: package.package_id,
        paste_start_sample: options.paste_start_sample,
        package_span,
        track_mappings,
        new_tracks_needed,
        warnings_zh,
    })
}

fn insert_track_after(
    track_order: &mut Vec<TrackId>,
    new_tid: TrackId,
    insert_after: Option<TrackId>,
) {
    if let Some(after_id) = insert_after
        && let Some(pos) = track_order.iter().position(|id| *id == after_id)
    {
        track_order.insert(pos + 1, new_tid);
        return;
    }
    track_order.push(new_tid);
}

fn apply_audio_arbitration(
    track: &mut TargetTrack,
    paste_range: SampleRange,
    mode: PasteArbitrationMode,
    next_clip_id: &mut u64,
) -> Result<Option<ConflictResolutionRecord>, PasteRemapError> {
    let mut affected = 0usize;
    let mut shifted = 0usize;
    let mut trimmed = 0usize;
    let mut removed = 0usize;

    match mode {
        PasteArbitrationMode::Overwrite => {
            let ids: Vec<ClipId> = track.audio_clips.keys().copied().collect();
            let mut splits_to_insert = Vec::new();
            for cid in ids {
                let Some(existing) = track.audio_clips.get(&cid).cloned() else {
                    continue;
                };
                if !existing.range.overlaps(paste_range)? {
                    continue;
                }
                affected += 1;
                let ex_start = existing.range.start;
                let ex_end = existing.range.end()?;
                let p_start = paste_range.start;
                let p_end = paste_range.end()?;
                if ex_start >= p_start && ex_end <= p_end {
                    track.audio_clips.remove(&cid);
                    removed += 1;
                } else if ex_start < p_start && ex_end > p_end {
                    let left_range = SampleRange::new(ex_start, p_start - ex_start)?;
                    let right_range = SampleRange::new(p_end, ex_end - p_end)?;
                    if let Some(slot) = track.audio_clips.get_mut(&cid) {
                        slot.range = left_range;
                        slot.fade_out_samples = slot.fade_out_samples.min(left_range.length);
                    }
                    let right_id = ClipId(*next_clip_id);
                    *next_clip_id = next_clip_id
                        .checked_add(1)
                        .ok_or(PasteRemapError::ArithmeticOverflow("分配分割音频片段编号"))?;
                    splits_to_insert.push(AudioClipRecord {
                        id: right_id,
                        asset_key: existing.asset_key,
                        channels: existing.channels,
                        sample_rate_hz: existing.sample_rate_hz,
                        range: right_range,
                        gain_milli_db: existing.gain_milli_db,
                        fade_in_samples: existing.fade_in_samples.min(right_range.length),
                        fade_out_samples: existing.fade_out_samples.min(right_range.length),
                    });
                    trimmed += 1;
                } else if ex_start < p_start {
                    let new_len = p_start - ex_start;
                    if let Some(slot) = track.audio_clips.get_mut(&cid) {
                        slot.range = SampleRange::new(ex_start, new_len)?;
                        slot.fade_out_samples = slot.fade_out_samples.min(new_len);
                    }
                    trimmed += 1;
                } else {
                    let new_len = ex_end - p_end;
                    if let Some(slot) = track.audio_clips.get_mut(&cid) {
                        slot.range = SampleRange::new(p_end, new_len)?;
                        slot.fade_in_samples = slot.fade_in_samples.min(new_len);
                    }
                    trimmed += 1;
                }
            }
            for rec in splits_to_insert {
                track.audio_clips.insert(rec.id, rec);
            }
        }
        PasteArbitrationMode::InsertRipple => {
            let p_start = paste_range.start;
            let shift_len = paste_range.length;
            let ids: Vec<ClipId> = track.audio_clips.keys().copied().collect();
            for cid in ids {
                if let Some(slot) = track.audio_clips.get_mut(&cid)
                    && slot.range.start >= p_start
                {
                    slot.range = slot.range.shift_forward(shift_len)?;
                    affected += 1;
                    shifted += 1;
                }
            }
        }
        PasteArbitrationMode::BlendMerge => {
            for existing in track.audio_clips.values() {
                if existing.range.overlaps(paste_range)? {
                    affected += 1;
                }
            }
        }
    }

    if affected == 0 {
        return Ok(None);
    }

    Ok(Some(ConflictResolutionRecord {
        track_id: track.id,
        content_kind: ContentKind::Audio,
        mode,
        affected_existing_count: affected,
        shifted_existing_count: shifted,
        trimmed_existing_count: trimmed,
        removed_existing_count: removed,
        merged_points_count: 0,
        detail_zh: format!(
            "音频{}：影响 {affected} 条既有片段（移除 {removed}，裁剪 {trimmed}，后移 {shifted}）",
            mode.label_zh()
        ),
    }))
}

fn apply_midi_arbitration(
    track: &mut TargetTrack,
    paste_range: SampleRange,
    mode: PasteArbitrationMode,
) -> Result<Option<ConflictResolutionRecord>, PasteRemapError> {
    let mut affected = 0usize;
    let mut shifted = 0usize;
    let mut trimmed = 0usize;
    let mut removed = 0usize;

    match mode {
        PasteArbitrationMode::Overwrite => {
            let ids: Vec<ClipId> = track.midi_clips.keys().copied().collect();
            for cid in ids {
                let Some(existing) = track.midi_clips.get(&cid).cloned() else {
                    continue;
                };
                if !existing.range.overlaps(paste_range)? {
                    continue;
                }
                affected += 1;
                let ex_start = existing.range.start;
                let ex_end = existing.range.end()?;
                let p_start = paste_range.start;
                let p_end = paste_range.end()?;
                if ex_start >= p_start && ex_end <= p_end {
                    track.midi_clips.remove(&cid);
                    removed += 1;
                } else if ex_start < p_start {
                    let new_len = p_start - ex_start;
                    if let Some(slot) = track.midi_clips.get_mut(&cid) {
                        slot.range = SampleRange::new(ex_start, new_len)?;
                        slot.notes.retain(|n| n.offset_samples < new_len);
                        for n in &mut slot.notes {
                            if n.offset_samples + n.duration_samples > new_len {
                                n.duration_samples = new_len - n.offset_samples;
                            }
                        }
                    }
                    trimmed += 1;
                } else {
                    let delta = p_end - ex_start;
                    let new_len = ex_end - p_end;
                    if let Some(slot) = track.midi_clips.get_mut(&cid) {
                        slot.range = SampleRange::new(p_end, new_len)?;
                        slot.notes
                            .retain(|n| n.offset_samples + n.duration_samples > delta);
                        for n in &mut slot.notes {
                            if n.offset_samples < delta {
                                n.duration_samples -= delta - n.offset_samples;
                                n.offset_samples = 0;
                            } else {
                                n.offset_samples -= delta;
                            }
                        }
                    }
                    trimmed += 1;
                }
            }
        }
        PasteArbitrationMode::InsertRipple => {
            let p_start = paste_range.start;
            let shift_len = paste_range.length;
            let ids: Vec<ClipId> = track.midi_clips.keys().copied().collect();
            for cid in ids {
                if let Some(slot) = track.midi_clips.get_mut(&cid)
                    && slot.range.start >= p_start
                {
                    slot.range = slot.range.shift_forward(shift_len)?;
                    affected += 1;
                    shifted += 1;
                }
            }
        }
        PasteArbitrationMode::BlendMerge => {
            for existing in track.midi_clips.values() {
                if existing.range.overlaps(paste_range)? {
                    affected += 1;
                }
            }
        }
    }

    if affected == 0 {
        return Ok(None);
    }

    Ok(Some(ConflictResolutionRecord {
        track_id: track.id,
        content_kind: ContentKind::Midi,
        mode,
        affected_existing_count: affected,
        shifted_existing_count: shifted,
        trimmed_existing_count: trimmed,
        removed_existing_count: removed,
        merged_points_count: 0,
        detail_zh: format!(
            "MIDI {}：影响 {affected} 条既有片段（移除 {removed}，裁剪 {trimmed}，后移 {shifted}）",
            mode.label_zh()
        ),
    }))
}

fn merge_automation_points(
    existing_start: u64,
    existing_points: &[AutomationPoint],
    incoming_start: u64,
    incoming_points: &[AutomationPoint],
    merge_policy: AutomationMergePolicy,
) -> Vec<AutomationPoint> {
    let mut by_abs_offset: BTreeMap<u64, AutomationPoint> = BTreeMap::new();
    for pt in existing_points {
        let abs = existing_start.saturating_add(pt.offset_samples);
        by_abs_offset.insert(
            abs,
            AutomationPoint {
                offset_samples: abs,
                value_milli: pt.value_milli,
                curve_kind: pt.curve_kind,
            },
        );
    }
    for pt in incoming_points {
        let abs = incoming_start.saturating_add(pt.offset_samples);
        match merge_policy {
            AutomationMergePolicy::KeepExisting => {
                by_abs_offset.entry(abs).or_insert(AutomationPoint {
                    offset_samples: abs,
                    value_milli: pt.value_milli,
                    curve_kind: pt.curve_kind,
                });
            }
            AutomationMergePolicy::ReplaceInRange
            | AutomationMergePolicy::PreferIncomingOnSameOffset => {
                by_abs_offset.insert(
                    abs,
                    AutomationPoint {
                        offset_samples: abs,
                        value_milli: pt.value_milli,
                        curve_kind: pt.curve_kind,
                    },
                );
            }
        }
    }
    by_abs_offset.into_values().collect()
}

fn apply_automation_arbitration(
    track: &mut TargetTrack,
    parameter_id: ParameterId,
    paste_range: SampleRange,
    incoming_points: &[AutomationPoint],
    mode: PasteArbitrationMode,
    merge_policy: AutomationMergePolicy,
) -> Result<
    (
        Option<ConflictResolutionRecord>,
        Option<Vec<AutomationPoint>>,
    ),
    PasteRemapError,
> {
    let mut affected = 0usize;
    let mut shifted = 0usize;
    let mut removed = 0usize;
    let mut merged_points = 0usize;
    let mut merged_override: Option<Vec<AutomationPoint>> = None;

    match mode {
        PasteArbitrationMode::Overwrite => {
            let ids: Vec<AutomationLaneId> = track.automation_segments.keys().copied().collect();
            for lid in ids {
                let Some(existing) = track.automation_segments.get(&lid).cloned() else {
                    continue;
                };
                if existing.parameter_id != parameter_id {
                    continue;
                }
                if existing.range.overlaps(paste_range)? {
                    track.automation_segments.remove(&lid);
                    affected += 1;
                    removed += 1;
                }
            }
        }
        PasteArbitrationMode::InsertRipple => {
            let p_start = paste_range.start;
            let shift_len = paste_range.length;
            let ids: Vec<AutomationLaneId> = track.automation_segments.keys().copied().collect();
            for lid in ids {
                if let Some(slot) = track.automation_segments.get_mut(&lid)
                    && slot.parameter_id == parameter_id
                    && slot.range.start >= p_start
                {
                    slot.range = slot.range.shift_forward(shift_len)?;
                    affected += 1;
                    shifted += 1;
                }
            }
        }
        PasteArbitrationMode::BlendMerge => {
            let ids: Vec<AutomationLaneId> = track.automation_segments.keys().copied().collect();
            for lid in ids {
                let Some(existing) = track.automation_segments.get(&lid).cloned() else {
                    continue;
                };
                if existing.parameter_id != parameter_id {
                    continue;
                }
                if !existing.range.overlaps(paste_range)? {
                    continue;
                }
                affected += 1;
                match merge_policy {
                    AutomationMergePolicy::ReplaceInRange => {
                        track.automation_segments.remove(&lid);
                        removed += 1;
                    }
                    AutomationMergePolicy::KeepExisting
                    | AutomationMergePolicy::PreferIncomingOnSameOffset => {
                        let abs_merged = merge_automation_points(
                            existing.range.start,
                            &existing.points,
                            paste_range.start,
                            incoming_points,
                            merge_policy,
                        );
                        merged_points = abs_merged.len();
                        let new_base = existing.range.start.min(paste_range.start);
                        let rel_points: Vec<AutomationPoint> = abs_merged
                            .into_iter()
                            .map(|pt| AutomationPoint {
                                offset_samples: pt.offset_samples.saturating_sub(new_base),
                                value_milli: pt.value_milli,
                                curve_kind: pt.curve_kind,
                            })
                            .collect();
                        track.automation_segments.remove(&lid);
                        removed += 1;
                        merged_override = Some(rel_points);
                    }
                }
            }
        }
    }

    if affected == 0 {
        return Ok((None, merged_override));
    }

    let rec = ConflictResolutionRecord {
        track_id: track.id,
        content_kind: ContentKind::Automation,
        mode,
        affected_existing_count: affected,
        shifted_existing_count: shifted,
        trimmed_existing_count: 0,
        removed_existing_count: removed,
        merged_points_count: merged_points,
        detail_zh: format!(
            "自动化{}：影响 {affected} 条既有段（移除 {removed}，后移 {shifted}，合并控制点 {merged_points}）",
            mode.label_zh()
        ),
    };
    Ok((Some(rec), merged_override))
}

pub fn execute_paste(
    timeline: &mut TimelineState,
    package: &ClipboardPackage,
    options: &PasteOptions,
    journal: &mut UndoJournal,
) -> Result<PasteExecutionReport, PasteRemapError> {
    let plan = build_paste_plan(timeline, package, options)?;

    let before_fingerprint = timeline.fingerprint();
    let previous_track_order = timeline.track_order.clone();
    let previous_tracks = timeline.tracks.clone();
    let previous_next_track_id = timeline.next_track_id;
    let previous_next_clip_id = timeline.next_clip_id;
    let previous_next_lane_id = timeline.next_lane_id;

    let mut entry_by_slot: BTreeMap<usize, &ClipboardTrackEntry> = BTreeMap::new();
    for entry in &package.entries {
        entry_by_slot.insert(entry.slot_index, entry);
    }

    let mut created_track_ids = Vec::new();
    let mut conflicts = Vec::new();
    let mut inserted_audio_clips = 0usize;
    let mut inserted_midi_clips = 0usize;
    let mut inserted_automation_segments = 0usize;

    let outcome: Result<(), PasteRemapError> = (|| {
        for mapping in &plan.track_mappings {
            let Some(entry) = entry_by_slot.get(&mapping.slot_index) else {
                continue;
            };
            let target_tid = match &mapping.action {
                RemapAction::MatchedExisting {
                    target_track_id, ..
                } => *target_track_id,
                RemapAction::CreateNew {
                    planned_kind,
                    planned_name,
                    insert_after,
                } => {
                    let new_tid = TrackId(timeline.next_track_id);
                    timeline.next_track_id = timeline
                        .next_track_id
                        .checked_add(1)
                        .ok_or(PasteRemapError::ArithmeticOverflow("分配新建轨道编号"))?;
                    timeline.tracks.insert(
                        new_tid,
                        TargetTrack::empty(new_tid, planned_name.clone(), *planned_kind),
                    );
                    insert_track_after(&mut timeline.track_order, new_tid, *insert_after);
                    created_track_ids.push(new_tid);
                    new_tid
                }
                RemapAction::SkippedLocked { .. } => continue,
            };

            let span = entry.total_span_end()?;
            if span > 0 {
                let package_range = SampleRange::new(options.paste_start_sample, span)?;
                if !entry.audio_clips.is_empty()
                    && let Some(track) = timeline.tracks.get_mut(&target_tid)
                    && let Some(c) = apply_audio_arbitration(
                        track,
                        package_range,
                        options.arbitration,
                        &mut timeline.next_clip_id,
                    )?
                {
                    conflicts.push(c);
                }
                if !entry.midi_clips.is_empty()
                    && let Some(track) = timeline.tracks.get_mut(&target_tid)
                    && let Some(c) =
                        apply_midi_arbitration(track, package_range, options.arbitration)?
                {
                    conflicts.push(c);
                }
            }

            for clip in &entry.audio_clips {
                let abs_start = options
                    .paste_start_sample
                    .checked_add(clip.relative_range.start)
                    .ok_or(PasteRemapError::ArithmeticOverflow("计算音频片段粘贴起点"))?;
                let abs_range = SampleRange::new(abs_start, clip.relative_range.length)?;
                let new_cid = timeline.allocate_clip_id()?;
                if let Some(track) = timeline.tracks.get_mut(&target_tid) {
                    let target_channels = if track.kind == TrackKind::AudioMono {
                        1
                    } else if track.kind == TrackKind::AudioStereo && clip.channels == 1 {
                        2
                    } else {
                        clip.channels
                    };
                    track.audio_clips.insert(
                        new_cid,
                        AudioClipRecord {
                            id: new_cid,
                            asset_key: clip.asset_key.clone(),
                            channels: target_channels,
                            sample_rate_hz: timeline.sample_rate_hz,
                            range: abs_range,
                            gain_milli_db: clip.gain_milli_db,
                            fade_in_samples: clip.fade_in_samples,
                            fade_out_samples: clip.fade_out_samples,
                        },
                    );
                    inserted_audio_clips += 1;
                }
            }

            for clip in &entry.midi_clips {
                let abs_start = options
                    .paste_start_sample
                    .checked_add(clip.relative_range.start)
                    .ok_or(PasteRemapError::ArithmeticOverflow(
                        "计算 MIDI 片段粘贴起点",
                    ))?;
                let abs_range = SampleRange::new(abs_start, clip.relative_range.length)?;
                let new_cid = timeline.allocate_clip_id()?;
                if let Some(track) = timeline.tracks.get_mut(&target_tid) {
                    track.midi_clips.insert(
                        new_cid,
                        MidiClipRecord {
                            id: new_cid,
                            range: abs_range,
                            transpose_semitones: clip.transpose_semitones,
                            notes: clip.notes.clone(),
                        },
                    );
                    inserted_midi_clips += 1;
                }
            }

            for seg in &entry.automation_segments {
                let abs_start = options
                    .paste_start_sample
                    .checked_add(seg.relative_range.start)
                    .ok_or(PasteRemapError::ArithmeticOverflow("计算自动化段粘贴起点"))?;
                let abs_range = SampleRange::new(abs_start, seg.relative_range.length)?;
                let mut merged_override = None;
                if let Some(track) = timeline.tracks.get_mut(&target_tid) {
                    let (rec_opt, ov) = apply_automation_arbitration(
                        track,
                        seg.parameter_id,
                        abs_range,
                        &seg.points,
                        options.arbitration,
                        options.automation_merge,
                    )?;
                    if let Some(rec) = rec_opt {
                        conflicts.push(rec);
                    }
                    merged_override = ov;
                }
                let new_lid = timeline.allocate_lane_id()?;
                if let Some(track) = timeline.tracks.get_mut(&target_tid) {
                    let final_points = match merged_override {
                        Some(pts) => pts,
                        None => seg.points.clone(),
                    };
                    let max_offset = match final_points.iter().map(|p| p.offset_samples).max() {
                        Some(m) => m,
                        None => 0,
                    };
                    let final_len = abs_range.length.max(max_offset.max(1));
                    let final_range = SampleRange::new(abs_range.start, final_len)?;
                    track.automation_segments.insert(
                        new_lid,
                        AutomationSegmentRecord {
                            id: new_lid,
                            parameter_id: seg.parameter_id,
                            parameter_name: seg.parameter_name.clone(),
                            range: final_range,
                            points: final_points,
                        },
                    );
                    inserted_automation_segments += 1;
                }
            }
        }
        Ok(())
    })();

    if let Err(err) = outcome {
        timeline.track_order = previous_track_order;
        timeline.tracks = previous_tracks;
        timeline.next_track_id = previous_next_track_id;
        timeline.next_clip_id = previous_next_clip_id;
        timeline.next_lane_id = previous_next_lane_id;
        return Err(err);
    }

    let after_fingerprint = timeline.fingerprint();
    let tx_id = timeline.allocate_tx_id()?;
    journal.push(UndoEntry {
        tx_id,
        package_id: package.package_id,
        before_fingerprint,
        after_fingerprint,
        previous_track_order,
        previous_tracks,
        previous_next_track_id,
        previous_next_clip_id,
        previous_next_lane_id,
    });

    Ok(PasteExecutionReport {
        tx_id,
        plan,
        created_track_ids,
        conflicts,
        inserted_audio_clips,
        inserted_midi_clips,
        inserted_automation_segments,
        before_fingerprint,
        after_fingerprint,
    })
}

pub fn rollback_last_paste(
    timeline: &mut TimelineState,
    journal: &mut UndoJournal,
) -> Result<UndoTransactionId, PasteRemapError> {
    let entry = journal
        .entries
        .pop()
        .ok_or(PasteRemapError::UndoStackEmpty)?;
    let current_fp = timeline.fingerprint();
    if current_fp != entry.after_fingerprint {
        let tx_id = entry.tx_id;
        let expected = entry.after_fingerprint;
        journal.entries.push(entry);
        return Err(PasteRemapError::UndoFingerprintMismatch {
            tx_id,
            expected,
            actual: current_fp,
        });
    }
    let tx_id = entry.tx_id;
    let expected_before = entry.before_fingerprint;
    timeline.track_order = entry.previous_track_order;
    timeline.tracks = entry.previous_tracks;
    timeline.next_track_id = entry.previous_next_track_id;
    timeline.next_clip_id = entry.previous_next_clip_id;
    timeline.next_lane_id = entry.previous_next_lane_id;
    let restored_fp = timeline.fingerprint();
    if restored_fp != expected_before {
        return Err(PasteRemapError::UndoFingerprintMismatch {
            tx_id,
            expected: expected_before,
            actual: restored_fp,
        });
    }
    Ok(tx_id)
}

pub fn rollback_to_transaction(
    timeline: &mut TimelineState,
    journal: &mut UndoJournal,
    target_tx: UndoTransactionId,
) -> Result<usize, PasteRemapError> {
    let pos = journal
        .entries
        .iter()
        .position(|e| e.tx_id == target_tx)
        .ok_or(PasteRemapError::UndoTransactionNotFound(target_tx))?;
    let steps = journal.entries.len() - pos;
    for _ in 0..steps {
        rollback_last_paste(timeline, journal)?;
    }
    Ok(steps)
}

#[cfg(test)]
mod tests;
