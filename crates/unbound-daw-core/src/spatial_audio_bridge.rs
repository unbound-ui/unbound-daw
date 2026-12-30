use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{BusId, TrackId};
use crate::model::Project;
use crate::spatial_bed_model::topology::normalize_zero;
use crate::spatial_bed_model::{
    AdmContentMeta, AdmObjectMeta, BedLayoutKind, CartesianPosition, EvaluatedSpatialPose,
    LfeManagementSpec, MAX_AZIMUTH_DEG, MAX_ELEVATION_DEG, MAX_GAIN_LINEAR, MAX_LFE_GAIN_DB,
    MAX_SPREAD, MIN_AZIMUTH_DEG, MIN_ELEVATION_DEG, MIN_GAIN_LINEAR, MIN_LFE_GAIN_DB, MIN_SPREAD,
    SPATIAL_STUDIO_EXTENSION_KEY, SpatialBedError, SpatialNodeKind, SpatialStudioProjectState,
    SpeakerChannelId, SphericalPosition, TrajectoryKeyframe, cartesian_to_spherical,
    evaluate_node_pose_at_tick, normalize_azimuth_deg, shortest_azimuth_delta_deg,
    spherical_to_cartesian, spherical_to_unit_cartesian, validate_spatial_studio_state,
};
use crate::spatial_studio_bridge::{
    SpatialStudioExtensionHealth, build_showcase_spatial_studio_state,
    canonical_spatial_studio_fnv1a_64, load_project_spatial_studio_optional,
    spatial_studio_health_check, store_project_spatial_studio_optional,
};
use crate::timebase::Tick;

pub const SPATIAL_BRIDGE_SCHEMA_VERSION: u32 = 1;
pub const MAX_SPATIAL_ACTIVE_OBJECTS: usize = 32;
pub const HOA3_CHANNEL_COUNT: usize = 16;
pub const HOA1_CHANNEL_COUNT: usize = 4;
pub const MAX_SPEAKER_MATRIX_CHANNELS: usize = 12;
pub const DOME_MAX_PRIMITIVES: usize = 1350;
pub const MATRIX_MAX_PRIMITIVES: usize = 1000;
pub const COMBINED_SPATIAL_MAX_PRIMITIVES: usize = 2400;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
pub const MIN_HEAD_YAW_DEG: f64 = -180.0;
pub const MAX_HEAD_YAW_DEG: f64 = 180.0;
pub const MIN_HEAD_PITCH_DEG: f64 = -90.0;
pub const MAX_HEAD_PITCH_DEG: f64 = 90.0;
pub const MIN_HEAD_ROLL_DEG: f64 = -90.0;
pub const MAX_HEAD_ROLL_DEG: f64 = 90.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48000.0;
pub const DEFAULT_BLOCK_SIZE: usize = 256;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SpatialAudioBridgeError {
    #[error("空间声场核心模型错误: {0}")]
    BedModel(#[from] SpatialBedError),
    #[error("空间音频活跃对象数量已达上限（当前 {current}，上限 {max}）")]
    ObjectLimitExceeded { current: usize, max: usize },
    #[error("空间音频对象标识已存在: {object_id}")]
    DuplicateObjectId { object_id: String },
    #[error(
        "空间音频对象 {object_id} 的头部偏航角超出范围 [{MIN_HEAD_YAW_DEG}, {MAX_HEAD_YAW_DEG}]，实际值: {yaw_deg}"
    )]
    InvalidHeadYawDeg { object_id: String, yaw_deg: f64 },
    #[error(
        "头部偏航角超出范围 [{MIN_HEAD_YAW_DEG}, {MAX_HEAD_YAW_DEG}] 或非有限数值，实际值: {yaw_deg}"
    )]
    InvalidGlobalHeadYawDeg { yaw_deg: f64 },
    #[error(
        "头部俯仰角超出范围 [{MIN_HEAD_PITCH_DEG}, {MAX_HEAD_PITCH_DEG}] 或非有限数值，实际值: {pitch_deg}"
    )]
    InvalidHeadPitchDeg { pitch_deg: f64 },
    #[error(
        "头部翻滚角超出范围 [{MIN_HEAD_ROLL_DEG}, {MAX_HEAD_ROLL_DEG}] 或非有限数值，实际值: {roll_deg}"
    )]
    InvalidHeadRollDeg { roll_deg: f64 },
    #[error(
        "采样率超出支持范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz，实际值: {sample_rate_hz}"
    )]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("音频块大小无效: {block_size}（仅支持 32 / 64 / 128 / 256 / 512 / 1024）")]
    InvalidBlockSize { block_size: usize },
    #[error("轨迹采样区间无效: 起始 {start_tick} > 结束 {end_tick}")]
    InvalidTrajectoryRange { start_tick: u64, end_tick: u64 },
    #[error("轨迹采样步长必须大于 0")]
    InvalidTrajectoryStep,
    #[error("增益分贝值超出范围 [{min_db}, {max_db}] dB，实际值: {value_db}")]
    InvalidGainDb {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    #[error("LFE 发送增益超出范围 [0.0, 1.0]，实际值: {value}")]
    InvalidLfeSendGain { value: f64 },
    #[error("未找到空间音频对象: {object_id}")]
    ObjectNotFound { object_id: String },
    #[error("默认声床布局 {layout} 不包含声道 {channel}")]
    InvalidBedChannelForLayout { layout: String, channel: String },
    #[error("当前状态缺少可用的封装格式定义: {node_kind}")]
    MissingPackFormat { node_kind: String },
    #[error("空间音频桥接对象标识不能为空")]
    EmptyObjectId,
    #[error("空间音频桥接对象名称不能为空")]
    EmptyObjectName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpatialMonitorMode {
    SpeakerBed,
    BinauralHrtf,
    StereoDownmix,
}

impl SpatialMonitorMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SpeakerBed => "多声道扬声器监听",
            Self::BinauralHrtf => "解析双耳监听",
            Self::StereoDownmix => "立体声响度下混",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpatialHoaOrder {
    First,
    Third,
}

impl SpatialHoaOrder {
    #[must_use]
    pub const fn channel_count(self) -> usize {
        match self {
            Self::First => HOA1_CHANNEL_COUNT,
            Self::Third => HOA3_CHANNEL_COUNT,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::First => "一阶球谐声场（4 通道）",
            Self::Third => "三阶球谐声场（16 通道）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpatialHoaDecodeMode {
    Basic,
    MaxRe,
    AllRad,
}

impl SpatialHoaDecodeMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Basic => "基础解码",
            Self::MaxRe => "最大能量矢量解码",
            Self::AllRad => "全方向均衡解码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpatialProjectionMode {
    TopDown,
    SideView,
    Isometric,
}

impl SpatialProjectionMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::TopDown => "俯视投影",
            Self::SideView => "侧视投影",
            Self::Isometric => "等轴测投影",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeadOrientation {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl Default for HeadOrientation {
    fn default() -> Self {
        Self {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
        }
    }
}

impl HeadOrientation {
    pub fn new(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, SpatialAudioBridgeError> {
        let orientation = Self {
            yaw_deg: normalize_zero(yaw_deg),
            pitch_deg: normalize_zero(pitch_deg),
            roll_deg: normalize_zero(roll_deg),
        };
        orientation.validate()?;
        Ok(orientation)
    }

    pub fn validate(&self) -> Result<(), SpatialAudioBridgeError> {
        if !self.yaw_deg.is_finite()
            || self.yaw_deg < MIN_HEAD_YAW_DEG
            || self.yaw_deg > MAX_HEAD_YAW_DEG
        {
            return Err(SpatialAudioBridgeError::InvalidGlobalHeadYawDeg {
                yaw_deg: self.yaw_deg,
            });
        }
        if !self.pitch_deg.is_finite()
            || self.pitch_deg < MIN_HEAD_PITCH_DEG
            || self.pitch_deg > MAX_HEAD_PITCH_DEG
        {
            return Err(SpatialAudioBridgeError::InvalidHeadPitchDeg {
                pitch_deg: self.pitch_deg,
            });
        }
        if !self.roll_deg.is_finite()
            || self.roll_deg < MIN_HEAD_ROLL_DEG
            || self.roll_deg > MAX_HEAD_ROLL_DEG
        {
            return Err(SpatialAudioBridgeError::InvalidHeadRollDeg {
                roll_deg: self.roll_deg,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialRenderConfig {
    pub master_bed_layout: BedLayoutKind,
    pub monitor_mode: SpatialMonitorMode,
    pub hoa_order: SpatialHoaOrder,
    pub hoa_decode_mode: SpatialHoaDecodeMode,
    pub projection_mode: SpatialProjectionMode,
    pub head_orientation: HeadOrientation,
    pub lfe_management: LfeManagementSpec,
    pub sample_rate_hz: f64,
    pub block_size: usize,
    pub include_lfe_in_downmix: bool,
}

impl Default for SpatialRenderConfig {
    fn default() -> Self {
        Self::new(BedLayoutKind::Stereo20)
    }
}

impl SpatialRenderConfig {
    #[must_use]
    pub fn new(master_bed_layout: BedLayoutKind) -> Self {
        Self {
            master_bed_layout,
            monitor_mode: SpatialMonitorMode::SpeakerBed,
            hoa_order: SpatialHoaOrder::Third,
            hoa_decode_mode: SpatialHoaDecodeMode::MaxRe,
            projection_mode: SpatialProjectionMode::TopDown,
            head_orientation: HeadOrientation::default(),
            lfe_management: LfeManagementSpec::default(),
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            block_size: DEFAULT_BLOCK_SIZE,
            include_lfe_in_downmix: false,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialAudioBridgeError> {
        self.head_orientation.validate()?;
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpatialAudioBridgeError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !matches!(self.block_size, 32 | 64 | 128 | 256 | 512 | 1024) {
            return Err(SpatialAudioBridgeError::InvalidBlockSize {
                block_size: self.block_size,
            });
        }
        if !self.lfe_management.lfe_gain_db.is_finite()
            || self.lfe_management.lfe_gain_db < MIN_LFE_GAIN_DB
            || self.lfe_management.lfe_gain_db > MAX_LFE_GAIN_DB
        {
            return Err(SpatialAudioBridgeError::InvalidGainDb {
                value_db: self.lfe_management.lfe_gain_db,
                min_db: MIN_LFE_GAIN_DB,
                max_db: MAX_LFE_GAIN_DB,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeakerMatrixCell {
    pub channel: SpeakerChannelId,
    pub code: String,
    pub index: usize,
    pub position: SphericalPosition,
    pub is_lfe: bool,
    pub linear_gain: f64,
    pub meter_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialObjectSummary {
    pub object_id: String,
    pub name: String,
    pub node_kind: SpatialNodeKind,
    pub track_id: Option<TrackId>,
    pub bus_id: Option<BusId>,
    pub bed_channel: Option<SpeakerChannelId>,
    pub keyframe_count: usize,
    pub mute: bool,
    pub position: SphericalPosition,
    pub cartesian: CartesianPosition,
    pub spread: f64,
    pub gain: f64,
    pub lfe_send_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpatialTrajectorySample {
    pub tick: Tick,
    pub pose: EvaluatedSpatialPose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialPrimitiveBudgetReport {
    pub dome_budget: usize,
    pub matrix_budget: usize,
    pub combined_budget: usize,
    pub hard_limit: usize,
    pub within_frame_limit: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialBridgeSnapshot {
    pub schema_version: u32,
    pub extension_key: String,
    pub layout_label_zh: String,
    pub monitor_label_zh: String,
    pub hoa_label_zh: String,
    pub hoa_decode_label_zh: String,
    pub projection_label_zh: String,
    pub render_config: SpatialRenderConfig,
    pub health: SpatialStudioExtensionHealth,
    pub objects: Vec<SpatialObjectSummary>,
    pub speakers: Vec<SpeakerMatrixCell>,
    pub budget: SpatialPrimitiveBudgetReport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialAudioBridge {
    state: SpatialStudioProjectState,
    config: SpatialRenderConfig,
}

impl SpatialAudioBridge {
    #[must_use]
    pub fn new(layout: BedLayoutKind) -> Self {
        Self {
            state: SpatialStudioProjectState::new(layout),
            config: SpatialRenderConfig::new(layout),
        }
    }

    pub fn from_project(project: &Project) -> Result<Self, SpatialAudioBridgeError> {
        let state = load_project_spatial_studio_optional(project)?
            .unwrap_or_else(|| SpatialStudioProjectState::new(BedLayoutKind::Stereo20));
        let mut config = SpatialRenderConfig::new(state.master_bed_layout);
        config.lfe_management = state.lfe_management.canonicalized();
        Ok(Self { state, config })
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<u64, SpatialAudioBridgeError> {
        self.config.validate()?;
        validate_spatial_studio_state(&self.state)?;
        let checksum = store_project_spatial_studio_optional(project, Some(&self.state))?;
        Ok(checksum)
    }

    #[must_use]
    pub fn build_showcase(layout: BedLayoutKind) -> Self {
        let state = build_showcase_spatial_studio_state(layout);
        let mut config = SpatialRenderConfig::new(layout);
        config.lfe_management = state.lfe_management.canonicalized();
        Self { state, config }
    }

    #[must_use]
    pub fn state(&self) -> &SpatialStudioProjectState {
        &self.state
    }

    #[must_use]
    pub fn config(&self) -> &SpatialRenderConfig {
        &self.config
    }

    #[must_use]
    pub fn layout_label_zh(&self) -> &'static str {
        match self.state.master_bed_layout {
            BedLayoutKind::Stereo20 => "立体声 2.0 声床",
            BedLayoutKind::Surround51 => "环绕声 5.1 声床",
            BedLayoutKind::Atmos714 => "全景声 7.1.4 声床",
        }
    }

    pub fn set_master_bed_layout(
        &mut self,
        layout: BedLayoutKind,
    ) -> Result<(), SpatialAudioBridgeError> {
        let mut next_state = self.state.clone();
        next_state.master_bed_layout = layout;
        next_state.programme.reference_layout = layout;
        if let Some(bed_pack) = next_state
            .pack_formats
            .values_mut()
            .find(|pack| pack.node_kind == SpatialNodeKind::Bed)
        {
            bed_pack.bed_layout = Some(layout);
            bed_pack.name = format!("标准声床 {}", layout.label());
        }
        for obj in next_state.objects.values_mut() {
            if obj.node_kind == SpatialNodeKind::Bed
                && let Some(ch) = obj.bed_channel
                && layout.find_channel(ch).is_none()
            {
                obj.bed_channel = None;
            }
        }
        validate_spatial_studio_state(&next_state)?;
        self.state = next_state.canonicalized();
        self.config.master_bed_layout = layout;
        Ok(())
    }

    pub fn set_monitor_mode(&mut self, mode: SpatialMonitorMode) {
        self.config.monitor_mode = mode;
    }

    pub fn set_hoa_order(&mut self, order: SpatialHoaOrder) {
        self.config.hoa_order = order;
    }

    pub fn set_hoa_decode_mode(&mut self, mode: SpatialHoaDecodeMode) {
        self.config.hoa_decode_mode = mode;
    }

    pub fn set_projection_mode(&mut self, mode: SpatialProjectionMode) {
        self.config.projection_mode = mode;
    }

    pub fn set_include_lfe_in_downmix(&mut self, include: bool) {
        self.config.include_lfe_in_downmix = include;
    }

    pub fn set_head_orientation(
        &mut self,
        orientation: HeadOrientation,
    ) -> Result<(), SpatialAudioBridgeError> {
        orientation.validate()?;
        self.config.head_orientation = HeadOrientation {
            yaw_deg: normalize_zero(orientation.yaw_deg),
            pitch_deg: normalize_zero(orientation.pitch_deg),
            roll_deg: normalize_zero(orientation.roll_deg),
        };
        Ok(())
    }

    pub fn set_lfe_management(
        &mut self,
        spec: LfeManagementSpec,
    ) -> Result<(), SpatialAudioBridgeError> {
        let mut next_state = self.state.clone();
        next_state.lfe_management = spec.canonicalized();
        validate_spatial_studio_state(&next_state)?;
        self.state = next_state;
        self.config.lfe_management = self.state.lfe_management.clone();
        Ok(())
    }

    pub fn set_render_timing(
        &mut self,
        sample_rate_hz: f64,
        block_size: usize,
    ) -> Result<(), SpatialAudioBridgeError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpatialAudioBridgeError::InvalidSampleRate { sample_rate_hz });
        }
        if !matches!(block_size, 32 | 64 | 128 | 256 | 512 | 1024) {
            return Err(SpatialAudioBridgeError::InvalidBlockSize { block_size });
        }
        self.config.sample_rate_hz = sample_rate_hz;
        self.config.block_size = block_size;
        Ok(())
    }

    pub fn upsert_dynamic_object(
        &mut self,
        object_id: &str,
        name: &str,
        track_id: Option<TrackId>,
        position: SphericalPosition,
        spread: f64,
        gain: f64,
    ) -> Result<(), SpatialAudioBridgeError> {
        if object_id.trim().is_empty() {
            return Err(SpatialAudioBridgeError::EmptyObjectId);
        }
        if name.trim().is_empty() {
            return Err(SpatialAudioBridgeError::EmptyObjectName);
        }
        if !self.state.objects.contains_key(object_id)
            && self.state.objects.len() >= MAX_SPATIAL_ACTIVE_OBJECTS
        {
            return Err(SpatialAudioBridgeError::ObjectLimitExceeded {
                current: self.state.objects.len(),
                max: MAX_SPATIAL_ACTIVE_OBJECTS,
            });
        }

        let pack_format_id = self
            .find_pack_format_id(SpatialNodeKind::DynamicObject)
            .ok_or_else(|| SpatialAudioBridgeError::MissingPackFormat {
                node_kind: "动态三维对象".to_string(),
            })?;

        let existing_keyframes = self
            .state
            .objects
            .get(object_id)
            .map(|obj| obj.keyframes.clone())
            .unwrap_or_default();
        let existing_lfe_send = self
            .state
            .objects
            .get(object_id)
            .map(|obj| obj.lfe_send_gain)
            .unwrap_or(0.0);
        let existing_mute = self
            .state
            .objects
            .get(object_id)
            .map(|obj| obj.mute)
            .unwrap_or(false);

        let object = AdmObjectMeta {
            object_id: object_id.to_string(),
            name: name.to_string(),
            node_kind: SpatialNodeKind::DynamicObject,
            track_id,
            bus_id: None,
            pack_format_id,
            bed_channel: None,
            default_position: position.canonicalized(),
            default_spread: normalize_zero(spread),
            default_gain: normalize_zero(gain),
            lfe_send_gain: existing_lfe_send,
            mute: existing_mute,
            keyframes: existing_keyframes,
        };

        let mut next_state = self.state.clone();
        next_state.objects.insert(object_id.to_string(), object);
        Self::register_object_in_content(&mut next_state, object_id);
        validate_spatial_studio_state(&next_state)?;
        self.state = next_state.canonicalized();
        Ok(())
    }

    pub fn upsert_bed_object(
        &mut self,
        object_id: &str,
        name: &str,
        bus_id: Option<BusId>,
        channel: SpeakerChannelId,
        gain: f64,
    ) -> Result<(), SpatialAudioBridgeError> {
        if object_id.trim().is_empty() {
            return Err(SpatialAudioBridgeError::EmptyObjectId);
        }
        if name.trim().is_empty() {
            return Err(SpatialAudioBridgeError::EmptyObjectName);
        }
        if !self.state.objects.contains_key(object_id)
            && self.state.objects.len() >= MAX_SPATIAL_ACTIVE_OBJECTS
        {
            return Err(SpatialAudioBridgeError::ObjectLimitExceeded {
                current: self.state.objects.len(),
                max: MAX_SPATIAL_ACTIVE_OBJECTS,
            });
        }
        let Some(speaker) = self.state.master_bed_layout.find_channel(channel) else {
            return Err(SpatialAudioBridgeError::InvalidBedChannelForLayout {
                layout: self.state.master_bed_layout.label().to_string(),
                channel: channel.code().to_string(),
            });
        };
        let pack_format_id = self
            .find_pack_format_id(SpatialNodeKind::Bed)
            .ok_or_else(|| SpatialAudioBridgeError::MissingPackFormat {
                node_kind: "标准声床".to_string(),
            })?;

        let object = AdmObjectMeta {
            object_id: object_id.to_string(),
            name: name.to_string(),
            node_kind: SpatialNodeKind::Bed,
            track_id: None,
            bus_id,
            pack_format_id,
            bed_channel: Some(channel),
            default_position: speaker.position.canonicalized(),
            default_spread: 0.0,
            default_gain: normalize_zero(gain),
            lfe_send_gain: if speaker.is_lfe { 1.0 } else { 0.0 },
            mute: false,
            keyframes: Vec::new(),
        };

        let mut next_state = self.state.clone();
        next_state.objects.insert(object_id.to_string(), object);
        Self::register_object_in_content(&mut next_state, object_id);
        validate_spatial_studio_state(&next_state)?;
        self.state = next_state.canonicalized();
        Ok(())
    }

    pub fn remove_object(
        &mut self,
        object_id: &str,
    ) -> Result<AdmObjectMeta, SpatialAudioBridgeError> {
        let Some(removed) = self.state.objects.remove(object_id) else {
            return Err(SpatialAudioBridgeError::ObjectNotFound {
                object_id: object_id.to_string(),
            });
        };
        for content in self.state.contents.values_mut() {
            content.object_ids.remove(object_id);
        }
        Ok(removed)
    }

    pub fn set_object_mute(
        &mut self,
        object_id: &str,
        mute: bool,
    ) -> Result<(), SpatialAudioBridgeError> {
        let Some(obj) = self.state.objects.get_mut(object_id) else {
            return Err(SpatialAudioBridgeError::ObjectNotFound {
                object_id: object_id.to_string(),
            });
        };
        obj.mute = mute;
        Ok(())
    }

    pub fn set_object_position(
        &mut self,
        object_id: &str,
        position: SphericalPosition,
    ) -> Result<(), SpatialAudioBridgeError> {
        position.validate("position")?;
        let Some(obj) = self.state.objects.get_mut(object_id) else {
            return Err(SpatialAudioBridgeError::ObjectNotFound {
                object_id: object_id.to_string(),
            });
        };
        obj.default_position = position.canonicalized();
        Ok(())
    }

    pub fn set_object_lfe_send(
        &mut self,
        object_id: &str,
        lfe_send_gain: f64,
    ) -> Result<(), SpatialAudioBridgeError> {
        if !lfe_send_gain.is_finite() || !(0.0..=1.0).contains(&lfe_send_gain) {
            return Err(SpatialAudioBridgeError::InvalidLfeSendGain {
                value: lfe_send_gain,
            });
        }
        let Some(obj) = self.state.objects.get_mut(object_id) else {
            return Err(SpatialAudioBridgeError::ObjectNotFound {
                object_id: object_id.to_string(),
            });
        };
        obj.lfe_send_gain = normalize_zero(lfe_send_gain);
        Ok(())
    }

    pub fn upsert_keyframe(
        &mut self,
        object_id: &str,
        keyframe: TrajectoryKeyframe,
    ) -> Result<(), SpatialAudioBridgeError> {
        keyframe.validate("keyframe")?;
        let mut next_state = self.state.clone();
        let Some(obj) = next_state.objects.get_mut(object_id) else {
            return Err(SpatialAudioBridgeError::ObjectNotFound {
                object_id: object_id.to_string(),
            });
        };
        let canonical_kf = keyframe.canonicalized();
        if let Some(pos) = obj
            .keyframes
            .iter()
            .position(|existing| existing.tick == canonical_kf.tick)
        {
            if let Some(slot) = obj.keyframes.get_mut(pos) {
                *slot = canonical_kf;
            }
        } else {
            let insert_idx = obj
                .keyframes
                .partition_point(|existing| existing.tick < canonical_kf.tick);
            obj.keyframes.insert(insert_idx, canonical_kf);
        }
        validate_spatial_studio_state(&next_state)?;
        self.state = next_state;
        Ok(())
    }

    pub fn clear_keyframes(&mut self, object_id: &str) -> Result<(), SpatialAudioBridgeError> {
        let Some(obj) = self.state.objects.get_mut(object_id) else {
            return Err(SpatialAudioBridgeError::ObjectNotFound {
                object_id: object_id.to_string(),
            });
        };
        obj.keyframes.clear();
        Ok(())
    }

    pub fn evaluate_pose(
        &self,
        object_id: &str,
        tick: Tick,
    ) -> Result<EvaluatedSpatialPose, SpatialAudioBridgeError> {
        Ok(evaluate_node_pose_at_tick(&self.state, object_id, tick)?)
    }

    pub fn sample_trajectory(
        &self,
        object_id: &str,
        start_tick: Tick,
        end_tick: Tick,
        step_ticks: u64,
    ) -> Result<Vec<SpatialTrajectorySample>, SpatialAudioBridgeError> {
        if step_ticks == 0 {
            return Err(SpatialAudioBridgeError::InvalidTrajectoryStep);
        }
        if start_tick > end_tick {
            return Err(SpatialAudioBridgeError::InvalidTrajectoryRange {
                start_tick: start_tick.get(),
                end_tick: end_tick.get(),
            });
        }
        let mut samples = Vec::new();
        let mut current = start_tick.get();
        let end = end_tick.get();
        while current <= end {
            let tick = Tick::new(current);
            let pose = evaluate_node_pose_at_tick(&self.state, object_id, tick)?;
            samples.push(SpatialTrajectorySample { tick, pose });
            if current == end {
                break;
            }
            current = current.saturating_add(step_ticks).min(end);
        }
        Ok(samples)
    }

    pub fn spherical_to_cartesian_checked(
        position: SphericalPosition,
    ) -> Result<CartesianPosition, SpatialAudioBridgeError> {
        Ok(spherical_to_cartesian(position)?)
    }

    pub fn cartesian_to_spherical_checked(
        cartesian: CartesianPosition,
    ) -> Result<SphericalPosition, SpatialAudioBridgeError> {
        Ok(cartesian_to_spherical(cartesian)?)
    }

    #[must_use]
    pub fn shortest_arc_step_deg(from_deg: f64, to_deg: f64, t: f64) -> f64 {
        let clamped_t = t.clamp(0.0, 1.0);
        let delta = shortest_azimuth_delta_deg(from_deg, to_deg);
        normalize_azimuth_deg(from_deg + delta * clamped_t).clamp(MIN_AZIMUTH_DEG, MAX_AZIMUTH_DEG)
    }

    pub fn estimate_speaker_gains(
        &self,
        pose: &EvaluatedSpatialPose,
    ) -> Result<Vec<(SpeakerChannelId, f64)>, SpatialAudioBridgeError> {
        let speakers = self.state.master_bed_layout.speakers();
        let source_unit = spherical_to_unit_cartesian(pose.position)?;
        let spread = pose.spread.clamp(MIN_SPREAD, MAX_SPREAD);
        let sharpness = 4.0 - spread * 3.0;

        let mut weights = Vec::with_capacity(speakers.len());
        let mut sum_sq = 0.0_f64;

        for spec in speakers {
            if spec.is_lfe {
                weights.push((spec.channel, 0.0));
                continue;
            }
            let speaker_unit = spherical_to_unit_cartesian(spec.position)?;
            let dot = (source_unit.x * speaker_unit.x
                + source_unit.y * speaker_unit.y
                + source_unit.z * speaker_unit.z)
                .clamp(-1.0, 1.0);
            let raw = (0.5 * (dot + 1.0)).powf(sharpness);
            weights.push((spec.channel, raw));
            sum_sq += raw * raw;
        }

        let norm = if sum_sq > 1e-18 { sum_sq.sqrt() } else { 1.0 };
        let gain_scale = pose.gain.clamp(MIN_GAIN_LINEAR, MAX_GAIN_LINEAR);

        for (_, weight) in &mut weights {
            *weight = normalize_zero((*weight / norm) * gain_scale);
        }

        Ok(weights)
    }

    #[must_use]
    pub fn compute_primitive_budget(&self) -> SpatialPrimitiveBudgetReport {
        let combined_budget = DOME_MAX_PRIMITIVES + MATRIX_MAX_PRIMITIVES;
        SpatialPrimitiveBudgetReport {
            dome_budget: DOME_MAX_PRIMITIVES,
            matrix_budget: MATRIX_MAX_PRIMITIVES,
            combined_budget,
            hard_limit: COMBINED_SPATIAL_MAX_PRIMITIVES,
            within_frame_limit: combined_budget <= COMBINED_SPATIAL_MAX_PRIMITIVES,
        }
    }

    pub fn build_snapshot(
        &self,
        tick: Tick,
        project: &Project,
    ) -> Result<SpatialBridgeSnapshot, SpatialAudioBridgeError> {
        self.config.validate()?;
        let health = spatial_studio_health_check(project);
        let speakers_spec = self.state.master_bed_layout.speakers();
        let mut speaker_energy_sq = vec![0.0_f64; speakers_spec.len()];
        let mut objects = Vec::with_capacity(self.state.objects.len());

        for (object_id, obj) in &self.state.objects {
            let pose = evaluate_node_pose_at_tick(&self.state, object_id, tick)?;
            if !obj.mute {
                match obj.node_kind {
                    SpatialNodeKind::Bed => {
                        if let Some(ch) = obj.bed_channel
                            && let Some(spec) = self.state.master_bed_layout.find_channel(ch)
                            && let Some(slot) = speaker_energy_sq.get_mut(spec.index)
                        {
                            *slot += pose.gain * pose.gain;
                        }
                    }
                    SpatialNodeKind::DynamicObject => {
                        let gains = self.estimate_speaker_gains(&pose)?;
                        for (ch, weight) in gains {
                            if let Some(spec) = self.state.master_bed_layout.find_channel(ch)
                                && let Some(slot) = speaker_energy_sq.get_mut(spec.index)
                            {
                                *slot += weight * weight;
                            }
                        }
                        if self.state.lfe_management.enabled
                            && let Some(lfe_idx) = self.state.master_bed_layout.lfe_channel_index()
                            && let Some(slot) = speaker_energy_sq.get_mut(lfe_idx)
                        {
                            let lfe_trim =
                                10.0_f64.powf(self.state.lfe_management.lfe_gain_db / 20.0);
                            let lfe_amp = pose.gain * obj.lfe_send_gain * lfe_trim;
                            *slot += lfe_amp * lfe_amp;
                        }
                    }
                }
            }

            objects.push(SpatialObjectSummary {
                object_id: obj.object_id.clone(),
                name: obj.name.clone(),
                node_kind: obj.node_kind,
                track_id: obj.track_id,
                bus_id: obj.bus_id,
                bed_channel: obj.bed_channel,
                keyframe_count: obj.keyframes.len(),
                mute: obj.mute,
                position: pose.position,
                cartesian: pose.cartesian,
                spread: pose.spread,
                gain: pose.gain,
                lfe_send_gain: obj.lfe_send_gain,
            });
        }

        let mut speakers = Vec::with_capacity(speakers_spec.len());
        for spec in speakers_spec {
            let energy = speaker_energy_sq.get(spec.index).copied().unwrap_or(0.0);
            let linear_gain = energy.sqrt();
            let meter_db = if linear_gain > 1e-6 {
                (20.0 * linear_gain.log10()).clamp(-120.0, 24.0)
            } else {
                -120.0
            };
            speakers.push(SpeakerMatrixCell {
                channel: spec.channel,
                code: spec.channel.code().to_string(),
                index: spec.index,
                position: spec.position,
                is_lfe: spec.is_lfe,
                linear_gain: normalize_zero(linear_gain),
                meter_db: normalize_zero(meter_db),
            });
        }

        Ok(SpatialBridgeSnapshot {
            schema_version: SPATIAL_BRIDGE_SCHEMA_VERSION,
            extension_key: SPATIAL_STUDIO_EXTENSION_KEY.to_string(),
            layout_label_zh: self.layout_label_zh().to_string(),
            monitor_label_zh: self.config.monitor_mode.label_zh().to_string(),
            hoa_label_zh: self.config.hoa_order.label_zh().to_string(),
            hoa_decode_label_zh: self.config.hoa_decode_mode.label_zh().to_string(),
            projection_label_zh: self.config.projection_mode.label_zh().to_string(),
            render_config: self.config.clone(),
            health,
            objects,
            speakers,
            budget: self.compute_primitive_budget(),
        })
    }

    pub fn checksum_fnv1a(&self) -> Result<u64, SpatialAudioBridgeError> {
        Ok(canonical_spatial_studio_fnv1a_64(&self.state)?)
    }

    pub fn to_canonical_json(&self) -> Result<String, SpatialAudioBridgeError> {
        Ok(self.state.to_canonical_json()?)
    }

    pub fn from_canonical_json(raw: &str) -> Result<Self, SpatialAudioBridgeError> {
        let state = SpatialStudioProjectState::from_canonical_json(raw)?;
        let mut config = SpatialRenderConfig::new(state.master_bed_layout);
        config.lfe_management = state.lfe_management.canonicalized();
        Ok(Self { state, config })
    }

    pub fn check_elevation_bounds(elevation_deg: f64) -> bool {
        elevation_deg.is_finite()
            && (MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg)
    }

    fn find_pack_format_id(&self, kind: SpatialNodeKind) -> Option<String> {
        self.state
            .pack_formats
            .iter()
            .find(|(_, pack)| pack.node_kind == kind)
            .map(|(id, _)| id.clone())
    }

    fn register_object_in_content(state: &mut SpatialStudioProjectState, object_id: &str) {
        if let Some(content) = state.contents.values_mut().next() {
            content.object_ids.insert(object_id.to_string());
        } else {
            let mut object_ids = std::collections::BTreeSet::new();
            object_ids.insert(object_id.to_string());
            let content_id = "AC_0001".to_string();
            state.contents.insert(
                content_id.clone(),
                AdmContentMeta {
                    content_id: content_id.clone(),
                    name: "主空间声场".to_string(),
                    object_ids,
                },
            );
            state.programme.content_ids.insert(content_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NonEmptyString;
    use crate::spatial_bed_model::TrajectoryInterpolation;
    use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

    fn make_test_project() -> Result<Project, String> {
        let name = NonEmptyString::new("空间音频测试工程").map_err(|e| e.to_string())?;
        let bpm = BpmMilli::new(120_000).map_err(|e| e.to_string())?;
        let sig = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
        Ok(Project::new(name, Timebase::new(bpm, sig)))
    }

    #[test]
    fn default_layouts_and_labels_match_zh() {
        let b20 = SpatialAudioBridge::new(BedLayoutKind::Stereo20);
        assert_eq!(b20.state().master_bed_layout.channel_count(), 2);
        assert_eq!(b20.layout_label_zh(), "立体声 2.0 声床");

        let b51 = SpatialAudioBridge::new(BedLayoutKind::Surround51);
        assert_eq!(b51.state().master_bed_layout.channel_count(), 6);
        assert_eq!(b51.layout_label_zh(), "环绕声 5.1 声床");

        let b714 = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
        assert_eq!(b714.state().master_bed_layout.channel_count(), 12);
        assert_eq!(b714.layout_label_zh(), "全景声 7.1.4 声床");
        assert_eq!(SpatialHoaOrder::Third.channel_count(), HOA3_CHANNEL_COUNT);
        assert_eq!(SpatialHoaOrder::First.channel_count(), HOA1_CHANNEL_COUNT);
    }

    #[test]
    fn project_persistence_roundtrip_and_checksum_are_deterministic() {
        let Ok(mut project) = make_test_project() else {
            return;
        };
        let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
        let pos = SphericalPosition::new_unchecked(45.0, 30.0, 2.5);
        assert!(
            bridge
                .upsert_dynamic_object("AO_1", "主奏合成器", None, pos, 0.2, 1.0)
                .is_ok()
        );
        let checksum_saved = bridge.save_to_project(&mut project);
        assert!(checksum_saved.is_ok());

        let reloaded = SpatialAudioBridge::from_project(&project);
        assert!(reloaded.is_ok());
        if let Ok(reloaded_bridge) = reloaded {
            assert_eq!(bridge.checksum_fnv1a(), reloaded_bridge.checksum_fnv1a());
            assert_eq!(
                bridge.to_canonical_json(),
                reloaded_bridge.to_canonical_json()
            );
            assert_eq!(reloaded_bridge.state().objects.len(), 1);
        }
    }

    #[test]
    fn object_limit_and_bed_channel_validation() {
        let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Stereo20);
        assert!(
            bridge
                .upsert_bed_object(
                    "BED_INVALID",
                    "无效高度声道",
                    None,
                    SpeakerChannelId::Ltf,
                    1.0
                )
                .is_err()
        );
        assert!(
            bridge
                .upsert_bed_object("BED_L", "左声床", None, SpeakerChannelId::L, 0.8)
                .is_ok()
        );
        for idx in 1..MAX_SPATIAL_ACTIVE_OBJECTS {
            let id = format!("AO_{idx:02}");
            let name = format!("对象 {idx}");
            assert!(
                bridge
                    .upsert_dynamic_object(
                        &id,
                        &name,
                        None,
                        SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
                        0.1,
                        1.0
                    )
                    .is_ok()
            );
        }
        let overflow = bridge.upsert_dynamic_object(
            "AO_OVERFLOW",
            "超限对象",
            None,
            SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
            0.1,
            1.0,
        );
        assert!(matches!(
            overflow,
            Err(SpatialAudioBridgeError::ObjectLimitExceeded {
                current: 32,
                max: 32
            })
        ));
        assert!(bridge.remove_object("AO_01").is_ok());
        assert_eq!(bridge.state().objects.len(), MAX_SPATIAL_ACTIVE_OBJECTS - 1);
    }

    #[test]
    fn shortest_arc_trajectory_crosses_pm_180_cleanly() {
        let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
        assert!(
            bridge
                .upsert_dynamic_object(
                    "AO_ARC",
                    "跨界轨迹对象",
                    None,
                    SphericalPosition::new_unchecked(170.0, 10.0, 2.0),
                    0.1,
                    1.0,
                )
                .is_ok()
        );
        assert!(
            bridge
                .upsert_keyframe(
                    "AO_ARC",
                    TrajectoryKeyframe {
                        tick: Tick::new(0),
                        position: SphericalPosition::new_unchecked(170.0, 10.0, 2.0),
                        spread: 0.1,
                        gain: 1.0,
                        interpolation: TrajectoryInterpolation::Linear,
                    },
                )
                .is_ok()
        );
        assert!(
            bridge
                .upsert_keyframe(
                    "AO_ARC",
                    TrajectoryKeyframe {
                        tick: Tick::new(1000),
                        position: SphericalPosition::new_unchecked(-170.0, 20.0, 3.0),
                        spread: 0.3,
                        gain: 0.5,
                        interpolation: TrajectoryInterpolation::Linear,
                    },
                )
                .is_ok()
        );

        let mid = bridge.evaluate_pose("AO_ARC", Tick::new(500));
        assert!(mid.is_ok());
        if let Ok(pose) = mid {
            assert!((pose.position.azimuth_deg.abs() - 180.0).abs() <= 1e-9);
            assert!((pose.position.elevation_deg - 15.0).abs() <= 1e-9);
            assert!((pose.position.distance_m - 2.5).abs() <= 1e-9);
        }

        let samples = bridge.sample_trajectory("AO_ARC", Tick::new(0), Tick::new(1000), 250);
        assert!(samples.is_ok());
        if let Ok(list) = samples {
            assert_eq!(list.len(), 5);
        }
        assert!(bridge.clear_keyframes("AO_ARC").is_ok());
    }

    #[test]
    fn spherical_cartesian_roundtrip_and_speaker_power_norm() {
        let pos = SphericalPosition::new_unchecked(-125.0, 32.5, 4.2);
        let cart = SpatialAudioBridge::spherical_to_cartesian_checked(pos);
        assert!(cart.is_ok());
        if let Ok(c) = cart {
            let back = SpatialAudioBridge::cartesian_to_spherical_checked(c);
            assert!(back.is_ok());
            if let Ok(b) = back {
                assert!((b.azimuth_deg - pos.azimuth_deg).abs() <= 1e-12);
                assert!((b.elevation_deg - pos.elevation_deg).abs() <= 1e-12);
                assert!((b.distance_m - pos.distance_m).abs() <= 1e-12);
            }
        }

        let bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
        let pose = EvaluatedSpatialPose {
            tick: Tick::new(0),
            position: SphericalPosition::new_unchecked(30.0, 0.0, 2.0),
            cartesian: CartesianPosition::new(-1.0, 1.732, 0.0),
            spread: 0.2,
            gain: 1.0,
        };
        let gains = bridge.estimate_speaker_gains(&pose);
        assert!(gains.is_ok());
        if let Ok(list) = gains {
            assert_eq!(list.len(), MAX_SPEAKER_MATRIX_CHANNELS);
            let mut sum_sq = 0.0_f64;
            for (ch, g) in list {
                if ch == SpeakerChannelId::Lfe {
                    assert_eq!(g, 0.0);
                }
                sum_sq += g * g;
            }
            assert!((sum_sq - 1.0).abs() <= 1e-9);
        }
    }

    #[test]
    fn render_config_validation_and_snapshot_budget() {
        let mut bridge = SpatialAudioBridge::build_showcase(BedLayoutKind::Atmos714);
        assert!(
            bridge
                .set_head_orientation(HeadOrientation::default())
                .is_ok()
        );
        assert!(
            bridge
                .set_head_orientation(HeadOrientation {
                    yaw_deg: 220.0,
                    pitch_deg: 0.0,
                    roll_deg: 0.0,
                })
                .is_err()
        );
        assert!(bridge.set_render_timing(48000.0, 128).is_ok());
        assert!(bridge.set_render_timing(48000.0, 100).is_err());
        assert!(bridge.set_render_timing(1000.0, 256).is_err());

        bridge.set_monitor_mode(SpatialMonitorMode::BinauralHrtf);
        bridge.set_hoa_order(SpatialHoaOrder::Third);
        bridge.set_hoa_decode_mode(SpatialHoaDecodeMode::AllRad);
        bridge.set_projection_mode(SpatialProjectionMode::Isometric);
        bridge.set_include_lfe_in_downmix(true);

        let Ok(mut project) = make_test_project() else {
            return;
        };
        assert!(bridge.save_to_project(&mut project).is_ok());
        let snapshot = bridge.build_snapshot(Tick::new(960), &project);
        assert!(snapshot.is_ok());
        if let Ok(snap) = snapshot {
            assert!(snap.health.present);
            assert!(snap.health.checksum_valid);
            assert!(snap.budget.within_frame_limit);
            assert_eq!(snap.speakers.len(), 12);
            assert_eq!(snap.objects.len(), 1);
            assert_eq!(snap.monitor_label_zh, "解析双耳监听");
        }
    }

    #[test]
    fn source_hygiene_guard() {
        let src = include_str!("spatial_audio_bridge.rs");
        let banned = [
            ["/", "/"].concat(),
            ["/", "*"].concat(),
            ["un", "safe"].concat(),
            ["ex", "tern"].concat(),
            ["Hash", "Map"].concat(),
            ["Hash", "Set"].concat(),
            [".un", "wrap("].concat(),
            [".ex", "pect("].concat(),
            ["pan", "ic!("].concat(),
            ["to", "do!("].concat(),
            ["unimple", "mented!("].concat(),
        ];
        for token in banned {
            assert!(!src.contains(&token), "发现违禁标记: {token}");
        }
    }
}
