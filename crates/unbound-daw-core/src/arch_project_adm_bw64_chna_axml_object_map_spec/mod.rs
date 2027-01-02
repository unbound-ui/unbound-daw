use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmSpecError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidIdentifierFormat {
        field: &'static str,
        value: String,
    },
    InvalidTrackIndex {
        track_index: u16,
    },
    InvalidChannelCount {
        channel_count: u16,
    },
    InvalidTimeRange {
        start_ns: u64,
        end_ns: u64,
    },
    InvalidDuration {
        duration_ns: u64,
    },
    CoordinateOutOfRange {
        axis: &'static str,
        value_mp: i32,
    },
    GainOutOfRange {
        gain_millidb: i32,
    },
    DivergenceOutOfRange {
        divergence_permille: u16,
    },
    DuplicateChnaMapping {
        track_index: u16,
        audio_track_uid: String,
    },
    DuplicateObjectId {
        object_id: String,
    },
    DuplicatePackFormatId {
        pack_format_id: String,
    },
    DuplicateChannelFormatId {
        channel_format_id: String,
    },
    DuplicateBlockFormatId {
        block_format_id: String,
    },
    UnknownTrackUid {
        audio_track_uid: String,
    },
    UnknownPackFormatId {
        pack_format_id: String,
    },
    UnknownChannelFormatId {
        channel_format_id: String,
    },
    OverlappingBlockWindow {
        channel_format_id: String,
        prev_end_ns: u64,
        next_start_ns: u64,
    },
    OutOfOrderBlockWindow {
        channel_format_id: String,
        prev_start_ns: u64,
        next_start_ns: u64,
    },
    TrackIndexOutOfBounds {
        track_index: u16,
        total_channels: u16,
    },
    InvalidChnaPayload {
        detail: String,
    },
    PayloadSizeOverflow,
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    UnsupportedBitDepth {
        bit_depth: u16,
    },
    InvalidUtf8Field {
        field: &'static str,
    },
}

impl fmt::Display for AdmSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空：{field}")
            }
            Self::InvalidIdentifierFormat { field, value } => {
                write!(f, "标识符格式非法：{field} = {value}")
            }
            Self::InvalidTrackIndex { track_index } => {
                write!(f, "轨道索引必须从 1 开始，当前值：{track_index}")
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "总声道数必须大于 0，当前值：{channel_count}")
            }
            Self::InvalidTimeRange { start_ns, end_ns } => {
                write!(
                    f,
                    "时间区间非法：起始时间 {start_ns} 纳秒大于结束时间 {end_ns} 纳秒"
                )
            }
            Self::InvalidDuration { duration_ns } => {
                write!(f, "持续时间必须大于 0 纳秒，当前值：{duration_ns}")
            }
            Self::CoordinateOutOfRange { axis, value_mp } => {
                write!(
                    f,
                    "坐标轴 {axis} 超出允许范围 [-1000, 1000] 千分位：{value_mp}"
                )
            }
            Self::GainOutOfRange { gain_millidb } => {
                write!(
                    f,
                    "增益值超出允许范围 [-120000, 24000] 毫分贝：{gain_millidb}"
                )
            }
            Self::DivergenceOutOfRange {
                divergence_permille,
            } => {
                write!(
                    f,
                    "发散度超出允许范围 [0, 1000] 千分位：{divergence_permille}"
                )
            }
            Self::DuplicateChnaMapping {
                track_index,
                audio_track_uid,
            } => {
                write!(
                    f,
                    "检测到重复的 chna 映射：轨道 {track_index}，UID {audio_track_uid}"
                )
            }
            Self::DuplicateObjectId { object_id } => {
                write!(f, "检测到重复的音频对象标识：{object_id}")
            }
            Self::DuplicatePackFormatId { pack_format_id } => {
                write!(f, "检测到重复的声道包格式标识：{pack_format_id}")
            }
            Self::DuplicateChannelFormatId { channel_format_id } => {
                write!(f, "检测到重复的声道格式标识：{channel_format_id}")
            }
            Self::DuplicateBlockFormatId { block_format_id } => {
                write!(f, "检测到重复的块格式标识：{block_format_id}")
            }
            Self::UnknownTrackUid { audio_track_uid } => {
                write!(f, "音频对象引用了未登记的轨道 UID：{audio_track_uid}")
            }
            Self::UnknownPackFormatId { pack_format_id } => {
                write!(f, "引用了未登记的声道包格式标识：{pack_format_id}")
            }
            Self::UnknownChannelFormatId { channel_format_id } => {
                write!(f, "引用了未登记的声道格式标识：{channel_format_id}")
            }
            Self::OverlappingBlockWindow {
                channel_format_id,
                prev_end_ns,
                next_start_ns,
            } => {
                write!(
                    f,
                    "声道格式 {channel_format_id} 存在重叠时间窗：前一段结束 {prev_end_ns} 纳秒，后一段起始 {next_start_ns} 纳秒"
                )
            }
            Self::OutOfOrderBlockWindow {
                channel_format_id,
                prev_start_ns,
                next_start_ns,
            } => {
                write!(
                    f,
                    "声道格式 {channel_format_id} 的块时间顺序非法：前一段起始 {prev_start_ns} 纳秒，后一段起始 {next_start_ns} 纳秒"
                )
            }
            Self::TrackIndexOutOfBounds {
                track_index,
                total_channels,
            } => {
                write!(
                    f,
                    "轨道索引 {track_index} 超出总声道数上限 {total_channels}"
                )
            }
            Self::InvalidChnaPayload { detail } => {
                write!(f, "chna 块二进制载荷非法：{detail}")
            }
            Self::PayloadSizeOverflow => {
                write!(f, "块载荷字节长度计算发生溢出")
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的采样率：{sample_rate_hz} Hz")
            }
            Self::UnsupportedBitDepth { bit_depth } => {
                write!(f, "不支持的位深：{bit_depth} bit")
            }
            Self::InvalidUtf8Field { field } => {
                write!(f, "chna 字段包含无效 UTF-8 字节：{field}")
            }
        }
    }
}

impl std::error::Error for AdmSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdmTypeDefinition {
    DirectSpeakers,
    Matrix,
    Objects,
    Hoa,
    Binaural,
}

impl AdmTypeDefinition {
    pub fn label(self) -> &'static str {
        match self {
            Self::DirectSpeakers => "DirectSpeakers",
            Self::Matrix => "Matrix",
            Self::Objects => "Objects",
            Self::Hoa => "HOA",
            Self::Binaural => "Binaural",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bw64ChunkKind {
    Ds64,
    Fmt,
    Chna,
    Axml,
    Data,
    Junk,
}

impl Bw64ChunkKind {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Ds64 => *b"ds64",
            Self::Fmt => *b"fmt ",
            Self::Chna => *b"chna",
            Self::Axml => *b"axml",
            Self::Data => *b"data",
            Self::Junk => *b"JUNK",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bw64ChunkDescriptor {
    pub kind: Bw64ChunkKind,
    pub offset_bytes: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CartesianPosition {
    pub x_mp: i32,
    pub y_mp: i32,
    pub z_mp: i32,
}

impl CartesianPosition {
    pub fn new(x_mp: i32, y_mp: i32, z_mp: i32) -> Result<Self, AdmSpecError> {
        validate_axis("x", x_mp)?;
        validate_axis("y", y_mp)?;
        validate_axis("z", z_mp)?;
        Ok(Self { x_mp, y_mp, z_mp })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmBlockFormat {
    pub block_format_id: String,
    pub start_ns: u64,
    pub duration_ns: u64,
    pub position: CartesianPosition,
    pub gain_millidb: i32,
    pub divergence_permille: u16,
    pub jump_position: bool,
    pub interpolation_ns: u64,
}

impl AdmBlockFormat {
    pub fn end_ns(&self) -> Result<u64, AdmSpecError> {
        self.start_ns
            .checked_add(self.duration_ns)
            .ok_or(AdmSpecError::PayloadSizeOverflow)
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        validate_prefixed_hex_id("block_format_id", &self.block_format_id, "AB_", 13)?;
        if self.duration_ns == 0 {
            return Err(AdmSpecError::InvalidDuration {
                duration_ns: self.duration_ns,
            });
        }
        let end_ns = self.end_ns()?;
        if self.start_ns > end_ns {
            return Err(AdmSpecError::InvalidTimeRange {
                start_ns: self.start_ns,
                end_ns,
            });
        }
        validate_axis("x", self.position.x_mp)?;
        validate_axis("y", self.position.y_mp)?;
        validate_axis("z", self.position.z_mp)?;
        validate_gain(self.gain_millidb)?;
        if self.divergence_permille > 1000 {
            return Err(AdmSpecError::DivergenceOutOfRange {
                divergence_permille: self.divergence_permille,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmChannelFormat {
    pub channel_format_id: String,
    pub name: String,
    pub type_definition: AdmTypeDefinition,
    pub blocks: Vec<AdmBlockFormat>,
}

impl AdmChannelFormat {
    pub fn validate(&self) -> Result<(), AdmSpecError> {
        validate_prefixed_id("channel_format_id", &self.channel_format_id, "AC_")?;
        if self.name.trim().is_empty() {
            return Err(AdmSpecError::EmptyIdentifier {
                field: "channel_format_name",
            });
        }
        let mut seen_blocks = BTreeSet::new();
        let mut prev_start_ns: Option<u64> = None;
        let mut prev_end_ns: Option<u64> = None;
        for block in &self.blocks {
            block.validate()?;
            if !seen_blocks.insert(block.block_format_id.clone()) {
                return Err(AdmSpecError::DuplicateBlockFormatId {
                    block_format_id: block.block_format_id.clone(),
                });
            }
            if let Some(prev_s) = prev_start_ns
                && block.start_ns < prev_s
            {
                return Err(AdmSpecError::OutOfOrderBlockWindow {
                    channel_format_id: self.channel_format_id.clone(),
                    prev_start_ns: prev_s,
                    next_start_ns: block.start_ns,
                });
            }
            if let Some(prev_e) = prev_end_ns
                && block.start_ns < prev_e
            {
                return Err(AdmSpecError::OverlappingBlockWindow {
                    channel_format_id: self.channel_format_id.clone(),
                    prev_end_ns: prev_e,
                    next_start_ns: block.start_ns,
                });
            }
            prev_start_ns = Some(block.start_ns);
            prev_end_ns = Some(block.end_ns()?);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmPackFormat {
    pub pack_format_id: String,
    pub name: String,
    pub type_definition: AdmTypeDefinition,
    pub channel_format_ids: Vec<String>,
}

impl AdmPackFormat {
    pub fn validate(&self) -> Result<(), AdmSpecError> {
        validate_prefixed_id("pack_format_id", &self.pack_format_id, "AP_")?;
        if self.name.trim().is_empty() {
            return Err(AdmSpecError::EmptyIdentifier {
                field: "pack_format_name",
            });
        }
        for channel_id in &self.channel_format_ids {
            validate_prefixed_id("channel_format_id", channel_id, "AC_")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmAudioObject {
    pub object_id: String,
    pub name: String,
    pub start_ns: u64,
    pub duration_ns: u64,
    pub pack_format_id: String,
    pub track_uid_refs: Vec<String>,
    pub gain_millidb: i32,
    pub mute: bool,
    pub interact_enabled: bool,
}

impl AdmAudioObject {
    pub fn validate(&self) -> Result<(), AdmSpecError> {
        validate_prefixed_id("object_id", &self.object_id, "AO_")?;
        if self.name.trim().is_empty() {
            return Err(AdmSpecError::EmptyIdentifier {
                field: "object_name",
            });
        }
        if self.duration_ns == 0 {
            return Err(AdmSpecError::InvalidDuration {
                duration_ns: self.duration_ns,
            });
        }
        let end_ns = self
            .start_ns
            .checked_add(self.duration_ns)
            .ok_or(AdmSpecError::PayloadSizeOverflow)?;
        if self.start_ns > end_ns {
            return Err(AdmSpecError::InvalidTimeRange {
                start_ns: self.start_ns,
                end_ns,
            });
        }
        validate_prefixed_id("pack_format_id", &self.pack_format_id, "AP_")?;
        validate_gain(self.gain_millidb)?;
        for uid in &self.track_uid_refs {
            validate_prefixed_id("audio_track_uid", uid, "ATU_")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaAudioId {
    pub track_index: u16,
    pub audio_track_uid: String,
    pub audio_track_format_id: String,
    pub audio_pack_format_id: String,
}

impl ChnaAudioId {
    pub fn validate(&self, total_channels: u16) -> Result<(), AdmSpecError> {
        if self.track_index == 0 {
            return Err(AdmSpecError::InvalidTrackIndex {
                track_index: self.track_index,
            });
        }
        if self.track_index > total_channels {
            return Err(AdmSpecError::TrackIndexOutOfBounds {
                track_index: self.track_index,
                total_channels,
            });
        }
        validate_fixed_ascii_field("audio_track_uid", &self.audio_track_uid, 12, "ATU_")?;
        validate_fixed_ascii_field(
            "audio_track_format_id",
            &self.audio_track_format_id,
            14,
            "AT_",
        )?;
        validate_fixed_ascii_field(
            "audio_pack_format_id",
            &self.audio_pack_format_id,
            11,
            "AP_",
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmTrackChannelMapping {
    pub track_index: u16,
    pub channel_slot_zero_based: u16,
    pub audio_track_uid: String,
    pub audio_track_format_id: String,
    pub audio_pack_format_id: String,
    pub object_id: Option<String>,
    pub channel_format_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpolatedTrajectorySample {
    pub time_ns: u64,
    pub position: CartesianPosition,
    pub gain_millidb: i32,
    pub divergence_permille: u16,
    pub block_format_id: String,
    pub is_jump: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingReport {
    pub total_channels: u16,
    pub chna_entry_count: usize,
    pub unique_track_uids: usize,
    pub object_count: usize,
    pub pack_format_count: usize,
    pub channel_format_count: usize,
    pub total_block_count: usize,
    pub mapped_track_indices: BTreeSet<u16>,
    pub requires_ds64: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bw64AdmSpec {
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub total_channels: u16,
    pub requires_ds64: bool,
    pub chna_entries: Vec<ChnaAudioId>,
    pub pack_formats: BTreeMap<String, AdmPackFormat>,
    pub channel_formats: BTreeMap<String, AdmChannelFormat>,
    pub objects: BTreeMap<String, AdmAudioObject>,
}

impl Bw64AdmSpec {
    pub fn new(
        sample_rate_hz: u32,
        bit_depth: u16,
        total_channels: u16,
    ) -> Result<Self, AdmSpecError> {
        if !matches!(sample_rate_hz, 44_100 | 48_000 | 88_200 | 96_000 | 192_000) {
            return Err(AdmSpecError::UnsupportedSampleRate { sample_rate_hz });
        }
        if !matches!(bit_depth, 16 | 24 | 32) {
            return Err(AdmSpecError::UnsupportedBitDepth { bit_depth });
        }
        if total_channels == 0 {
            return Err(AdmSpecError::InvalidChannelCount { channel_count: 0 });
        }
        Ok(Self {
            sample_rate_hz,
            bit_depth,
            total_channels,
            requires_ds64: false,
            chna_entries: Vec::new(),
            pack_formats: BTreeMap::new(),
            channel_formats: BTreeMap::new(),
            objects: BTreeMap::new(),
        })
    }

    pub fn register_channel_format(
        &mut self,
        channel_format: AdmChannelFormat,
    ) -> Result<(), AdmSpecError> {
        channel_format.validate()?;
        let id = channel_format.channel_format_id.clone();
        if self.channel_formats.contains_key(&id) {
            return Err(AdmSpecError::DuplicateChannelFormatId {
                channel_format_id: id,
            });
        }
        self.channel_formats.insert(id, channel_format);
        Ok(())
    }

    pub fn register_pack_format(&mut self, pack_format: AdmPackFormat) -> Result<(), AdmSpecError> {
        pack_format.validate()?;
        let id = pack_format.pack_format_id.clone();
        if self.pack_formats.contains_key(&id) {
            return Err(AdmSpecError::DuplicatePackFormatId { pack_format_id: id });
        }
        self.pack_formats.insert(id, pack_format);
        Ok(())
    }

    pub fn register_object(&mut self, object: AdmAudioObject) -> Result<(), AdmSpecError> {
        object.validate()?;
        let id = object.object_id.clone();
        if self.objects.contains_key(&id) {
            return Err(AdmSpecError::DuplicateObjectId { object_id: id });
        }
        self.objects.insert(id, object);
        Ok(())
    }

    pub fn register_chna_entry(&mut self, entry: ChnaAudioId) -> Result<(), AdmSpecError> {
        entry.validate(self.total_channels)?;
        let exists = self.chna_entries.iter().any(|existing| {
            existing.track_index == entry.track_index
                && existing.audio_track_uid == entry.audio_track_uid
        });
        if exists {
            return Err(AdmSpecError::DuplicateChnaMapping {
                track_index: entry.track_index,
                audio_track_uid: entry.audio_track_uid,
            });
        }
        self.chna_entries.push(entry);
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), AdmSpecError> {
        if self.total_channels == 0 {
            return Err(AdmSpecError::InvalidChannelCount { channel_count: 0 });
        }

        for channel in self.channel_formats.values() {
            channel.validate()?;
        }

        for pack in self.pack_formats.values() {
            pack.validate()?;
            for ch_id in &pack.channel_format_ids {
                if !self.channel_formats.contains_key(ch_id) {
                    return Err(AdmSpecError::UnknownChannelFormatId {
                        channel_format_id: ch_id.clone(),
                    });
                }
            }
        }

        let mut known_uids = BTreeSet::new();
        let mut seen_pairs = BTreeSet::new();
        for entry in &self.chna_entries {
            entry.validate(self.total_channels)?;
            let pair = (entry.track_index, entry.audio_track_uid.clone());
            if !seen_pairs.insert(pair) {
                return Err(AdmSpecError::DuplicateChnaMapping {
                    track_index: entry.track_index,
                    audio_track_uid: entry.audio_track_uid.clone(),
                });
            }
            if !self.pack_formats.contains_key(&entry.audio_pack_format_id) {
                return Err(AdmSpecError::UnknownPackFormatId {
                    pack_format_id: entry.audio_pack_format_id.clone(),
                });
            }
            known_uids.insert(entry.audio_track_uid.clone());
        }

        for obj in self.objects.values() {
            obj.validate()?;
            if !self.pack_formats.contains_key(&obj.pack_format_id) {
                return Err(AdmSpecError::UnknownPackFormatId {
                    pack_format_id: obj.pack_format_id.clone(),
                });
            }
            for uid in &obj.track_uid_refs {
                if !known_uids.contains(uid) {
                    return Err(AdmSpecError::UnknownTrackUid {
                        audio_track_uid: uid.clone(),
                    });
                }
            }
        }

        Ok(())
    }

    pub fn resolve_track_channel_map(&self) -> Result<Vec<AdmTrackChannelMapping>, AdmSpecError> {
        self.validate_all()?;
        let mut uid_to_object: BTreeMap<&str, &AdmAudioObject> = BTreeMap::new();
        for obj in self.objects.values() {
            for uid in &obj.track_uid_refs {
                uid_to_object.insert(uid.as_str(), obj);
            }
        }

        let mut result = Vec::with_capacity(self.chna_entries.len());
        let mut pack_cursor: BTreeMap<&str, usize> = BTreeMap::new();

        for entry in &self.chna_entries {
            let slot_zero =
                entry
                    .track_index
                    .checked_sub(1)
                    .ok_or(AdmSpecError::InvalidTrackIndex {
                        track_index: entry.track_index,
                    })?;
            let owner = uid_to_object.get(entry.audio_track_uid.as_str()).copied();
            let channel_format_id =
                self.pack_formats
                    .get(&entry.audio_pack_format_id)
                    .and_then(|pack| {
                        let idx_entry = pack_cursor
                            .entry(entry.audio_pack_format_id.as_str())
                            .or_insert(0);
                        let picked = pack.channel_format_ids.get(*idx_entry).cloned();
                        if picked.is_some() {
                            *idx_entry = idx_entry.saturating_add(1);
                        }
                        picked
                    });
            result.push(AdmTrackChannelMapping {
                track_index: entry.track_index,
                channel_slot_zero_based: slot_zero,
                audio_track_uid: entry.audio_track_uid.clone(),
                audio_track_format_id: entry.audio_track_format_id.clone(),
                audio_pack_format_id: entry.audio_pack_format_id.clone(),
                object_id: owner.map(|obj| obj.object_id.clone()),
                channel_format_id,
            });
        }

        Ok(result)
    }

    pub fn build_channel_slot_index(
        &self,
    ) -> Result<BTreeMap<u16, AdmTrackChannelMapping>, AdmSpecError> {
        let mappings = self.resolve_track_channel_map()?;
        let mut index = BTreeMap::new();
        for item in mappings {
            index.insert(item.channel_slot_zero_based, item);
        }
        Ok(index)
    }

    pub fn sample_object_trajectory(
        &self,
        channel_format_id: &str,
        time_ns: u64,
    ) -> Result<Option<InterpolatedTrajectorySample>, AdmSpecError> {
        let channel = self.channel_formats.get(channel_format_id).ok_or_else(|| {
            AdmSpecError::UnknownChannelFormatId {
                channel_format_id: channel_format_id.to_string(),
            }
        })?;
        channel.validate()?;

        for (idx, block) in channel.blocks.iter().enumerate() {
            let end_ns = block.end_ns()?;
            if time_ns >= block.start_ns && time_ns < end_ns {
                if block.jump_position || idx == 0 {
                    return Ok(Some(InterpolatedTrajectorySample {
                        time_ns,
                        position: block.position,
                        gain_millidb: block.gain_millidb,
                        divergence_permille: block.divergence_permille,
                        block_format_id: block.block_format_id.clone(),
                        is_jump: block.jump_position,
                    }));
                }
                let prev = &channel.blocks[idx - 1];
                let interp_span = if block.interpolation_ns > 0 {
                    block.interpolation_ns.min(block.duration_ns)
                } else {
                    block.duration_ns
                };
                let elapsed = time_ns.saturating_sub(block.start_ns);
                if elapsed >= interp_span || interp_span == 0 {
                    return Ok(Some(InterpolatedTrajectorySample {
                        time_ns,
                        position: block.position,
                        gain_millidb: block.gain_millidb,
                        divergence_permille: block.divergence_permille,
                        block_format_id: block.block_format_id.clone(),
                        is_jump: false,
                    }));
                }
                let pos = CartesianPosition::new(
                    interpolate_i32(
                        prev.position.x_mp,
                        block.position.x_mp,
                        elapsed,
                        interp_span,
                    ),
                    interpolate_i32(
                        prev.position.y_mp,
                        block.position.y_mp,
                        elapsed,
                        interp_span,
                    ),
                    interpolate_i32(
                        prev.position.z_mp,
                        block.position.z_mp,
                        elapsed,
                        interp_span,
                    ),
                )?;
                let gain =
                    interpolate_i32(prev.gain_millidb, block.gain_millidb, elapsed, interp_span);
                let div = interpolate_u16(
                    prev.divergence_permille,
                    block.divergence_permille,
                    elapsed,
                    interp_span,
                );
                return Ok(Some(InterpolatedTrajectorySample {
                    time_ns,
                    position: pos,
                    gain_millidb: gain,
                    divergence_permille: div,
                    block_format_id: block.block_format_id.clone(),
                    is_jump: false,
                }));
            }
        }
        Ok(None)
    }

    pub fn encode_chna_payload(&self) -> Result<Vec<u8>, AdmSpecError> {
        self.validate_all()?;
        let uid_set: BTreeSet<&str> = self
            .chna_entries
            .iter()
            .map(|entry| entry.audio_track_uid.as_str())
            .collect();
        let track_set: BTreeSet<u16> = self
            .chna_entries
            .iter()
            .map(|entry| entry.track_index)
            .collect();

        let num_tracks =
            u16::try_from(track_set.len()).map_err(|_| AdmSpecError::PayloadSizeOverflow)?;
        let num_uids =
            u16::try_from(uid_set.len()).map_err(|_| AdmSpecError::PayloadSizeOverflow)?;

        let payload_len = estimate_chna_payload_bytes(self.chna_entries.len())?;
        let capacity =
            usize::try_from(payload_len).map_err(|_| AdmSpecError::PayloadSizeOverflow)?;
        let mut bytes = Vec::with_capacity(capacity);
        bytes.extend_from_slice(&num_tracks.to_le_bytes());
        bytes.extend_from_slice(&num_uids.to_le_bytes());

        for entry in &self.chna_entries {
            bytes.extend_from_slice(&entry.track_index.to_le_bytes());
            write_fixed_ascii(&mut bytes, &entry.audio_track_uid, 12)?;
            write_fixed_ascii(&mut bytes, &entry.audio_track_format_id, 14)?;
            write_fixed_ascii(&mut bytes, &entry.audio_pack_format_id, 11)?;
            bytes.push(0);
        }

        Ok(bytes)
    }

    pub fn build_axml_summary(&self) -> Result<String, AdmSpecError> {
        self.validate_all()?;
        let mut out = String::new();
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
        out.push_str("<ebuCoreMain><coreMetadata><format><audioFormatExtended>");

        for obj in self.objects.values() {
            out.push_str("<audioObject audioObjectID=\"");
            push_xml_escaped(&mut out, &obj.object_id);
            out.push_str("\" audioObjectName=\"");
            push_xml_escaped(&mut out, &obj.name);
            out.push_str("\" startNs=\"");
            out.push_str(&obj.start_ns.to_string());
            out.push_str("\" durationNs=\"");
            out.push_str(&obj.duration_ns.to_string());
            out.push_str("\" gainMilliDb=\"");
            out.push_str(&obj.gain_millidb.to_string());
            out.push_str("\" mute=\"");
            out.push_str(if obj.mute { "1" } else { "0" });
            out.push_str("\" interact=\"");
            out.push_str(if obj.interact_enabled { "1" } else { "0" });
            out.push_str("\"><audioPackFormatIDRef>");
            push_xml_escaped(&mut out, &obj.pack_format_id);
            out.push_str("</audioPackFormatIDRef>");
            for uid in &obj.track_uid_refs {
                out.push_str("<audioTrackUIDRef>");
                push_xml_escaped(&mut out, uid);
                out.push_str("</audioTrackUIDRef>");
            }
            out.push_str("</audioObject>");
        }

        for pack in self.pack_formats.values() {
            out.push_str("<audioPackFormat audioPackFormatID=\"");
            push_xml_escaped(&mut out, &pack.pack_format_id);
            out.push_str("\" audioPackFormatName=\"");
            push_xml_escaped(&mut out, &pack.name);
            out.push_str("\" typeLabel=\"");
            out.push_str(pack.type_definition.label());
            out.push_str("\">");
            for ch_id in &pack.channel_format_ids {
                out.push_str("<audioChannelFormatIDRef>");
                push_xml_escaped(&mut out, ch_id);
                out.push_str("</audioChannelFormatIDRef>");
            }
            out.push_str("</audioPackFormat>");
        }

        for ch in self.channel_formats.values() {
            out.push_str("<audioChannelFormat audioChannelFormatID=\"");
            push_xml_escaped(&mut out, &ch.channel_format_id);
            out.push_str("\" audioChannelFormatName=\"");
            push_xml_escaped(&mut out, &ch.name);
            out.push_str("\" typeLabel=\"");
            out.push_str(ch.type_definition.label());
            out.push_str("\">");
            for blk in &ch.blocks {
                out.push_str("<audioBlockFormat audioBlockFormatID=\"");
                push_xml_escaped(&mut out, &blk.block_format_id);
                out.push_str("\" rtimeNs=\"");
                out.push_str(&blk.start_ns.to_string());
                out.push_str("\" durationNs=\"");
                out.push_str(&blk.duration_ns.to_string());
                out.push_str("\" xMp=\"");
                out.push_str(&blk.position.x_mp.to_string());
                out.push_str("\" yMp=\"");
                out.push_str(&blk.position.y_mp.to_string());
                out.push_str("\" zMp=\"");
                out.push_str(&blk.position.z_mp.to_string());
                out.push_str("\" gainMilliDb=\"");
                out.push_str(&blk.gain_millidb.to_string());
                out.push_str("\" divergencePermille=\"");
                out.push_str(&blk.divergence_permille.to_string());
                out.push_str("\" jumpPosition=\"");
                out.push_str(if blk.jump_position { "1" } else { "0" });
                out.push_str("\"/>");
            }
            out.push_str("</audioChannelFormat>");
        }

        out.push_str("</audioFormatExtended></format></coreMetadata></ebuCoreMain>");
        Ok(out)
    }

    pub fn summarize_mapping_report(&self) -> Result<MappingReport, AdmSpecError> {
        self.validate_all()?;
        let mut unique_uids = BTreeSet::new();
        let mut mapped_tracks = BTreeSet::new();
        for entry in &self.chna_entries {
            unique_uids.insert(entry.audio_track_uid.as_str());
            mapped_tracks.insert(entry.track_index);
        }
        let total_block_count = self
            .channel_formats
            .values()
            .map(|ch| ch.blocks.len())
            .sum();
        Ok(MappingReport {
            total_channels: self.total_channels,
            chna_entry_count: self.chna_entries.len(),
            unique_track_uids: unique_uids.len(),
            object_count: self.objects.len(),
            pack_format_count: self.pack_formats.len(),
            channel_format_count: self.channel_formats.len(),
            total_block_count,
            mapped_track_indices: mapped_tracks,
            requires_ds64: self.requires_ds64,
        })
    }
}

pub fn estimate_chna_payload_bytes(entry_count: usize) -> Result<u64, AdmSpecError> {
    let count_u64 = u64::try_from(entry_count).map_err(|_| AdmSpecError::PayloadSizeOverflow)?;
    let records = count_u64
        .checked_mul(40)
        .ok_or(AdmSpecError::PayloadSizeOverflow)?;
    4u64.checked_add(records)
        .ok_or(AdmSpecError::PayloadSizeOverflow)
}

pub fn estimate_bw64_ds64_required(
    data_bytes: u64,
    riff_overhead_bytes: u64,
) -> Result<bool, AdmSpecError> {
    let total = data_bytes
        .checked_add(riff_overhead_bytes)
        .ok_or(AdmSpecError::PayloadSizeOverflow)?;
    Ok(total >= u64::from(u32::MAX))
}

pub fn parse_chna_payload(bytes: &[u8]) -> Result<Vec<ChnaAudioId>, AdmSpecError> {
    if bytes.len() < 4 {
        return Err(AdmSpecError::InvalidChnaPayload {
            detail: "载荷长度不足 4 字节头部".to_string(),
        });
    }
    let body_len = bytes.len() - 4;
    if body_len % 40 != 0 {
        return Err(AdmSpecError::InvalidChnaPayload {
            detail: "载荷记录区长度不是 40 字节的整数倍".to_string(),
        });
    }
    let _declared_tracks = u16::from_le_bytes([bytes[0], bytes[1]]);
    let declared_uids = u16::from_le_bytes([bytes[2], bytes[3]]);
    let record_count = body_len / 40;
    if usize::from(declared_uids) > record_count {
        return Err(AdmSpecError::InvalidChnaPayload {
            detail: "头部声明的 UID 数量超出实际记录数".to_string(),
        });
    }

    let mut parsed = Vec::with_capacity(record_count);
    let mut offset = 4usize;
    for _ in 0..record_count {
        let slice = &bytes[offset..offset + 40];
        let track_index = u16::from_le_bytes([slice[0], slice[1]]);
        if track_index == 0 {
            return Err(AdmSpecError::InvalidTrackIndex { track_index });
        }
        let audio_track_uid = read_fixed_ascii("audio_track_uid", &slice[2..14])?;
        let audio_track_format_id = read_fixed_ascii("audio_track_format_id", &slice[14..28])?;
        let audio_pack_format_id = read_fixed_ascii("audio_pack_format_id", &slice[28..39])?;
        parsed.push(ChnaAudioId {
            track_index,
            audio_track_uid,
            audio_track_format_id,
            audio_pack_format_id,
        });
        offset += 40;
    }
    Ok(parsed)
}

fn validate_axis(axis: &'static str, value_mp: i32) -> Result<(), AdmSpecError> {
    if !(-1000..=1000).contains(&value_mp) {
        return Err(AdmSpecError::CoordinateOutOfRange { axis, value_mp });
    }
    Ok(())
}

fn validate_gain(gain_millidb: i32) -> Result<(), AdmSpecError> {
    if !(-120_000..=24_000).contains(&gain_millidb) {
        return Err(AdmSpecError::GainOutOfRange { gain_millidb });
    }
    Ok(())
}

fn validate_prefixed_id(
    field: &'static str,
    value: &str,
    prefix: &str,
) -> Result<(), AdmSpecError> {
    if value.trim().is_empty() {
        return Err(AdmSpecError::EmptyIdentifier { field });
    }
    if !value.starts_with(prefix) || value.len() <= prefix.len() {
        return Err(AdmSpecError::InvalidIdentifierFormat {
            field,
            value: value.to_string(),
        });
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(AdmSpecError::InvalidIdentifierFormat {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_prefixed_hex_id(
    field: &'static str,
    value: &str,
    prefix: &str,
    expected_len: usize,
) -> Result<(), AdmSpecError> {
    validate_prefixed_id(field, value, prefix)?;
    if value.len() != expected_len && value.len() != 16 {
        return Err(AdmSpecError::InvalidIdentifierFormat {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_fixed_ascii_field(
    field: &'static str,
    value: &str,
    fixed_len: usize,
    prefix: &str,
) -> Result<(), AdmSpecError> {
    validate_prefixed_id(field, value, prefix)?;
    if value.len() != fixed_len || !value.is_ascii() {
        return Err(AdmSpecError::InvalidIdentifierFormat {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn write_fixed_ascii(out: &mut Vec<u8>, value: &str, len: usize) -> Result<(), AdmSpecError> {
    let raw = value.as_bytes();
    if raw.len() != len {
        return Err(AdmSpecError::InvalidIdentifierFormat {
            field: "chna_fixed_field",
            value: value.to_string(),
        });
    }
    out.extend_from_slice(raw);
    Ok(())
}

fn read_fixed_ascii(field: &'static str, slice: &[u8]) -> Result<String, AdmSpecError> {
    let trimmed = match slice.iter().position(|b| *b == 0) {
        Some(pos) => &slice[..pos],
        None => slice,
    };
    let text =
        std::str::from_utf8(trimmed).map_err(|_| AdmSpecError::InvalidUtf8Field { field })?;
    if text.is_empty() {
        return Err(AdmSpecError::EmptyIdentifier { field });
    }
    Ok(text.to_string())
}

fn interpolate_i32(from: i32, to: i32, elapsed_ns: u64, span_ns: u64) -> i32 {
    if span_ns == 0 {
        return to;
    }
    let delta = i128::from(to) - i128::from(from);
    let num = delta * i128::from(elapsed_ns);
    let step = num / i128::from(span_ns);
    let raw = i128::from(from) + step;
    i32::try_from(raw).unwrap_or(to)
}

fn interpolate_u16(from: u16, to: u16, elapsed_ns: u64, span_ns: u64) -> u16 {
    if span_ns == 0 {
        return to;
    }
    let delta = i128::from(to) - i128::from(from);
    let num = delta * i128::from(elapsed_ns);
    let step = num / i128::from(span_ns);
    let raw = i128::from(from) + step;
    u16::try_from(raw).unwrap_or(to)
}

fn push_xml_escaped(out: &mut String, input: &str) {
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests;
