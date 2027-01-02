use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_ID_LEN: usize = 96;
const MAX_TITLE_LEN: usize = 160;
const MAX_TAG_COUNT: usize = 32;
const MAX_DEPENDENCY_DEPTH: usize = 16;
const CURRENT_CATALOG_SCHEMA: u16 = 1;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CatalogItemKind {
    ProjectTemplate,
    TrackPreset,
    FxChainPreset,
    BusTemplate,
    InstrumentRackPreset,
}

impl CatalogItemKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ProjectTemplate => "工程模板",
            Self::TrackPreset => "轨道预设",
            Self::FxChainPreset => "效果链预设",
            Self::BusTemplate => "总线模板",
            Self::InstrumentRackPreset => "乐器机架预设",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::ProjectTemplate => 1,
            Self::TrackPreset => 2,
            Self::FxChainPreset => 3,
            Self::BusTemplate => 4,
            Self::InstrumentRackPreset => 5,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CatalogTier {
    FactoryBuiltIn,
    OfficialExpansion,
    TeamShared,
    UserLocal,
    SessionSnapshot,
}

impl CatalogTier {
    pub fn precedence_rank(self) -> u8 {
        match self {
            Self::FactoryBuiltIn => 1,
            Self::OfficialExpansion => 2,
            Self::TeamShared => 3,
            Self::UserLocal => 4,
            Self::SessionSnapshot => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FactoryBuiltIn => "出厂内置",
            Self::OfficialExpansion => "官方扩展",
            Self::TeamShared => "团队共享",
            Self::UserLocal => "用户本地",
            Self::SessionSnapshot => "会话快照",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CatalogStatus {
    Active,
    Deprecated,
    Quarantined,
    Archived,
}

impl CatalogStatus {
    pub fn code(self) -> u8 {
        match self {
            Self::Active => 1,
            Self::Deprecated => 2,
            Self::Quarantined => 3,
            Self::Archived => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "活跃可用",
            Self::Deprecated => "已弃用",
            Self::Quarantined => "已隔离",
            Self::Archived => "已归档",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TrackKind {
    Audio,
    MidiInstrument,
    AuxBus,
    VcaFolder,
    MasterBus,
    ReturnFx,
    VideoSync,
}

impl TrackKind {
    pub fn code(self) -> u8 {
        match self {
            Self::Audio => 1,
            Self::MidiInstrument => 2,
            Self::AuxBus => 3,
            Self::VcaFolder => 4,
            Self::MasterBus => 5,
            Self::ReturnFx => 6,
            Self::VideoSync => 7,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
    Atmos714,
    AmbisonicsOrder(u8),
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::AmbisonicsOrder(order) => {
                let n = u16::from(order).saturating_add(1);
                n.saturating_mul(n)
            }
        }
    }

    pub fn validate(self) -> Result<(), CatalogError> {
        match self {
            Self::AmbisonicsOrder(order) if order == 0 || order > 7 => {
                Err(CatalogError::InvalidChannelLayout {
                    detail: format!("高阶立体声场阶数 {} 超出有效范围 1..=7", order),
                })
            }
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PluginFormat {
    BuiltIn,
    Clap,
    Vst3,
    AudioUnit,
    Lv2,
}

impl PluginFormat {
    pub fn code(self) -> u8 {
        match self {
            Self::BuiltIn => 1,
            Self::Clap => 2,
            Self::Vst3 => 3,
            Self::AudioUnit => 4,
            Self::Lv2 => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BuiltIn => "内置引擎",
            Self::Clap => "CLAP",
            Self::Vst3 => "VST3",
            Self::AudioUnit => "AudioUnit",
            Self::Lv2 => "LV2",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SemVer {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SemVer {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SemVerReq {
    pub min_inclusive: SemVer,
    pub max_exclusive: Option<SemVer>,
}

impl SemVerReq {
    pub fn at_least(min_inclusive: SemVer) -> Self {
        Self {
            min_inclusive,
            max_exclusive: None,
        }
    }

    pub fn bounded(min_inclusive: SemVer, max_exclusive: SemVer) -> Result<Self, CatalogError> {
        if max_exclusive <= min_inclusive {
            return Err(CatalogError::InvalidVersionRange {
                min_ver: min_inclusive,
                max_ver: max_exclusive,
            });
        }
        Ok(Self {
            min_inclusive,
            max_exclusive: Some(max_exclusive),
        })
    }

    pub fn validate(&self) -> Result<(), CatalogError> {
        if let Some(max_ver) = self.max_exclusive {
            if max_ver <= self.min_inclusive {
                return Err(CatalogError::InvalidVersionRange {
                    min_ver: self.min_inclusive,
                    max_ver,
                });
            }
        }
        Ok(())
    }

    pub fn satisfies(&self, version: SemVer) -> bool {
        if version < self.min_inclusive {
            return false;
        }
        match self.max_exclusive {
            Some(max_ver) => version < max_ver,
            None => true,
        }
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let min_ver = if self.min_inclusive >= other.min_inclusive {
            self.min_inclusive
        } else {
            other.min_inclusive
        };
        let max_ver = match (self.max_exclusive, other.max_exclusive) {
            (Some(a), Some(b)) => Some(if a <= b { a } else { b }),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        if let Some(upper) = max_ver {
            if upper <= min_ver {
                return None;
            }
        }
        Some(Self {
            min_inclusive: min_ver,
            max_exclusive: max_ver,
        })
    }
}

impl fmt::Display for SemVerReq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.max_exclusive {
            Some(max_ver) => write!(f, ">={} 且 <{}", self.min_inclusive, max_ver),
            None => write!(f, ">={}", self.min_inclusive),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DependencyCriticality {
    Required,
    Recommended,
    Optional,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FallbackBehavior {
    BlockLoad,
    BypassSlot,
    SubstituteBuiltIn(String),
    SilentPlaceholder,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DependencyTarget {
    Plugin {
        uid: String,
        display_name: String,
        format: PluginFormat,
        version_req: SemVerReq,
        min_channels: u16,
    },
    SamplePack {
        pack_id: String,
        display_name: String,
        version_req: SemVerReq,
        min_size_bytes: u64,
        checksum_hex: Option<String>,
    },
    ImpulseResponse {
        asset_id: String,
        relative_path: String,
        checksum_hex: String,
    },
    TrackPresetRef {
        preset_id: String,
        version_req: SemVerReq,
    },
    EngineFeature {
        feature_key: String,
        min_engine_version: SemVer,
    },
    AudioSpec {
        min_sample_rate_hz: u32,
        max_sample_rate_hz: u32,
        min_output_channels: u16,
    },
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DependencySpec {
    pub dep_id: String,
    pub target: DependencyTarget,
    pub criticality: DependencyCriticality,
    pub fallback: FallbackBehavior,
}

impl DependencySpec {
    pub fn validate(&self) -> Result<(), CatalogError> {
        validate_identifier(&self.dep_id, "依赖标识")?;
        match &self.target {
            DependencyTarget::Plugin {
                uid,
                display_name,
                version_req,
                min_channels,
                ..
            } => {
                validate_identifier(uid, "插件唯一标识")?;
                validate_non_empty_text(display_name, "插件显示名称", MAX_TITLE_LEN)?;
                version_req.validate()?;
                if *min_channels == 0 || *min_channels > 64 {
                    return Err(CatalogError::InvalidDependencySpec {
                        dep_id: self.dep_id.clone(),
                        reason: format!("插件最小声道数 {} 必须在 1..=64 之间", min_channels),
                    });
                }
            }
            DependencyTarget::SamplePack {
                pack_id,
                display_name,
                version_req,
                checksum_hex,
                ..
            } => {
                validate_identifier(pack_id, "采样包标识")?;
                validate_non_empty_text(display_name, "采样包名称", MAX_TITLE_LEN)?;
                version_req.validate()?;
                if let Some(hex) = checksum_hex {
                    validate_hex_checksum(hex, &self.dep_id)?;
                }
            }
            DependencyTarget::ImpulseResponse {
                asset_id,
                relative_path,
                checksum_hex,
            } => {
                validate_identifier(asset_id, "脉冲响应素材标识")?;
                validate_relative_asset_path(relative_path, &self.dep_id)?;
                validate_hex_checksum(checksum_hex, &self.dep_id)?;
            }
            DependencyTarget::TrackPresetRef {
                preset_id,
                version_req,
            } => {
                validate_identifier(preset_id, "引用预设标识")?;
                version_req.validate()?;
            }
            DependencyTarget::EngineFeature { feature_key, .. } => {
                validate_identifier(feature_key, "引擎特性标识")?;
            }
            DependencyTarget::AudioSpec {
                min_sample_rate_hz,
                max_sample_rate_hz,
                min_output_channels,
            } => {
                if *min_sample_rate_hz < 8000
                    || *max_sample_rate_hz > 768000
                    || min_sample_rate_hz > max_sample_rate_hz
                {
                    return Err(CatalogError::InvalidDependencySpec {
                        dep_id: self.dep_id.clone(),
                        reason: format!(
                            "音频采样率区间 {}..={} Hz 无效，允许范围为 8000..=768000 Hz",
                            min_sample_rate_hz, max_sample_rate_hz
                        ),
                    });
                }
                if *min_output_channels == 0 || *min_output_channels > 128 {
                    return Err(CatalogError::InvalidDependencySpec {
                        dep_id: self.dep_id.clone(),
                        reason: format!(
                            "最小输出声道数 {} 必须在 1..=128 之间",
                            min_output_channels
                        ),
                    });
                }
            }
        }
        if let FallbackBehavior::SubstituteBuiltIn(builtin_uid) = &self.fallback {
            validate_identifier(builtin_uid, "内置替代插件标识")?;
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackSlotBlueprint {
    pub slot_name: String,
    pub track_kind: TrackKind,
    pub channel_layout: ChannelLayout,
    pub preset_ref_id: Option<String>,
    pub bus_target: Option<String>,
    pub initial_muted: bool,
    pub initial_armed: bool,
}

impl TrackSlotBlueprint {
    pub fn validate(&self) -> Result<(), CatalogError> {
        validate_non_empty_text(&self.slot_name, "轨道蓝图名称", MAX_TITLE_LEN)?;
        self.channel_layout.validate()?;
        if let Some(ref_id) = &self.preset_ref_id {
            validate_identifier(ref_id, "轨道蓝图预设引用")?;
        }
        if let Some(target) = &self.bus_target {
            validate_identifier(target, "轨道目标总线标识")?;
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectTemplateDescriptor {
    pub default_bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub target_sample_rate_hz: u32,
    pub master_layout: ChannelLayout,
    pub track_blueprints: Vec<TrackSlotBlueprint>,
    pub bus_routing_edges: BTreeMap<String, BTreeSet<String>>,
}

impl ProjectTemplateDescriptor {
    pub fn validate(&self) -> Result<(), CatalogError> {
        if self.default_bpm_milli < 20_000 || self.default_bpm_milli > 999_000 {
            return Err(CatalogError::InvalidTemplateSpec {
                reason: format!(
                    "默认速度 {} 毫拍每分超出有效范围 20000..=999000",
                    self.default_bpm_milli
                ),
            });
        }
        if self.time_sig_num == 0 || self.time_sig_num > 32 {
            return Err(CatalogError::InvalidTemplateSpec {
                reason: format!("拍号分子 {} 超出有效范围 1..=32", self.time_sig_num),
            });
        }
        let valid_den = matches!(self.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_den {
            return Err(CatalogError::InvalidTemplateSpec {
                reason: format!(
                    "拍号分母 {} 无效，必须为 1、2、4、8、16 或 32",
                    self.time_sig_den
                ),
            });
        }
        if self.target_sample_rate_hz < 8000 || self.target_sample_rate_hz > 768000 {
            return Err(CatalogError::InvalidTemplateSpec {
                reason: format!(
                    "目标采样率 {} Hz 超出有效范围 8000..=768000",
                    self.target_sample_rate_hz
                ),
            });
        }
        self.master_layout.validate()?;
        let mut seen_names = BTreeSet::new();
        for bp in &self.track_blueprints {
            bp.validate()?;
            if !seen_names.insert(bp.slot_name.clone()) {
                return Err(CatalogError::InvalidTemplateSpec {
                    reason: format!("工程模板存在重复的轨道蓝图名称：{}", bp.slot_name),
                });
            }
        }
        for (src, dsts) in &self.bus_routing_edges {
            validate_identifier(src, "总线源节点标识")?;
            for dst in dsts {
                validate_identifier(dst, "总线目标节点标识")?;
            }
        }
        if let Some(cycle) = detect_directed_graph_cycle(&self.bus_routing_edges) {
            return Err(CatalogError::BusRoutingCycle { path: cycle });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackPresetDescriptor {
    pub track_kind: TrackKind,
    pub channel_layout: ChannelLayout,
    pub insert_plugin_uids: Vec<String>,
    pub send_bus_names: Vec<String>,
    pub parent_preset_id: Option<String>,
    pub default_gain_centi_db: i32,
    pub default_pan_permille: i16,
    pub freeze_compatible: bool,
}

impl TrackPresetDescriptor {
    pub fn validate(&self) -> Result<(), CatalogError> {
        self.channel_layout.validate()?;
        for uid in &self.insert_plugin_uids {
            validate_identifier(uid, "插入效果槽插件标识")?;
        }
        for bus in &self.send_bus_names {
            validate_identifier(bus, "发送总线名称")?;
        }
        if let Some(parent_id) = &self.parent_preset_id {
            validate_identifier(parent_id, "父级预设标识")?;
        }
        if self.default_gain_centi_db < -14_400 || self.default_gain_centi_db > 2_400 {
            return Err(CatalogError::InvalidPresetSpec {
                reason: format!(
                    "默认增益 {} 厘分贝超出有效范围 -14400..=2400",
                    self.default_gain_centi_db
                ),
            });
        }
        if self.default_pan_permille < -1000 || self.default_pan_permille > 1000 {
            return Err(CatalogError::InvalidPresetSpec {
                reason: format!(
                    "默认声像 {} 千分比超出有效范围 -1000..=1000",
                    self.default_pan_permille
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CatalogEntryPayload {
    ProjectTemplate(ProjectTemplateDescriptor),
    TrackPreset(TrackPresetDescriptor),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CatalogEntry {
    pub id: String,
    pub kind: CatalogItemKind,
    pub tier: CatalogTier,
    pub status: CatalogStatus,
    pub title: String,
    pub author: String,
    pub category: String,
    pub sub_category: Option<String>,
    pub tags: BTreeSet<String>,
    pub version: SemVer,
    pub schema_version: u16,
    pub created_at_epoch_sec: u64,
    pub updated_at_epoch_sec: u64,
    pub estimated_load_ms: u32,
    pub estimated_ram_mb: u32,
    pub favorite: bool,
    pub usage_count: u64,
    pub last_used_epoch_sec: Option<u64>,
    pub payload: CatalogEntryPayload,
    pub dependencies: Vec<DependencySpec>,
}

impl CatalogEntry {
    pub fn validate(&self) -> Result<(), CatalogError> {
        validate_identifier(&self.id, "目录条目唯一标识")?;
        validate_non_empty_text(&self.title, "条目标题", MAX_TITLE_LEN)?;
        validate_non_empty_text(&self.author, "条目作者", MAX_TITLE_LEN)?;
        validate_non_empty_text(&self.category, "条目主分类", MAX_ID_LEN)?;
        if let Some(sub) = &self.sub_category {
            validate_non_empty_text(sub, "条目子分类", MAX_ID_LEN)?;
        }
        if self.tags.len() > MAX_TAG_COUNT {
            return Err(CatalogError::TooManyTags {
                entry_id: self.id.clone(),
                count: self.tags.len(),
                limit: MAX_TAG_COUNT,
            });
        }
        for tag in &self.tags {
            validate_non_empty_text(tag, "标签", 48)?;
        }
        if self.schema_version == 0 || self.schema_version > CURRENT_CATALOG_SCHEMA {
            return Err(CatalogError::UnsupportedSchemaVersion {
                entry_id: self.id.clone(),
                found: self.schema_version,
                supported_max: CURRENT_CATALOG_SCHEMA,
            });
        }
        if self.updated_at_epoch_sec < self.created_at_epoch_sec {
            return Err(CatalogError::InvalidTimestampOrder {
                entry_id: self.id.clone(),
                created_at: self.created_at_epoch_sec,
                updated_at: self.updated_at_epoch_sec,
            });
        }
        match (self.kind, &self.payload) {
            (CatalogItemKind::ProjectTemplate, CatalogEntryPayload::ProjectTemplate(desc)) => {
                desc.validate()?;
            }
            (
                CatalogItemKind::TrackPreset
                | CatalogItemKind::FxChainPreset
                | CatalogItemKind::BusTemplate
                | CatalogItemKind::InstrumentRackPreset,
                CatalogEntryPayload::TrackPreset(desc),
            ) => {
                if let Some(parent_id) = &desc.parent_preset_id {
                    if parent_id == &self.id {
                        return Err(CatalogError::CyclicPresetDependency {
                            path: vec![self.id.clone(), self.id.clone()],
                        });
                    }
                }
                desc.validate()?;
            }
            _ => {
                return Err(CatalogError::PayloadKindMismatch {
                    entry_id: self.id.clone(),
                    kind: self.kind,
                });
            }
        }
        let mut dep_ids = BTreeSet::new();
        for dep in &self.dependencies {
            dep.validate()?;
            if !dep_ids.insert(dep.dep_id.clone()) {
                return Err(CatalogError::DuplicateDependencyId {
                    entry_id: self.id.clone(),
                    dep_id: dep.dep_id.clone(),
                });
            }
            if let DependencyTarget::TrackPresetRef { preset_id, .. } = &dep.target {
                if preset_id == &self.id {
                    return Err(CatalogError::CyclicPresetDependency {
                        path: vec![self.id.clone(), self.id.clone()],
                    });
                }
            }
        }
        Ok(())
    }

    pub fn referenced_preset_ids(&self) -> BTreeSet<String> {
        let mut refs = BTreeSet::new();
        match &self.payload {
            CatalogEntryPayload::ProjectTemplate(desc) => {
                for bp in &desc.track_blueprints {
                    if let Some(ref_id) = &bp.preset_ref_id {
                        refs.insert(ref_id.clone());
                    }
                }
            }
            CatalogEntryPayload::TrackPreset(desc) => {
                if let Some(parent_id) = &desc.parent_preset_id {
                    refs.insert(parent_id.clone());
                }
            }
        }
        for dep in &self.dependencies {
            if let DependencyTarget::TrackPresetRef { preset_id, .. } = &dep.target {
                refs.insert(preset_id.clone());
            }
        }
        refs
    }

    pub fn referenced_plugin_uids(&self) -> BTreeSet<String> {
        let mut uids = BTreeSet::new();
        if let CatalogEntryPayload::TrackPreset(desc) = &self.payload {
            for uid in &desc.insert_plugin_uids {
                uids.insert(uid.clone());
            }
        }
        for dep in &self.dependencies {
            if let DependencyTarget::Plugin { uid, .. } = &dep.target {
                uids.insert(uid.clone());
            }
        }
        uids
    }

    pub fn referenced_sample_pack_ids(&self) -> BTreeSet<String> {
        let mut packs = BTreeSet::new();
        for dep in &self.dependencies {
            if let DependencyTarget::SamplePack { pack_id, .. } = &dep.target {
                packs.insert(pack_id.clone());
            }
        }
        packs
    }

    pub fn content_fingerprint_fnv64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_str(&mut h, &self.id);
        fnv_u8(&mut h, self.kind.code());
        fnv_u8(&mut h, self.tier.precedence_rank());
        fnv_u8(&mut h, self.status.code());
        fnv_str(&mut h, &self.title);
        fnv_str(&mut h, &self.author);
        fnv_str(&mut h, &self.category);
        if let Some(sub) = &self.sub_category {
            fnv_u8(&mut h, 1);
            fnv_str(&mut h, sub);
        } else {
            fnv_u8(&mut h, 0);
        }
        fnv_u64(&mut h, self.tags.len() as u64);
        for tag in &self.tags {
            fnv_str(&mut h, tag);
        }
        fnv_u16(&mut h, self.version.major);
        fnv_u16(&mut h, self.version.minor);
        fnv_u16(&mut h, self.version.patch);
        fnv_u16(&mut h, self.schema_version);
        fnv_u64(&mut h, self.created_at_epoch_sec);
        fnv_u64(&mut h, self.updated_at_epoch_sec);
        fnv_u32(&mut h, self.estimated_load_ms);
        fnv_u32(&mut h, self.estimated_ram_mb);
        match &self.payload {
            CatalogEntryPayload::ProjectTemplate(desc) => {
                fnv_u8(&mut h, 1);
                fnv_u32(&mut h, desc.default_bpm_milli);
                fnv_u8(&mut h, desc.time_sig_num);
                fnv_u8(&mut h, desc.time_sig_den);
                fnv_u32(&mut h, desc.target_sample_rate_hz);
                fnv_u16(&mut h, desc.master_layout.channel_count());
                fnv_u64(&mut h, desc.track_blueprints.len() as u64);
                for bp in &desc.track_blueprints {
                    fnv_str(&mut h, &bp.slot_name);
                    fnv_u8(&mut h, bp.track_kind.code());
                    fnv_u16(&mut h, bp.channel_layout.channel_count());
                    if let Some(pr) = &bp.preset_ref_id {
                        fnv_u8(&mut h, 1);
                        fnv_str(&mut h, pr);
                    } else {
                        fnv_u8(&mut h, 0);
                    }
                }
                fnv_u64(&mut h, desc.bus_routing_edges.len() as u64);
                for (src, dsts) in &desc.bus_routing_edges {
                    fnv_str(&mut h, src);
                    fnv_u64(&mut h, dsts.len() as u64);
                    for dst in dsts {
                        fnv_str(&mut h, dst);
                    }
                }
            }
            CatalogEntryPayload::TrackPreset(desc) => {
                fnv_u8(&mut h, 2);
                fnv_u8(&mut h, desc.track_kind.code());
                fnv_u16(&mut h, desc.channel_layout.channel_count());
                fnv_u64(&mut h, desc.insert_plugin_uids.len() as u64);
                for uid in &desc.insert_plugin_uids {
                    fnv_str(&mut h, uid);
                }
                fnv_u64(&mut h, desc.send_bus_names.len() as u64);
                for bus in &desc.send_bus_names {
                    fnv_str(&mut h, bus);
                }
                if let Some(p) = &desc.parent_preset_id {
                    fnv_u8(&mut h, 1);
                    fnv_str(&mut h, p);
                } else {
                    fnv_u8(&mut h, 0);
                }
                fnv_u32(&mut h, desc.default_gain_centi_db as u32);
                fnv_u16(&mut h, desc.default_pan_permille as u16);
                fnv_u8(&mut h, u8::from(desc.freeze_compatible));
            }
        }
        fnv_u64(&mut h, self.dependencies.len() as u64);
        for dep in &self.dependencies {
            fnv_str(&mut h, &dep.dep_id);
            match &dep.target {
                DependencyTarget::Plugin {
                    uid,
                    format,
                    version_req,
                    min_channels,
                    ..
                } => {
                    fnv_u8(&mut h, 1);
                    fnv_str(&mut h, uid);
                    fnv_u8(&mut h, format.code());
                    fnv_semver_req(&mut h, version_req);
                    fnv_u16(&mut h, *min_channels);
                }
                DependencyTarget::SamplePack {
                    pack_id,
                    version_req,
                    min_size_bytes,
                    checksum_hex,
                    ..
                } => {
                    fnv_u8(&mut h, 2);
                    fnv_str(&mut h, pack_id);
                    fnv_semver_req(&mut h, version_req);
                    fnv_u64(&mut h, *min_size_bytes);
                    if let Some(hex) = checksum_hex {
                        fnv_str(&mut h, hex);
                    }
                }
                DependencyTarget::ImpulseResponse {
                    asset_id,
                    relative_path,
                    checksum_hex,
                } => {
                    fnv_u8(&mut h, 3);
                    fnv_str(&mut h, asset_id);
                    fnv_str(&mut h, relative_path);
                    fnv_str(&mut h, checksum_hex);
                }
                DependencyTarget::TrackPresetRef {
                    preset_id,
                    version_req,
                } => {
                    fnv_u8(&mut h, 4);
                    fnv_str(&mut h, preset_id);
                    fnv_semver_req(&mut h, version_req);
                }
                DependencyTarget::EngineFeature {
                    feature_key,
                    min_engine_version,
                } => {
                    fnv_u8(&mut h, 5);
                    fnv_str(&mut h, feature_key);
                    fnv_semver(&mut h, *min_engine_version);
                }
                DependencyTarget::AudioSpec {
                    min_sample_rate_hz,
                    max_sample_rate_hz,
                    min_output_channels,
                } => {
                    fnv_u8(&mut h, 6);
                    fnv_u32(&mut h, *min_sample_rate_hz);
                    fnv_u32(&mut h, *max_sample_rate_hz);
                    fnv_u16(&mut h, *min_output_channels);
                }
            }
        }
        h
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginInventoryEntry {
    pub uid: String,
    pub format: PluginFormat,
    pub version: SemVer,
    pub max_channels: u16,
    pub quarantined: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SamplePackInventoryEntry {
    pub pack_id: String,
    pub version: SemVer,
    pub installed_size_bytes: u64,
    pub checksum_hex: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InstalledEnvironment {
    pub engine_version: SemVer,
    pub sample_rate_hz: u32,
    pub output_channels: u16,
    pub enabled_features: BTreeSet<String>,
    pub plugins: BTreeMap<String, PluginInventoryEntry>,
    pub sample_packs: BTreeMap<String, SamplePackInventoryEntry>,
    pub impulse_responses: BTreeMap<String, String>,
    pub built_in_substitutes: BTreeSet<String>,
}

impl InstalledEnvironment {
    pub fn new(engine_version: SemVer, sample_rate_hz: u32, output_channels: u16) -> Self {
        Self {
            engine_version,
            sample_rate_hz,
            output_channels,
            enabled_features: BTreeSet::new(),
            plugins: BTreeMap::new(),
            sample_packs: BTreeMap::new(),
            impulse_responses: BTreeMap::new(),
            built_in_substitutes: BTreeSet::new(),
        }
    }

    pub fn validate(&self) -> Result<(), CatalogError> {
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 768000 {
            return Err(CatalogError::InvalidEnvironmentSpec {
                reason: format!(
                    "宿主环境采样率 {} Hz 超出有效范围 8000..=768000",
                    self.sample_rate_hz
                ),
            });
        }
        if self.output_channels == 0 || self.output_channels > 128 {
            return Err(CatalogError::InvalidEnvironmentSpec {
                reason: format!(
                    "宿主环境输出声道数 {} 必须在 1..=128 之间",
                    self.output_channels
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ConflictPolicy {
    RejectDuplicate,
    AllowHigherTierOverride,
    OverwriteExisting,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CatalogSortKey {
    Relevance,
    UsageCountDesc,
    UpdatedAtDesc,
    TitleAsc,
    EstimatedLoadAsc,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CatalogQuery {
    pub keyword: Option<String>,
    pub kinds: BTreeSet<CatalogItemKind>,
    pub tiers: BTreeSet<CatalogTier>,
    pub statuses: BTreeSet<CatalogStatus>,
    pub category: Option<String>,
    pub required_tags: BTreeSet<String>,
    pub track_kind: Option<TrackKind>,
    pub min_channels: Option<u16>,
    pub favorites_only: bool,
    pub plugin_uid_filter: Option<String>,
    pub sort_by: CatalogSortKey,
    pub offset: usize,
    pub limit: usize,
}

impl CatalogQuery {
    pub fn all() -> Self {
        let mut statuses = BTreeSet::new();
        statuses.insert(CatalogStatus::Active);
        Self {
            keyword: None,
            kinds: BTreeSet::new(),
            tiers: BTreeSet::new(),
            statuses,
            category: None,
            required_tags: BTreeSet::new(),
            track_kind: None,
            min_channels: None,
            favorites_only: false,
            plugin_uid_filter: None,
            sort_by: CatalogSortKey::Relevance,
            offset: 0,
            limit: 50,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CatalogSearchHit {
    pub entry_id: String,
    pub title: String,
    pub kind: CatalogItemKind,
    pub tier: CatalogTier,
    pub status: CatalogStatus,
    pub version: SemVer,
    pub relevance_score: u32,
    pub verdict: Option<ValidationVerdict>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FacetCounts {
    pub by_kind: BTreeMap<CatalogItemKind, usize>,
    pub by_tier: BTreeMap<CatalogTier, usize>,
    pub by_category: BTreeMap<String, usize>,
    pub by_tag: BTreeMap<String, usize>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CatalogQueryResult {
    pub total_matched: usize,
    pub hits: Vec<CatalogSearchHit>,
    pub facets: FacetCounts,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ValidationVerdict {
    Ready,
    ReadyWithWarnings,
    DegradedFallback,
    Blocked,
}

impl ValidationVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ready => "完全就绪",
            Self::ReadyWithWarnings => "就绪含提示",
            Self::DegradedFallback => "可降级加载",
            Self::Blocked => "依赖阻塞",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IssueSeverity {
    Info,
    Warning,
    Degraded,
    Blocking,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IssueCode {
    MissingPlugin,
    PluginQuarantined,
    PluginFormatMismatch,
    PluginVersionIncompatible,
    PluginChannelInsufficient,
    MissingSamplePack,
    SamplePackVersionIncompatible,
    SamplePackSizeInsufficient,
    SamplePackChecksumMismatch,
    MissingImpulseResponse,
    ImpulseResponseChecksumMismatch,
    MissingPresetReference,
    PresetReferenceVersionIncompatible,
    PresetReferenceDeprecated,
    PresetReferenceQuarantined,
    CyclicPresetDependency,
    DependencyDepthExceeded,
    VersionRangeConflict,
    MissingEngineFeature,
    EngineVersionTooOld,
    SampleRateOutOfRange,
    OutputChannelsInsufficient,
    FallbackSubstituteMissing,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DependencyIssue {
    pub code: IssueCode,
    pub severity: IssueSeverity,
    pub source_entry_id: String,
    pub dep_id: String,
    pub message_zh: String,
    pub suggested_fallback: Option<FallbackBehavior>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DependencyValidationReport {
    pub root_entry_id: String,
    pub verdict: ValidationVerdict,
    pub readiness_score_bps: u16,
    pub resolved_preset_order: Vec<String>,
    pub direct_dependency_count: usize,
    pub transitive_dependency_count: usize,
    pub blocking_count: usize,
    pub degraded_count: usize,
    pub warning_count: usize,
    pub issues: Vec<DependencyIssue>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CatalogEnvironmentAudit {
    pub total_entries: usize,
    pub ready_count: usize,
    pub warning_count: usize,
    pub degraded_count: usize,
    pub blocked_count: usize,
    pub missing_plugins: BTreeMap<String, BTreeSet<String>>,
    pub missing_sample_packs: BTreeMap<String, BTreeSet<String>>,
    pub reports: BTreeMap<String, DependencyValidationReport>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginChangeImpact {
    pub plugin_uid: String,
    pub impacted_entry_ids: BTreeSet<String>,
    pub newly_blocked_entries: BTreeSet<String>,
    pub newly_degraded_entries: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ManifestEntryDigest {
    pub id: String,
    pub kind: CatalogItemKind,
    pub tier: CatalogTier,
    pub status: CatalogStatus,
    pub version: SemVer,
    pub content_hash_fnv64: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CatalogManifest {
    pub schema_version: u16,
    pub generated_at_epoch_sec: u64,
    pub entry_digests: BTreeMap<String, ManifestEntryDigest>,
    pub manifest_checksum_fnv64: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CatalogManifestDiff {
    pub added_ids: BTreeSet<String>,
    pub removed_ids: BTreeSet<String>,
    pub version_changed_ids: BTreeMap<String, (SemVer, SemVer)>,
    pub content_modified_ids: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CatalogError {
    EmptyOrInvalidIdentifier {
        field: &'static str,
        value: String,
    },
    EmptyOrOversizedText {
        field: &'static str,
        max_len: usize,
    },
    TooManyTags {
        entry_id: String,
        count: usize,
        limit: usize,
    },
    UnsupportedSchemaVersion {
        entry_id: String,
        found: u16,
        supported_max: u16,
    },
    InvalidTimestampOrder {
        entry_id: String,
        created_at: u64,
        updated_at: u64,
    },
    InvalidVersionRange {
        min_ver: SemVer,
        max_ver: SemVer,
    },
    InvalidChannelLayout {
        detail: String,
    },
    InvalidDependencySpec {
        dep_id: String,
        reason: String,
    },
    InvalidTemplateSpec {
        reason: String,
    },
    InvalidPresetSpec {
        reason: String,
    },
    InvalidEnvironmentSpec {
        reason: String,
    },
    PayloadKindMismatch {
        entry_id: String,
        kind: CatalogItemKind,
    },
    DuplicateDependencyId {
        entry_id: String,
        dep_id: String,
    },
    DuplicateEntryId {
        entry_id: String,
        existing_tier: CatalogTier,
        incoming_tier: CatalogTier,
    },
    EntryNotFound {
        entry_id: String,
    },
    EntryHasActiveDependents {
        entry_id: String,
        dependents: Vec<String>,
    },
    CyclicPresetDependency {
        path: Vec<String>,
    },
    BusRoutingCycle {
        path: Vec<String>,
    },
    IndexInconsistency {
        detail: String,
    },
    ManifestIntegrityMismatch {
        recorded_checksum: u64,
        computed_checksum: u64,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyOrInvalidIdentifier { field, value } => {
                write!(
                    f,
                    "{}无效（\"{}\"）：不能为空、超长或包含非法字符",
                    field, value
                )
            }
            Self::EmptyOrOversizedText { field, max_len } => {
                write!(f, "{}不能为空且字节长度不得超过 {}", field, max_len)
            }
            Self::TooManyTags {
                entry_id,
                count,
                limit,
            } => {
                write!(
                    f,
                    "目录条目 {} 的标签数量为 {}，超出上限 {}",
                    entry_id, count, limit
                )
            }
            Self::UnsupportedSchemaVersion {
                entry_id,
                found,
                supported_max,
            } => {
                write!(
                    f,
                    "目录条目 {} 的规范版本 v{} 不受支持，允许范围为 v1..=v{}",
                    entry_id, found, supported_max
                )
            }
            Self::InvalidTimestampOrder {
                entry_id,
                created_at,
                updated_at,
            } => {
                write!(
                    f,
                    "目录条目 {} 的更新时间 {} 早于创建时间 {}",
                    entry_id, updated_at, created_at
                )
            }
            Self::InvalidVersionRange { min_ver, max_ver } => {
                write!(
                    f,
                    "语义版本区间无效：上限 {} 必须严格大于下限 {}",
                    max_ver, min_ver
                )
            }
            Self::InvalidChannelLayout { detail } => {
                write!(f, "声道布局配置无效：{}", detail)
            }
            Self::InvalidDependencySpec { dep_id, reason } => {
                write!(f, "依赖项 {} 规范无效：{}", dep_id, reason)
            }
            Self::InvalidTemplateSpec { reason } => {
                write!(f, "工程模板定义无效：{}", reason)
            }
            Self::InvalidPresetSpec { reason } => {
                write!(f, "轨道预设定义无效：{}", reason)
            }
            Self::InvalidEnvironmentSpec { reason } => {
                write!(f, "宿主环境配置无效：{}", reason)
            }
            Self::PayloadKindMismatch { entry_id, kind } => {
                write!(
                    f,
                    "目录条目 {} 的载荷类型与条目类别（{}）不匹配",
                    entry_id,
                    kind.label_zh()
                )
            }
            Self::DuplicateDependencyId { entry_id, dep_id } => {
                write!(f, "目录条目 {} 存在重复的依赖标识 {}", entry_id, dep_id)
            }
            Self::DuplicateEntryId {
                entry_id,
                existing_tier,
                incoming_tier,
            } => {
                write!(
                    f,
                    "目录条目 {} 已存在于{}层级，拒绝被{}层级覆盖",
                    entry_id,
                    existing_tier.label_zh(),
                    incoming_tier.label_zh()
                )
            }
            Self::EntryNotFound { entry_id } => {
                write!(f, "未找到指定的目录条目：{}", entry_id)
            }
            Self::EntryHasActiveDependents {
                entry_id,
                dependents,
            } => {
                write!(
                    f,
                    "无法移除目录条目 {}，仍有 {} 个上游条目依赖它：{}",
                    entry_id,
                    dependents.len(),
                    dependents.join("、")
                )
            }
            Self::CyclicPresetDependency { path } => {
                write!(f, "检测到轨道预设循环依赖链路：{}", path.join(" -> "))
            }
            Self::BusRoutingCycle { path } => {
                write!(f, "检测到工程模板总线路由环路：{}", path.join(" -> "))
            }
            Self::IndexInconsistency { detail } => {
                write!(f, "目录倒排索引一致性校验失败：{}", detail)
            }
            Self::ManifestIntegrityMismatch {
                recorded_checksum,
                computed_checksum,
            } => {
                write!(
                    f,
                    "目录清单完整性校验失败：记录校验和 0x{:016x} 与计算值 0x{:016x} 不一致",
                    recorded_checksum, computed_checksum
                )
            }
        }
    }
}

impl std::error::Error for CatalogError {}

#[derive(Clone, Debug, Default)]
pub struct CatalogIndex {
    entries: BTreeMap<String, CatalogEntry>,
    by_kind: BTreeMap<CatalogItemKind, BTreeSet<String>>,
    by_tier: BTreeMap<CatalogTier, BTreeSet<String>>,
    by_category: BTreeMap<String, BTreeSet<String>>,
    by_tag: BTreeMap<String, BTreeSet<String>>,
    by_plugin_uid: BTreeMap<String, BTreeSet<String>>,
    by_sample_pack: BTreeMap<String, BTreeSet<String>>,
    reverse_preset_refs: BTreeMap<String, BTreeSet<String>>,
}

impl CatalogIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, entry_id: &str) -> Option<&CatalogEntry> {
        self.entries.get(entry_id)
    }

    pub fn register_entry(
        &mut self,
        entry: CatalogEntry,
        policy: ConflictPolicy,
    ) -> Result<(), CatalogError> {
        entry.validate()?;
        if let Some(existing) = self.entries.get(&entry.id) {
            match policy {
                ConflictPolicy::RejectDuplicate => {
                    return Err(CatalogError::DuplicateEntryId {
                        entry_id: entry.id,
                        existing_tier: existing.tier,
                        incoming_tier: entry.tier,
                    });
                }
                ConflictPolicy::AllowHigherTierOverride => {
                    if entry.tier.precedence_rank() <= existing.tier.precedence_rank() {
                        return Err(CatalogError::DuplicateEntryId {
                            entry_id: entry.id,
                            existing_tier: existing.tier,
                            incoming_tier: entry.tier,
                        });
                    }
                }
                ConflictPolicy::OverwriteExisting => {}
            }
            let old = self.entries.remove(&entry.id);
            if let Some(old_entry) = old {
                self.deindex_entry(&old_entry);
            }
        }
        self.index_entry(&entry);
        self.entries.insert(entry.id.clone(), entry);
        Ok(())
    }

    pub fn remove_entry(
        &mut self,
        entry_id: &str,
        force: bool,
    ) -> Result<CatalogEntry, CatalogError> {
        if !self.entries.contains_key(entry_id) {
            return Err(CatalogError::EntryNotFound {
                entry_id: entry_id.to_string(),
            });
        }
        if !force {
            if let Some(dependents) = self.reverse_preset_refs.get(entry_id) {
                if !dependents.is_empty() {
                    return Err(CatalogError::EntryHasActiveDependents {
                        entry_id: entry_id.to_string(),
                        dependents: dependents.iter().cloned().collect(),
                    });
                }
            }
        }
        match self.entries.remove(entry_id) {
            Some(removed) => {
                self.deindex_entry(&removed);
                Ok(removed)
            }
            None => Err(CatalogError::EntryNotFound {
                entry_id: entry_id.to_string(),
            }),
        }
    }

    pub fn set_status(
        &mut self,
        entry_id: &str,
        status: CatalogStatus,
        now_epoch_sec: u64,
    ) -> Result<(), CatalogError> {
        let entry = self
            .entries
            .get_mut(entry_id)
            .ok_or_else(|| CatalogError::EntryNotFound {
                entry_id: entry_id.to_string(),
            })?;
        if now_epoch_sec < entry.created_at_epoch_sec {
            return Err(CatalogError::InvalidTimestampOrder {
                entry_id: entry_id.to_string(),
                created_at: entry.created_at_epoch_sec,
                updated_at: now_epoch_sec,
            });
        }
        entry.status = status;
        entry.updated_at_epoch_sec = now_epoch_sec;
        Ok(())
    }

    pub fn set_favorite(&mut self, entry_id: &str, favorite: bool) -> Result<(), CatalogError> {
        let entry = self
            .entries
            .get_mut(entry_id)
            .ok_or_else(|| CatalogError::EntryNotFound {
                entry_id: entry_id.to_string(),
            })?;
        entry.favorite = favorite;
        Ok(())
    }

    pub fn record_usage(
        &mut self,
        entry_id: &str,
        used_at_epoch_sec: u64,
    ) -> Result<(), CatalogError> {
        let entry = self
            .entries
            .get_mut(entry_id)
            .ok_or_else(|| CatalogError::EntryNotFound {
                entry_id: entry_id.to_string(),
            })?;
        entry.usage_count = entry.usage_count.saturating_add(1);
        entry.last_used_epoch_sec = Some(used_at_epoch_sec);
        Ok(())
    }

    pub fn entries_using_plugin(&self, plugin_uid: &str) -> BTreeSet<String> {
        self.by_plugin_uid
            .get(plugin_uid)
            .cloned()
            .map_or_else(BTreeSet::new, |v| v)
    }

    pub fn entries_using_sample_pack(&self, pack_id: &str) -> BTreeSet<String> {
        self.by_sample_pack
            .get(pack_id)
            .cloned()
            .map_or_else(BTreeSet::new, |v| v)
    }

    pub fn direct_dependents_of(&self, preset_id: &str) -> BTreeSet<String> {
        self.reverse_preset_refs
            .get(preset_id)
            .cloned()
            .map_or_else(BTreeSet::new, |v| v)
    }

    pub fn find_orphan_presets(&self) -> BTreeSet<String> {
        let mut orphans = BTreeSet::new();
        for (id, entry) in &self.entries {
            if entry.kind == CatalogItemKind::ProjectTemplate {
                continue;
            }
            let has_refs = self
                .reverse_preset_refs
                .get(id)
                .map_or(false, |s| !s.is_empty());
            if !has_refs {
                orphans.insert(id.clone());
            }
        }
        orphans
    }

    pub fn query(
        &self,
        query: &CatalogQuery,
        env: Option<&InstalledEnvironment>,
        compatible_only: bool,
    ) -> Result<CatalogQueryResult, CatalogError> {
        if let Some(e) = env {
            e.validate()?;
        }
        let mut candidates: Option<BTreeSet<String>> = None;

        if !query.kinds.is_empty() {
            let mut union_set = BTreeSet::new();
            for k in &query.kinds {
                if let Some(ids) = self.by_kind.get(k) {
                    for id in ids {
                        union_set.insert(id.clone());
                    }
                }
            }
            candidates = Some(intersect_opt(candidates, union_set));
        }

        if !query.tiers.is_empty() {
            let mut union_set = BTreeSet::new();
            for t in &query.tiers {
                if let Some(ids) = self.by_tier.get(t) {
                    for id in ids {
                        union_set.insert(id.clone());
                    }
                }
            }
            candidates = Some(intersect_opt(candidates, union_set));
        }

        if let Some(cat) = &query.category {
            let set = self
                .by_category
                .get(cat)
                .cloned()
                .map_or_else(BTreeSet::new, |v| v);
            candidates = Some(intersect_opt(candidates, set));
        }

        for tag in &query.required_tags {
            let set = self
                .by_tag
                .get(tag)
                .cloned()
                .map_or_else(BTreeSet::new, |v| v);
            candidates = Some(intersect_opt(candidates, set));
        }

        if let Some(uid) = &query.plugin_uid_filter {
            let set = self
                .by_plugin_uid
                .get(uid)
                .cloned()
                .map_or_else(BTreeSet::new, |v| v);
            candidates = Some(intersect_opt(candidates, set));
        }

        let candidate_ids: Vec<String> = match candidates {
            Some(set) => set.into_iter().collect(),
            None => self.entries.keys().cloned().collect(),
        };

        let kw_lower = query
            .keyword
            .as_ref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());

        let mut scored_hits: Vec<(CatalogSearchHit, u64, u64, u32)> = Vec::new();
        let mut facets = FacetCounts {
            by_kind: BTreeMap::new(),
            by_tier: BTreeMap::new(),
            by_category: BTreeMap::new(),
            by_tag: BTreeMap::new(),
        };

        for id in candidate_ids {
            let entry = match self.entries.get(&id) {
                Some(e) => e,
                None => continue,
            };
            if !query.statuses.is_empty() && !query.statuses.contains(&entry.status) {
                continue;
            }
            if query.favorites_only && !entry.favorite {
                continue;
            }
            if let Some(req_tk) = query.track_kind {
                let matches_tk = match &entry.payload {
                    CatalogEntryPayload::TrackPreset(desc) => desc.track_kind == req_tk,
                    CatalogEntryPayload::ProjectTemplate(desc) => desc
                        .track_blueprints
                        .iter()
                        .any(|bp| bp.track_kind == req_tk),
                };
                if !matches_tk {
                    continue;
                }
            }
            if let Some(min_ch) = query.min_channels {
                let ch = match &entry.payload {
                    CatalogEntryPayload::TrackPreset(desc) => desc.channel_layout.channel_count(),
                    CatalogEntryPayload::ProjectTemplate(desc) => {
                        desc.master_layout.channel_count()
                    }
                };
                if ch < min_ch {
                    continue;
                }
            }
            let relevance = match &kw_lower {
                Some(kw) => {
                    let score = compute_keyword_score(entry, kw);
                    if score == 0 {
                        continue;
                    }
                    score
                }
                None => 100,
            };

            let verdict = match env {
                Some(e) => {
                    let rep = self.validate_entry_dependencies(&entry.id, e)?;
                    if compatible_only && rep.verdict == ValidationVerdict::Blocked {
                        continue;
                    }
                    Some(rep.verdict)
                }
                None => None,
            };

            *facets.by_kind.entry(entry.kind).or_insert(0) += 1;
            *facets.by_tier.entry(entry.tier).or_insert(0) += 1;
            *facets
                .by_category
                .entry(entry.category.clone())
                .or_insert(0) += 1;
            for tag in &entry.tags {
                *facets.by_tag.entry(tag.clone()).or_insert(0) += 1;
            }

            let bonus =
                u32::from(entry.favorite) * 15 + u32::from(entry.tier.precedence_rank()) * 2;
            let hit = CatalogSearchHit {
                entry_id: entry.id.clone(),
                title: entry.title.clone(),
                kind: entry.kind,
                tier: entry.tier,
                status: entry.status,
                version: entry.version,
                relevance_score: relevance.saturating_add(bonus),
                verdict,
            };
            scored_hits.push((
                hit,
                entry.usage_count,
                entry.updated_at_epoch_sec,
                entry.estimated_load_ms,
            ));
        }

        scored_hits.sort_by(|a, b| match query.sort_by {
            CatalogSortKey::Relevance => {
                b.0.relevance_score
                    .cmp(&a.0.relevance_score)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.0.entry_id.cmp(&b.0.entry_id))
            }
            CatalogSortKey::UsageCountDesc => {
                b.1.cmp(&a.1)
                    .then_with(|| b.2.cmp(&a.2))
                    .then_with(|| a.0.entry_id.cmp(&b.0.entry_id))
            }
            CatalogSortKey::UpdatedAtDesc => {
                b.2.cmp(&a.2).then_with(|| a.0.entry_id.cmp(&b.0.entry_id))
            }
            CatalogSortKey::TitleAsc => {
                a.0.title
                    .cmp(&b.0.title)
                    .then_with(|| a.0.entry_id.cmp(&b.0.entry_id))
            }
            CatalogSortKey::EstimatedLoadAsc => {
                a.3.cmp(&b.3).then_with(|| a.0.entry_id.cmp(&b.0.entry_id))
            }
        });

        let total_matched = scored_hits.len();
        let start = if query.offset >= total_matched {
            total_matched
        } else {
            query.offset
        };
        let end = if query.limit == 0 {
            start
        } else {
            let cap = start.saturating_add(query.limit);
            if cap > total_matched {
                total_matched
            } else {
                cap
            }
        };
        let hits = scored_hits[start..end]
            .iter()
            .map(|(h, _, _, _)| h.clone())
            .collect();

        Ok(CatalogQueryResult {
            total_matched,
            hits,
            facets,
        })
    }

    pub fn validate_entry_dependencies(
        &self,
        entry_id: &str,
        env: &InstalledEnvironment,
    ) -> Result<DependencyValidationReport, CatalogError> {
        env.validate()?;
        let root = self
            .entries
            .get(entry_id)
            .ok_or_else(|| CatalogError::EntryNotFound {
                entry_id: entry_id.to_string(),
            })?;

        let mut issues: Vec<DependencyIssue> = Vec::new();
        let mut resolved_order: Vec<String> = Vec::new();
        let mut visiting: Vec<String> = Vec::new();
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut collected_deps: Vec<(String, DependencySpec)> = Vec::new();

        self.collect_transitive_deps(
            root.id.as_str(),
            0,
            &mut visiting,
            &mut visited,
            &mut resolved_order,
            &mut collected_deps,
            &mut issues,
        );

        let direct_dependency_count = root.dependencies.len();
        let transitive_dependency_count = collected_deps.len();

        let mut plugin_bounds: BTreeMap<String, (SemVerReq, String)> = BTreeMap::new();
        let mut pack_bounds: BTreeMap<String, (SemVerReq, String)> = BTreeMap::new();

        for (src_id, dep) in &collected_deps {
            match &dep.target {
                DependencyTarget::Plugin {
                    uid, version_req, ..
                } => {
                    if let Some((prev_req, prev_src)) = plugin_bounds.get(uid).cloned() {
                        match prev_req.intersect(version_req) {
                            Some(narrowed) => {
                                plugin_bounds.insert(uid.clone(), (narrowed, prev_src));
                            }
                            None => {
                                issues.push(DependencyIssue {
                                    code: IssueCode::VersionRangeConflict,
                                    severity: IssueSeverity::Blocking,
                                    source_entry_id: src_id.clone(),
                                    dep_id: dep.dep_id.clone(),
                                    message_zh: format!(
                                        "插件 {} 存在冲突的版本要求：{} 需要 {}，而 {} 需要 {}",
                                        uid, prev_src, prev_req, src_id, version_req
                                    ),
                                    suggested_fallback: Some(FallbackBehavior::BlockLoad),
                                });
                            }
                        }
                    } else {
                        plugin_bounds.insert(uid.clone(), (*version_req, src_id.clone()));
                    }
                }
                DependencyTarget::SamplePack {
                    pack_id,
                    version_req,
                    ..
                } => {
                    if let Some((prev_req, prev_src)) = pack_bounds.get(pack_id).cloned() {
                        match prev_req.intersect(version_req) {
                            Some(narrowed) => {
                                pack_bounds.insert(pack_id.clone(), (narrowed, prev_src));
                            }
                            None => {
                                issues.push(DependencyIssue {
                                    code: IssueCode::VersionRangeConflict,
                                    severity: IssueSeverity::Blocking,
                                    source_entry_id: src_id.clone(),
                                    dep_id: dep.dep_id.clone(),
                                    message_zh: format!(
                                        "采样包 {} 存在冲突的版本要求：{} 需要 {}，而 {} 需要 {}",
                                        pack_id, prev_src, prev_req, src_id, version_req
                                    ),
                                    suggested_fallback: Some(FallbackBehavior::BlockLoad),
                                });
                            }
                        }
                    } else {
                        pack_bounds.insert(pack_id.clone(), (*version_req, src_id.clone()));
                    }
                }
                _ => {}
            }

            evaluate_dependency_against_env(src_id, dep, env, &mut issues);
        }

        let mut blocking_count = 0usize;
        let mut degraded_count = 0usize;
        let mut warning_count = 0usize;
        for issue in &issues {
            match issue.severity {
                IssueSeverity::Blocking => blocking_count += 1,
                IssueSeverity::Degraded => degraded_count += 1,
                IssueSeverity::Warning => warning_count += 1,
                IssueSeverity::Info => {}
            }
        }

        let verdict = if blocking_count > 0 {
            ValidationVerdict::Blocked
        } else if degraded_count > 0 {
            ValidationVerdict::DegradedFallback
        } else if warning_count > 0 {
            ValidationVerdict::ReadyWithWarnings
        } else {
            ValidationVerdict::Ready
        };

        let penalty = (blocking_count as u32)
            .saturating_mul(3500)
            .saturating_add((degraded_count as u32).saturating_mul(1200))
            .saturating_add((warning_count as u32).saturating_mul(300));
        let readiness_score_bps = if penalty >= 10_000 {
            0
        } else {
            (10_000 - penalty) as u16
        };

        Ok(DependencyValidationReport {
            root_entry_id: root.id.clone(),
            verdict,
            readiness_score_bps,
            resolved_preset_order: resolved_order,
            direct_dependency_count,
            transitive_dependency_count,
            blocking_count,
            degraded_count,
            warning_count,
            issues,
        })
    }

    pub fn audit_against_environment(
        &self,
        env: &InstalledEnvironment,
    ) -> Result<CatalogEnvironmentAudit, CatalogError> {
        env.validate()?;
        let mut ready_count = 0usize;
        let mut warning_count = 0usize;
        let mut degraded_count = 0usize;
        let mut blocked_count = 0usize;
        let mut missing_plugins: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut missing_sample_packs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut reports = BTreeMap::new();

        for id in self.entries.keys() {
            let report = self.validate_entry_dependencies(id, env)?;
            match report.verdict {
                ValidationVerdict::Ready => ready_count += 1,
                ValidationVerdict::ReadyWithWarnings => warning_count += 1,
                ValidationVerdict::DegradedFallback => degraded_count += 1,
                ValidationVerdict::Blocked => blocked_count += 1,
            }
            for issue in &report.issues {
                if issue.code == IssueCode::MissingPlugin {
                    if let Some(entry) = self.entries.get(&issue.source_entry_id) {
                        for dep in &entry.dependencies {
                            if dep.dep_id == issue.dep_id {
                                if let DependencyTarget::Plugin { uid, .. } = &dep.target {
                                    missing_plugins
                                        .entry(uid.clone())
                                        .or_default()
                                        .insert(id.clone());
                                }
                            }
                        }
                    }
                } else if issue.code == IssueCode::MissingSamplePack {
                    if let Some(entry) = self.entries.get(&issue.source_entry_id) {
                        for dep in &entry.dependencies {
                            if dep.dep_id == issue.dep_id {
                                if let DependencyTarget::SamplePack { pack_id, .. } = &dep.target {
                                    missing_sample_packs
                                        .entry(pack_id.clone())
                                        .or_default()
                                        .insert(id.clone());
                                }
                            }
                        }
                    }
                }
            }
            reports.insert(id.clone(), report);
        }

        Ok(CatalogEnvironmentAudit {
            total_entries: self.entries.len(),
            ready_count,
            warning_count,
            degraded_count,
            blocked_count,
            missing_plugins,
            missing_sample_packs,
            reports,
        })
    }

    pub fn analyze_plugin_change_impact(
        &self,
        plugin_uid: &str,
        before_env: &InstalledEnvironment,
        after_env: &InstalledEnvironment,
    ) -> Result<PluginChangeImpact, CatalogError> {
        before_env.validate()?;
        after_env.validate()?;
        let direct = self.entries_using_plugin(plugin_uid);
        let mut impacted = BTreeSet::new();
        let mut stack: Vec<String> = direct.into_iter().collect();
        while let Some(cur) = stack.pop() {
            if impacted.insert(cur.clone()) {
                if let Some(parents) = self.reverse_preset_refs.get(&cur) {
                    for p in parents {
                        if !impacted.contains(p) {
                            stack.push(p.clone());
                        }
                    }
                }
            }
        }

        let mut newly_blocked_entries = BTreeSet::new();
        let mut newly_degraded_entries = BTreeSet::new();
        for entry_id in &impacted {
            let before_rep = self.validate_entry_dependencies(entry_id, before_env)?;
            let after_rep = self.validate_entry_dependencies(entry_id, after_env)?;
            if before_rep.verdict != ValidationVerdict::Blocked
                && after_rep.verdict == ValidationVerdict::Blocked
            {
                newly_blocked_entries.insert(entry_id.clone());
            } else if before_rep.verdict != ValidationVerdict::DegradedFallback
                && before_rep.verdict != ValidationVerdict::Blocked
                && after_rep.verdict == ValidationVerdict::DegradedFallback
            {
                newly_degraded_entries.insert(entry_id.clone());
            }
        }

        Ok(PluginChangeImpact {
            plugin_uid: plugin_uid.to_string(),
            impacted_entry_ids: impacted,
            newly_blocked_entries,
            newly_degraded_entries,
        })
    }

    pub fn verify_index_consistency(&self) -> Result<(), CatalogError> {
        let mut rebuilt = Self::new();
        for entry in self.entries.values() {
            rebuilt.index_entry(entry);
        }
        if self.by_kind != rebuilt.by_kind {
            return Err(CatalogError::IndexInconsistency {
                detail: "按类别倒排索引与主表不一致".to_string(),
            });
        }
        if self.by_tier != rebuilt.by_tier {
            return Err(CatalogError::IndexInconsistency {
                detail: "按层级倒排索引与主表不一致".to_string(),
            });
        }
        if self.by_category != rebuilt.by_category {
            return Err(CatalogError::IndexInconsistency {
                detail: "按主分类倒排索引与主表不一致".to_string(),
            });
        }
        if self.by_tag != rebuilt.by_tag {
            return Err(CatalogError::IndexInconsistency {
                detail: "按标签倒排索引与主表不一致".to_string(),
            });
        }
        if self.by_plugin_uid != rebuilt.by_plugin_uid {
            return Err(CatalogError::IndexInconsistency {
                detail: "按插件标识倒排索引与主表不一致".to_string(),
            });
        }
        if self.by_sample_pack != rebuilt.by_sample_pack {
            return Err(CatalogError::IndexInconsistency {
                detail: "按采样包标识倒排索引与主表不一致".to_string(),
            });
        }
        if self.reverse_preset_refs != rebuilt.reverse_preset_refs {
            return Err(CatalogError::IndexInconsistency {
                detail: "预设反向引用索引与主表不一致".to_string(),
            });
        }
        Ok(())
    }

    pub fn export_manifest(&self, generated_at_epoch_sec: u64) -> CatalogManifest {
        let mut entry_digests = BTreeMap::new();
        for (id, entry) in &self.entries {
            entry_digests.insert(
                id.clone(),
                ManifestEntryDigest {
                    id: entry.id.clone(),
                    kind: entry.kind,
                    tier: entry.tier,
                    status: entry.status,
                    version: entry.version,
                    content_hash_fnv64: entry.content_fingerprint_fnv64(),
                },
            );
        }
        let checksum = compute_manifest_checksum(
            CURRENT_CATALOG_SCHEMA,
            generated_at_epoch_sec,
            &entry_digests,
        );
        CatalogManifest {
            schema_version: CURRENT_CATALOG_SCHEMA,
            generated_at_epoch_sec,
            entry_digests,
            manifest_checksum_fnv64: checksum,
        }
    }

    pub fn verify_manifest_integrity(manifest: &CatalogManifest) -> Result<(), CatalogError> {
        let computed = compute_manifest_checksum(
            manifest.schema_version,
            manifest.generated_at_epoch_sec,
            &manifest.entry_digests,
        );
        if computed != manifest.manifest_checksum_fnv64 {
            return Err(CatalogError::ManifestIntegrityMismatch {
                recorded_checksum: manifest.manifest_checksum_fnv64,
                computed_checksum: computed,
            });
        }
        Ok(())
    }

    pub fn diff_manifests(old: &CatalogManifest, new: &CatalogManifest) -> CatalogManifestDiff {
        let mut added_ids = BTreeSet::new();
        let mut removed_ids = BTreeSet::new();
        let mut version_changed_ids = BTreeMap::new();
        let mut content_modified_ids = BTreeSet::new();

        for (id, new_digest) in &new.entry_digests {
            match old.entry_digests.get(id) {
                None => {
                    added_ids.insert(id.clone());
                }
                Some(old_digest) => {
                    if old_digest.version != new_digest.version {
                        version_changed_ids
                            .insert(id.clone(), (old_digest.version, new_digest.version));
                    }
                    if old_digest.content_hash_fnv64 != new_digest.content_hash_fnv64 {
                        content_modified_ids.insert(id.clone());
                    }
                }
            }
        }
        for id in old.entry_digests.keys() {
            if !new.entry_digests.contains_key(id) {
                removed_ids.insert(id.clone());
            }
        }

        CatalogManifestDiff {
            added_ids,
            removed_ids,
            version_changed_ids,
            content_modified_ids,
        }
    }

    fn collect_transitive_deps(
        &self,
        entry_id: &str,
        depth: usize,
        visiting: &mut Vec<String>,
        visited: &mut BTreeSet<String>,
        resolved_order: &mut Vec<String>,
        collected_deps: &mut Vec<(String, DependencySpec)>,
        issues: &mut Vec<DependencyIssue>,
    ) {
        if depth > MAX_DEPENDENCY_DEPTH {
            issues.push(DependencyIssue {
                code: IssueCode::DependencyDepthExceeded,
                severity: IssueSeverity::Blocking,
                source_entry_id: entry_id.to_string(),
                dep_id: format!("depth_guard_{}", entry_id),
                message_zh: format!(
                    "预设依赖嵌套深度超过上限 {} 层，已在条目 {} 处中止展开",
                    MAX_DEPENDENCY_DEPTH, entry_id
                ),
                suggested_fallback: Some(FallbackBehavior::BlockLoad),
            });
            return;
        }
        if let Some(pos) = visiting.iter().position(|x| x == entry_id) {
            let mut cycle_path: Vec<String> = visiting[pos..].to_vec();
            cycle_path.push(entry_id.to_string());
            issues.push(DependencyIssue {
                code: IssueCode::CyclicPresetDependency,
                severity: IssueSeverity::Blocking,
                source_entry_id: entry_id.to_string(),
                dep_id: format!("cycle_{}", entry_id),
                message_zh: format!("检测到预设循环引用链路：{}", cycle_path.join(" -> ")),
                suggested_fallback: Some(FallbackBehavior::BlockLoad),
            });
            return;
        }
        if visited.contains(entry_id) {
            return;
        }
        let entry = match self.entries.get(entry_id) {
            Some(e) => e,
            None => return,
        };

        visiting.push(entry.id.clone());

        let mut child_refs: Vec<(
            String,
            String,
            Option<SemVerReq>,
            DependencyCriticality,
            FallbackBehavior,
        )> = Vec::new();
        match &entry.payload {
            CatalogEntryPayload::ProjectTemplate(desc) => {
                for bp in &desc.track_blueprints {
                    if let Some(ref_id) = &bp.preset_ref_id {
                        child_refs.push((
                            format!("blueprint:{}", bp.slot_name),
                            ref_id.clone(),
                            None,
                            DependencyCriticality::Required,
                            FallbackBehavior::BlockLoad,
                        ));
                    }
                }
            }
            CatalogEntryPayload::TrackPreset(desc) => {
                if let Some(parent_id) = &desc.parent_preset_id {
                    child_refs.push((
                        format!("parent:{}", parent_id),
                        parent_id.clone(),
                        None,
                        DependencyCriticality::Required,
                        FallbackBehavior::BlockLoad,
                    ));
                }
            }
        }
        for dep in &entry.dependencies {
            if let DependencyTarget::TrackPresetRef {
                preset_id,
                version_req,
            } = &dep.target
            {
                child_refs.push((
                    dep.dep_id.clone(),
                    preset_id.clone(),
                    Some(*version_req),
                    dep.criticality,
                    dep.fallback.clone(),
                ));
            } else {
                collected_deps.push((entry.id.clone(), dep.clone()));
            }
        }

        for (dep_id, ref_id, ver_req, criticality, fallback) in child_refs {
            match self.entries.get(&ref_id) {
                None => {
                    let severity = resolve_severity(criticality, &fallback);
                    issues.push(DependencyIssue {
                        code: IssueCode::MissingPresetReference,
                        severity,
                        source_entry_id: entry.id.clone(),
                        dep_id,
                        message_zh: format!(
                            "条目 {} 引用的轨道预设 {} 不存在于目录索引中",
                            entry.id, ref_id
                        ),
                        suggested_fallback: Some(fallback),
                    });
                }
                Some(target_entry) => {
                    if target_entry.status == CatalogStatus::Quarantined {
                        issues.push(DependencyIssue {
                            code: IssueCode::PresetReferenceQuarantined,
                            severity: IssueSeverity::Blocking,
                            source_entry_id: entry.id.clone(),
                            dep_id: dep_id.clone(),
                            message_zh: format!(
                                "条目 {} 引用的预设 {} 当前处于已隔离状态，禁止直接加载",
                                entry.id, ref_id
                            ),
                            suggested_fallback: Some(FallbackBehavior::BlockLoad),
                        });
                    } else if target_entry.status == CatalogStatus::Deprecated {
                        issues.push(DependencyIssue {
                            code: IssueCode::PresetReferenceDeprecated,
                            severity: IssueSeverity::Warning,
                            source_entry_id: entry.id.clone(),
                            dep_id: dep_id.clone(),
                            message_zh: format!(
                                "条目 {} 引用的预设 {} 已标记为弃用，建议迁移至新版本预设",
                                entry.id, ref_id
                            ),
                            suggested_fallback: None,
                        });
                    }
                    if let Some(req) = ver_req {
                        if !req.satisfies(target_entry.version) {
                            let severity = resolve_severity(criticality, &fallback);
                            issues.push(DependencyIssue {
                                code: IssueCode::PresetReferenceVersionIncompatible,
                                severity,
                                source_entry_id: entry.id.clone(),
                                dep_id: dep_id.clone(),
                                message_zh: format!(
                                    "条目 {} 要求预设 {} 版本满足 {}，但目录中版本为 {}",
                                    entry.id, ref_id, req, target_entry.version
                                ),
                                suggested_fallback: Some(fallback.clone()),
                            });
                        }
                    }
                    self.collect_transitive_deps(
                        &ref_id,
                        depth + 1,
                        visiting,
                        visited,
                        resolved_order,
                        collected_deps,
                        issues,
                    );
                }
            }
        }

        visiting.pop();
        visited.insert(entry.id.clone());
        resolved_order.push(entry.id.clone());
    }

    fn index_entry(&mut self, entry: &CatalogEntry) {
        self.by_kind
            .entry(entry.kind)
            .or_default()
            .insert(entry.id.clone());
        self.by_tier
            .entry(entry.tier)
            .or_default()
            .insert(entry.id.clone());
        self.by_category
            .entry(entry.category.clone())
            .or_default()
            .insert(entry.id.clone());
        for tag in &entry.tags {
            self.by_tag
                .entry(tag.clone())
                .or_default()
                .insert(entry.id.clone());
        }
        for uid in entry.referenced_plugin_uids() {
            self.by_plugin_uid
                .entry(uid)
                .or_default()
                .insert(entry.id.clone());
        }
        for pack_id in entry.referenced_sample_pack_ids() {
            self.by_sample_pack
                .entry(pack_id)
                .or_default()
                .insert(entry.id.clone());
        }
        for ref_id in entry.referenced_preset_ids() {
            self.reverse_preset_refs
                .entry(ref_id)
                .or_default()
                .insert(entry.id.clone());
        }
    }

    fn deindex_entry(&mut self, entry: &CatalogEntry) {
        remove_from_bucket(&mut self.by_kind, &entry.kind, &entry.id);
        remove_from_bucket(&mut self.by_tier, &entry.tier, &entry.id);
        remove_from_bucket(&mut self.by_category, &entry.category, &entry.id);
        for tag in &entry.tags {
            remove_from_bucket(&mut self.by_tag, tag, &entry.id);
        }
        for uid in entry.referenced_plugin_uids() {
            remove_from_bucket(&mut self.by_plugin_uid, &uid, &entry.id);
        }
        for pack_id in entry.referenced_sample_pack_ids() {
            remove_from_bucket(&mut self.by_sample_pack, &pack_id, &entry.id);
        }
        for ref_id in entry.referenced_preset_ids() {
            remove_from_bucket(&mut self.reverse_preset_refs, &ref_id, &entry.id);
        }
    }
}

fn evaluate_dependency_against_env(
    source_entry_id: &str,
    dep: &DependencySpec,
    env: &InstalledEnvironment,
    issues: &mut Vec<DependencyIssue>,
) {
    match &dep.target {
        DependencyTarget::Plugin {
            uid,
            display_name,
            format,
            version_req,
            min_channels,
        } => match env.plugins.get(uid) {
            None => {
                let mut severity = resolve_severity(dep.criticality, &dep.fallback);
                if let FallbackBehavior::SubstituteBuiltIn(sub_uid) = &dep.fallback {
                    if !env.built_in_substitutes.contains(sub_uid) {
                        severity = IssueSeverity::Blocking;
                        issues.push(DependencyIssue {
                            code: IssueCode::FallbackSubstituteMissing,
                            severity: IssueSeverity::Blocking,
                            source_entry_id: source_entry_id.to_string(),
                            dep_id: dep.dep_id.clone(),
                            message_zh: format!(
                                "插件 {}（{}）缺失，且指定的内置替代模块 {} 亦不可用",
                                display_name, uid, sub_uid
                            ),
                            suggested_fallback: Some(FallbackBehavior::BlockLoad),
                        });
                    }
                }
                issues.push(DependencyIssue {
                    code: IssueCode::MissingPlugin,
                    severity,
                    source_entry_id: source_entry_id.to_string(),
                    dep_id: dep.dep_id.clone(),
                    message_zh: format!(
                        "缺少所需插件 {}（标识 {}，格式 {}，要求版本 {}）",
                        display_name,
                        uid,
                        format.label_zh(),
                        version_req
                    ),
                    suggested_fallback: Some(dep.fallback.clone()),
                });
            }
            Some(installed) => {
                if installed.quarantined {
                    issues.push(DependencyIssue {
                        code: IssueCode::PluginQuarantined,
                        severity: resolve_severity(dep.criticality, &dep.fallback),
                        source_entry_id: source_entry_id.to_string(),
                        dep_id: dep.dep_id.clone(),
                        message_zh: format!(
                            "插件 {}（{}）已被宿主隔离，无法正常实例化",
                            display_name, uid
                        ),
                        suggested_fallback: Some(dep.fallback.clone()),
                    });
                }
                if installed.format != *format {
                    issues.push(DependencyIssue {
                        code: IssueCode::PluginFormatMismatch,
                        severity: resolve_severity(dep.criticality, &dep.fallback),
                        source_entry_id: source_entry_id.to_string(),
                        dep_id: dep.dep_id.clone(),
                        message_zh: format!(
                            "插件 {}（{}）格式不匹配：需要 {}，已安装 {}",
                            display_name,
                            uid,
                            format.label_zh(),
                            installed.format.label_zh()
                        ),
                        suggested_fallback: Some(dep.fallback.clone()),
                    });
                }
                if !version_req.satisfies(installed.version) {
                    issues.push(DependencyIssue {
                        code: IssueCode::PluginVersionIncompatible,
                        severity: resolve_severity(dep.criticality, &dep.fallback),
                        source_entry_id: source_entry_id.to_string(),
                        dep_id: dep.dep_id.clone(),
                        message_zh: format!(
                            "插件 {}（{}）版本不兼容：要求 {}，已安装 {}",
                            display_name, uid, version_req, installed.version
                        ),
                        suggested_fallback: Some(dep.fallback.clone()),
                    });
                }
                if installed.max_channels < *min_channels {
                    issues.push(DependencyIssue {
                        code: IssueCode::PluginChannelInsufficient,
                        severity: resolve_severity(dep.criticality, &dep.fallback),
                        source_entry_id: source_entry_id.to_string(),
                        dep_id: dep.dep_id.clone(),
                        message_zh: format!(
                            "插件 {}（{}）最大声道数 {} 低于所需声道数 {}",
                            display_name, uid, installed.max_channels, min_channels
                        ),
                        suggested_fallback: Some(dep.fallback.clone()),
                    });
                }
            }
        },
        DependencyTarget::SamplePack {
            pack_id,
            display_name,
            version_req,
            min_size_bytes,
            checksum_hex,
        } => match env.sample_packs.get(pack_id) {
            None => {
                issues.push(DependencyIssue {
                    code: IssueCode::MissingSamplePack,
                    severity: resolve_severity(dep.criticality, &dep.fallback),
                    source_entry_id: source_entry_id.to_string(),
                    dep_id: dep.dep_id.clone(),
                    message_zh: format!(
                        "缺少采样包 {}（标识 {}，要求版本 {}）",
                        display_name, pack_id, version_req
                    ),
                    suggested_fallback: Some(dep.fallback.clone()),
                });
            }
            Some(installed) => {
                if !version_req.satisfies(installed.version) {
                    issues.push(DependencyIssue {
                        code: IssueCode::SamplePackVersionIncompatible,
                        severity: resolve_severity(dep.criticality, &dep.fallback),
                        source_entry_id: source_entry_id.to_string(),
                        dep_id: dep.dep_id.clone(),
                        message_zh: format!(
                            "采样包 {}（{}）版本不兼容：要求 {}，已安装 {}",
                            display_name, pack_id, version_req, installed.version
                        ),
                        suggested_fallback: Some(dep.fallback.clone()),
                    });
                }
                if installed.installed_size_bytes < *min_size_bytes {
                    issues.push(DependencyIssue {
                        code: IssueCode::SamplePackSizeInsufficient,
                        severity: resolve_severity(dep.criticality, &dep.fallback),
                        source_entry_id: source_entry_id.to_string(),
                        dep_id: dep.dep_id.clone(),
                        message_zh: format!(
                            "采样包 {}（{}）磁盘容量 {} 字节低于要求 {} 字节，可能安装不完整",
                            display_name, pack_id, installed.installed_size_bytes, min_size_bytes
                        ),
                        suggested_fallback: Some(dep.fallback.clone()),
                    });
                }
                if let Some(req_hex) = checksum_hex {
                    if !req_hex.eq_ignore_ascii_case(&installed.checksum_hex) {
                        issues.push(DependencyIssue {
                            code: IssueCode::SamplePackChecksumMismatch,
                            severity: resolve_severity(dep.criticality, &dep.fallback),
                            source_entry_id: source_entry_id.to_string(),
                            dep_id: dep.dep_id.clone(),
                            message_zh: format!(
                                "采样包 {}（{}）校验和不匹配，素材内容可能已损坏或被篡改",
                                display_name, pack_id
                            ),
                            suggested_fallback: Some(dep.fallback.clone()),
                        });
                    }
                }
            }
        },
        DependencyTarget::ImpulseResponse {
            asset_id,
            relative_path,
            checksum_hex,
        } => match env.impulse_responses.get(asset_id) {
            None => {
                issues.push(DependencyIssue {
                    code: IssueCode::MissingImpulseResponse,
                    severity: resolve_severity(dep.criticality, &dep.fallback),
                    source_entry_id: source_entry_id.to_string(),
                    dep_id: dep.dep_id.clone(),
                    message_zh: format!("缺少脉冲响应素材 {}（路径 {}）", asset_id, relative_path),
                    suggested_fallback: Some(dep.fallback.clone()),
                });
            }
            Some(installed_hex) => {
                if !checksum_hex.eq_ignore_ascii_case(installed_hex) {
                    issues.push(DependencyIssue {
                        code: IssueCode::ImpulseResponseChecksumMismatch,
                        severity: resolve_severity(dep.criticality, &dep.fallback),
                        source_entry_id: source_entry_id.to_string(),
                        dep_id: dep.dep_id.clone(),
                        message_zh: format!(
                            "脉冲响应素材 {} 校验和不匹配，请重新校验素材库",
                            asset_id
                        ),
                        suggested_fallback: Some(dep.fallback.clone()),
                    });
                }
            }
        },
        DependencyTarget::TrackPresetRef { .. } => {}
        DependencyTarget::EngineFeature {
            feature_key,
            min_engine_version,
        } => {
            if env.engine_version < *min_engine_version {
                issues.push(DependencyIssue {
                    code: IssueCode::EngineVersionTooOld,
                    severity: resolve_severity(dep.criticality, &dep.fallback),
                    source_entry_id: source_entry_id.to_string(),
                    dep_id: dep.dep_id.clone(),
                    message_zh: format!(
                        "引擎特性 {} 要求最低宿主版本 {}，当前版本为 {}",
                        feature_key, min_engine_version, env.engine_version
                    ),
                    suggested_fallback: Some(dep.fallback.clone()),
                });
            }
            if !env.enabled_features.contains(feature_key) {
                issues.push(DependencyIssue {
                    code: IssueCode::MissingEngineFeature,
                    severity: resolve_severity(dep.criticality, &dep.fallback),
                    source_entry_id: source_entry_id.to_string(),
                    dep_id: dep.dep_id.clone(),
                    message_zh: format!("当前宿主未启用必需引擎特性：{}", feature_key),
                    suggested_fallback: Some(dep.fallback.clone()),
                });
            }
        }
        DependencyTarget::AudioSpec {
            min_sample_rate_hz,
            max_sample_rate_hz,
            min_output_channels,
        } => {
            if env.sample_rate_hz < *min_sample_rate_hz || env.sample_rate_hz > *max_sample_rate_hz
            {
                issues.push(DependencyIssue {
                    code: IssueCode::SampleRateOutOfRange,
                    severity: resolve_severity(dep.criticality, &dep.fallback),
                    source_entry_id: source_entry_id.to_string(),
                    dep_id: dep.dep_id.clone(),
                    message_zh: format!(
                        "当前采样率 {} Hz 不在要求区间 {}..={} Hz 内",
                        env.sample_rate_hz, min_sample_rate_hz, max_sample_rate_hz
                    ),
                    suggested_fallback: Some(dep.fallback.clone()),
                });
            }
            if env.output_channels < *min_output_channels {
                issues.push(DependencyIssue {
                    code: IssueCode::OutputChannelsInsufficient,
                    severity: resolve_severity(dep.criticality, &dep.fallback),
                    source_entry_id: source_entry_id.to_string(),
                    dep_id: dep.dep_id.clone(),
                    message_zh: format!(
                        "当前输出声道数 {} 低于模板要求的 {} 声道",
                        env.output_channels, min_output_channels
                    ),
                    suggested_fallback: Some(dep.fallback.clone()),
                });
            }
        }
    }
}

fn resolve_severity(
    criticality: DependencyCriticality,
    fallback: &FallbackBehavior,
) -> IssueSeverity {
    match criticality {
        DependencyCriticality::Required => match fallback {
            FallbackBehavior::BlockLoad => IssueSeverity::Blocking,
            FallbackBehavior::BypassSlot
            | FallbackBehavior::SubstituteBuiltIn(_)
            | FallbackBehavior::SilentPlaceholder => IssueSeverity::Degraded,
        },
        DependencyCriticality::Recommended => IssueSeverity::Warning,
        DependencyCriticality::Optional => IssueSeverity::Info,
    }
}

fn compute_keyword_score(entry: &CatalogEntry, kw_lower: &str) -> u32 {
    let mut score = 0u32;
    let id_lower = entry.id.to_ascii_lowercase();
    let title_lower = entry.title.to_ascii_lowercase();
    let author_lower = entry.author.to_ascii_lowercase();
    let cat_lower = entry.category.to_ascii_lowercase();

    if id_lower == kw_lower {
        score = score.saturating_add(120);
    } else if id_lower.contains(kw_lower) {
        score = score.saturating_add(60);
    }
    if title_lower == kw_lower {
        score = score.saturating_add(100);
    } else if title_lower.contains(kw_lower) {
        score = score.saturating_add(50);
    }
    if cat_lower.contains(kw_lower) {
        score = score.saturating_add(30);
    }
    if author_lower.contains(kw_lower) {
        score = score.saturating_add(20);
    }
    for tag in &entry.tags {
        let t = tag.to_ascii_lowercase();
        if t == kw_lower {
            score = score.saturating_add(45);
        } else if t.contains(kw_lower) {
            score = score.saturating_add(25);
        }
    }
    score
}

fn intersect_opt(current: Option<BTreeSet<String>>, next: BTreeSet<String>) -> BTreeSet<String> {
    match current {
        None => next,
        Some(prev) => prev.intersection(&next).cloned().collect(),
    }
}

fn remove_from_bucket<K: Ord>(map: &mut BTreeMap<K, BTreeSet<String>>, key: &K, entry_id: &str) {
    let should_remove = if let Some(bucket) = map.get_mut(key) {
        bucket.remove(entry_id);
        bucket.is_empty()
    } else {
        false
    };
    if should_remove {
        map.remove(key);
    }
}

fn detect_directed_graph_cycle(edges: &BTreeMap<String, BTreeSet<String>>) -> Option<Vec<String>> {
    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();
    for node in edges.keys() {
        if state.get(node).copied().map_or(0, |v| v) == 0 {
            if let Some(cycle) = dfs_cycle(node, edges, &mut state, &mut stack) {
                return Some(cycle);
            }
        }
    }
    None
}

fn dfs_cycle(
    node: &str,
    edges: &BTreeMap<String, BTreeSet<String>>,
    state: &mut BTreeMap<String, u8>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    state.insert(node.to_string(), 1);
    stack.push(node.to_string());
    if let Some(neighbors) = edges.get(node) {
        for next in neighbors {
            let st = state.get(next).copied().map_or(0, |v| v);
            if st == 1 {
                if let Some(pos) = stack.iter().position(|x| x == next) {
                    let mut path = stack[pos..].to_vec();
                    path.push(next.clone());
                    return Some(path);
                }
            } else if st == 0 {
                if let Some(cycle) = dfs_cycle(next, edges, state, stack) {
                    return Some(cycle);
                }
            }
        }
    }
    stack.pop();
    state.insert(node.to_string(), 2);
    None
}

fn validate_identifier(value: &str, field: &'static str) -> Result<(), CatalogError> {
    if value.is_empty() || value.len() > MAX_ID_LEN {
        return Err(CatalogError::EmptyOrInvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    let valid = value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'));
    if !valid {
        return Err(CatalogError::EmptyOrInvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_non_empty_text(
    value: &str,
    field: &'static str,
    max_len: usize,
) -> Result<(), CatalogError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || value.len() > max_len {
        return Err(CatalogError::EmptyOrOversizedText { field, max_len });
    }
    Ok(())
}

fn validate_hex_checksum(hex: &str, dep_id: &str) -> Result<(), CatalogError> {
    let len_ok = hex.len() == 16 || hex.len() == 64;
    let chars_ok = hex.bytes().all(|b| b.is_ascii_hexdigit());
    if !len_ok || !chars_ok {
        return Err(CatalogError::InvalidDependencySpec {
            dep_id: dep_id.to_string(),
            reason: format!(
                "校验和格式无效，必须为 16 位或 64 位十六进制字符串：{}",
                hex
            ),
        });
    }
    Ok(())
}

fn validate_relative_asset_path(path: &str, dep_id: &str) -> Result<(), CatalogError> {
    if path.is_empty()
        || path.len() > 240
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains("..")
        || path.contains(':')
    {
        return Err(CatalogError::InvalidDependencySpec {
            dep_id: dep_id.to_string(),
            reason: format!("素材相对路径非法或存在越界风险：{}", path),
        });
    }
    Ok(())
}

fn compute_manifest_checksum(
    schema_version: u16,
    generated_at_epoch_sec: u64,
    digests: &BTreeMap<String, ManifestEntryDigest>,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv_u16(&mut h, schema_version);
    fnv_u64(&mut h, generated_at_epoch_sec);
    fnv_u64(&mut h, digests.len() as u64);
    for (id, d) in digests {
        fnv_str(&mut h, id);
        fnv_u8(&mut h, d.kind.code());
        fnv_u8(&mut h, d.tier.precedence_rank());
        fnv_u8(&mut h, d.status.code());
        fnv_semver(&mut h, d.version);
        fnv_u64(&mut h, d.content_hash_fnv64);
    }
    h
}

fn fnv_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn fnv_u16(hash: &mut u64, val: u16) {
    for b in val.to_le_bytes() {
        fnv_u8(hash, b);
    }
}

fn fnv_u32(hash: &mut u64, val: u32) {
    for b in val.to_le_bytes() {
        fnv_u8(hash, b);
    }
}

fn fnv_u64(hash: &mut u64, val: u64) {
    for b in val.to_le_bytes() {
        fnv_u8(hash, b);
    }
}

fn fnv_str(hash: &mut u64, text: &str) {
    fnv_u64(hash, text.len() as u64);
    for b in text.as_bytes() {
        fnv_u8(hash, *b);
    }
}

fn fnv_semver(hash: &mut u64, ver: SemVer) {
    fnv_u16(hash, ver.major);
    fnv_u16(hash, ver.minor);
    fnv_u16(hash, ver.patch);
}

fn fnv_semver_req(hash: &mut u64, req: &SemVerReq) {
    fnv_semver(hash, req.min_inclusive);
    match req.max_exclusive {
        Some(upper) => {
            fnv_u8(hash, 1);
            fnv_semver(hash, upper);
        }
        None => fnv_u8(hash, 0),
    }
}

pub fn compare_tier_precedence(a: CatalogTier, b: CatalogTier) -> Ordering {
    a.precedence_rank().cmp(&b.precedence_rank())
}

#[cfg(test)]
mod tests;
