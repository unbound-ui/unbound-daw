use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::registry::{DefaultPerspectiveRegistry, PerspectiveRegistryPort};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum CommercialPerspectiveId {
    #[default]
    Arrangement,
    Mixing,
    Mastering,
    Scoring,
    LivePerformance,
}

impl CommercialPerspectiveId {
    pub const ALL: [Self; 5] = [
        Self::Arrangement,
        Self::Mixing,
        Self::Mastering,
        Self::Scoring,
        Self::LivePerformance,
    ];

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Arrangement => "编曲制作",
            Self::Mixing => "专业混音",
            Self::Mastering => "母带交付",
            Self::Scoring => "影视配乐",
            Self::LivePerformance => "现场演出",
        }
    }

    #[must_use]
    pub const fn short_label_zh(self) -> &'static str {
        match self {
            Self::Arrangement => "编曲",
            Self::Mixing => "混音",
            Self::Mastering => "母带",
            Self::Scoring => "配乐",
            Self::LivePerformance => "现场",
        }
    }

    #[must_use]
    pub const fn shortcut_hint(self) -> &'static str {
        match self {
            Self::Arrangement => "F1",
            Self::Mixing => "F2",
            Self::Mastering => "F3",
            Self::Scoring => "F4",
            Self::LivePerformance => "F5",
        }
    }

    #[must_use]
    pub const fn default_domain(self) -> DrawerDomainId {
        match self {
            Self::Arrangement => DrawerDomainId::Arrangement,
            Self::Mixing => DrawerDomainId::Mixing,
            Self::Mastering => DrawerDomainId::Mastering,
            Self::Scoring => DrawerDomainId::Scoring,
            Self::LivePerformance => DrawerDomainId::LivePerformance,
        }
    }

    #[must_use]
    pub const fn default_slot(self) -> ActiveStudioSlotId {
        match self {
            Self::Arrangement => ActiveStudioSlotId::PianoRoll,
            Self::Mixing => ActiveStudioSlotId::Mixer,
            Self::Mastering => ActiveStudioSlotId::MasteringSuite,
            Self::Scoring => ActiveStudioSlotId::FilmScoring,
            Self::LivePerformance => ActiveStudioSlotId::SessionLauncher,
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Arrangement => "arrangement",
            Self::Mixing => "mixing",
            Self::Mastering => "mastering",
            Self::Scoring => "scoring",
            Self::LivePerformance => "live_performance",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum DrawerDomainId {
    #[default]
    Arrangement,
    SoundDesign,
    Mixing,
    Mastering,
    Scoring,
    LivePerformance,
    SystemDiagnostics,
}

impl DrawerDomainId {
    pub const ALL: [Self; 7] = [
        Self::Arrangement,
        Self::SoundDesign,
        Self::Mixing,
        Self::Mastering,
        Self::Scoring,
        Self::LivePerformance,
        Self::SystemDiagnostics,
    ];

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Arrangement => "编曲与演奏",
            Self::SoundDesign => "音色与合成",
            Self::Mixing => "混音与声学",
            Self::Mastering => "母带与响度",
            Self::Scoring => "影视配乐",
            Self::LivePerformance => "现场演出",
            Self::SystemDiagnostics => "诊断与交付",
        }
    }

    #[must_use]
    pub const fn short_label_zh(self) -> &'static str {
        match self {
            Self::Arrangement => "编曲",
            Self::SoundDesign => "音色",
            Self::Mixing => "混音",
            Self::Mastering => "母带",
            Self::Scoring => "配乐",
            Self::LivePerformance => "现场",
            Self::SystemDiagnostics => "诊断",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum ActiveStudioSlotId {
    #[default]
    PianoRoll,
    Mixer,
    Whitebox,
    SoundLibrary,
    ExpressionMap,
    GuitarTab,
    Polyrhythm,
    AcousticDrum,
    DrumTrigger,
    ElectricPiano,
    TonewheelOrgan,
    AnalogFilterbank,
    GranularMorph,
    FmAdditive,
    PhysicalModel,
    ModularRack,
    Vocoder,
    TapeConsole,
    SpatialReverb,
    SpectralDynamics,
    MultitapModFx,
    MultibandSaturator,
    VocalPitchHarmony,
    ControlRoom,
    BroadcastLoudness,
    MasteringSuite,
    FilmScoring,
    SessionLauncher,
    DjStemDeck,
    ControlSurface,
    PerfExportHud,
    ProjectHealthHeatmap,
    BounceQueueConsole,
}

impl ActiveStudioSlotId {
    pub const ALL: [Self; 33] = [
        Self::PianoRoll,
        Self::Mixer,
        Self::Whitebox,
        Self::SoundLibrary,
        Self::ExpressionMap,
        Self::GuitarTab,
        Self::Polyrhythm,
        Self::AcousticDrum,
        Self::DrumTrigger,
        Self::ElectricPiano,
        Self::TonewheelOrgan,
        Self::AnalogFilterbank,
        Self::GranularMorph,
        Self::FmAdditive,
        Self::PhysicalModel,
        Self::ModularRack,
        Self::Vocoder,
        Self::TapeConsole,
        Self::SpatialReverb,
        Self::SpectralDynamics,
        Self::MultitapModFx,
        Self::MultibandSaturator,
        Self::VocalPitchHarmony,
        Self::ControlRoom,
        Self::BroadcastLoudness,
        Self::MasteringSuite,
        Self::FilmScoring,
        Self::SessionLauncher,
        Self::DjStemDeck,
        Self::ControlSurface,
        Self::PerfExportHud,
        Self::ProjectHealthHeatmap,
        Self::BounceQueueConsole,
    ];

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::PianoRoll => "piano_roll",
            Self::Mixer => "mixer",
            Self::Whitebox => "whitebox",
            Self::SoundLibrary => "sound_library",
            Self::ExpressionMap => "expression_map",
            Self::GuitarTab => "guitar_tab",
            Self::Polyrhythm => "polyrhythm",
            Self::AcousticDrum => "acoustic_drum",
            Self::DrumTrigger => "drum_trigger",
            Self::ElectricPiano => "electric_piano",
            Self::TonewheelOrgan => "tonewheel_organ",
            Self::AnalogFilterbank => "analog_filterbank",
            Self::GranularMorph => "granular_morph",
            Self::FmAdditive => "fm_additive",
            Self::PhysicalModel => "physical_model",
            Self::ModularRack => "modular_rack",
            Self::Vocoder => "vocoder",
            Self::TapeConsole => "tape_console",
            Self::SpatialReverb => "spatial_reverb",
            Self::SpectralDynamics => "spectral_dynamics",
            Self::MultitapModFx => "multitap_mod_fx",
            Self::MultibandSaturator => "multiband_saturator",
            Self::VocalPitchHarmony => "vocal_pitch_harmony",
            Self::ControlRoom => "control_room",
            Self::BroadcastLoudness => "broadcast_loudness",
            Self::MasteringSuite => "mastering_suite",
            Self::FilmScoring => "film_scoring",
            Self::SessionLauncher => "session_launcher",
            Self::DjStemDeck => "dj_stem_deck",
            Self::ControlSurface => "control_surface",
            Self::PerfExportHud => "perf_export_hud",
            Self::ProjectHealthHeatmap => "project_health_heatmap",
            Self::BounceQueueConsole => "bounce_queue_console",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidebarPolicy {
    pub left_open: bool,
    pub right_open: bool,
    pub bottom_drawer_expanded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerspectiveSpec {
    pub id: CommercialPerspectiveId,
    pub title_zh: &'static str,
    pub short_label_zh: &'static str,
    pub shortcut_hint: &'static str,
    pub default_sidebar: SidebarPolicy,
    pub primary_domain: DrawerDomainId,
    pub default_slot: ActiveStudioSlotId,
    pub domains: &'static [DrawerDomainId],
    pub slots: &'static [ActiveStudioSlotId],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioDescriptor {
    pub slot: ActiveStudioSlotId,
    pub title_zh: &'static str,
    pub short_label_zh: &'static str,
    pub pinyin_initials: &'static str,
    pub primary_domain: DrawerDomainId,
    pub primary_perspective: CommercialPerspectiveId,
    pub shared_across_perspectives: bool,
    pub suggested_budget_primitives: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacePerspectiveState {
    pub active_perspective: CommercialPerspectiveId,
    pub active_domain: DrawerDomainId,
    pub active_slot: ActiveStudioSlotId,
    pub bottom_drawer_expanded: bool,
    pub left_sidebar_open: bool,
    pub right_sidebar_open: bool,
    pub remembered_slot_by_perspective: BTreeMap<CommercialPerspectiveId, ActiveStudioSlotId>,
    pub remembered_slot_by_domain: BTreeMap<DrawerDomainId, ActiveStudioSlotId>,
}

impl Default for WorkspacePerspectiveState {
    fn default() -> Self {
        let registry = DefaultPerspectiveRegistry;
        let spec = registry.perspective_spec(CommercialPerspectiveId::Arrangement);
        let mut remembered_slot_by_perspective = BTreeMap::new();
        for p in CommercialPerspectiveId::ALL {
            remembered_slot_by_perspective.insert(p, p.default_slot());
        }
        let mut remembered_slot_by_domain = BTreeMap::new();
        for d in DrawerDomainId::ALL {
            if let Some(&first) = registry.domain_studios(d).first() {
                remembered_slot_by_domain.insert(d, first);
            }
        }
        Self {
            active_perspective: spec.id,
            active_domain: spec.primary_domain,
            active_slot: spec.default_slot,
            bottom_drawer_expanded: spec.default_sidebar.bottom_drawer_expanded,
            left_sidebar_open: spec.default_sidebar.left_open,
            right_sidebar_open: spec.default_sidebar.right_open,
            remembered_slot_by_perspective,
            remembered_slot_by_domain,
        }
    }
}

impl WorkspacePerspectiveState {
    #[must_use]
    pub fn for_perspective(perspective: CommercialPerspectiveId) -> Self {
        let mut state = Self::default();
        state.switch_perspective(perspective, &DefaultPerspectiveRegistry);
        state
    }

    pub fn switch_perspective(
        &mut self,
        perspective: CommercialPerspectiveId,
        registry: &dyn PerspectiveRegistryPort,
    ) {
        self.remembered_slot_by_perspective
            .insert(self.active_perspective, self.active_slot);
        self.remembered_slot_by_domain
            .insert(self.active_domain, self.active_slot);

        let spec = registry.perspective_spec(perspective);
        let restored_slot = self
            .remembered_slot_by_perspective
            .get(&perspective)
            .copied()
            .filter(|slot| spec.slots.contains(slot))
            .unwrap_or(spec.default_slot);
        let descriptor = registry.studio_descriptor(restored_slot);

        self.active_perspective = perspective;
        self.active_slot = restored_slot;
        self.active_domain = descriptor.primary_domain;
        self.left_sidebar_open = spec.default_sidebar.left_open;
        self.right_sidebar_open = spec.default_sidebar.right_open;
        self.bottom_drawer_expanded = spec.default_sidebar.bottom_drawer_expanded;
        self.remembered_slot_by_perspective
            .insert(perspective, restored_slot);
        self.remembered_slot_by_domain
            .insert(self.active_domain, restored_slot);
    }

    pub fn select_domain(
        &mut self,
        domain: DrawerDomainId,
        registry: &dyn PerspectiveRegistryPort,
    ) {
        self.remembered_slot_by_domain
            .insert(self.active_domain, self.active_slot);
        let studios = registry.domain_studios(domain);
        let target_slot = self
            .remembered_slot_by_domain
            .get(&domain)
            .copied()
            .filter(|slot| studios.contains(slot))
            .or_else(|| studios.first().copied())
            .unwrap_or(self.active_slot);

        self.active_domain = domain;
        self.active_slot = target_slot;
        self.bottom_drawer_expanded = true;
        self.remembered_slot_by_domain.insert(domain, target_slot);
        self.remembered_slot_by_perspective
            .insert(self.active_perspective, target_slot);
    }

    pub fn activate_slot(
        &mut self,
        slot: ActiveStudioSlotId,
        registry: &dyn PerspectiveRegistryPort,
    ) {
        let desc = registry.studio_descriptor(slot);
        self.active_slot = slot;
        self.active_domain = desc.primary_domain;
        self.bottom_drawer_expanded = true;
        self.remembered_slot_by_domain
            .insert(desc.primary_domain, slot);
        self.remembered_slot_by_perspective
            .insert(self.active_perspective, slot);
    }

    pub fn activate_legacy_key(
        &mut self,
        legacy_key: u64,
        registry: &dyn PerspectiveRegistryPort,
    ) -> Option<ActiveStudioSlotId> {
        let slot = registry.resolve_legacy_drawer_key(legacy_key)?;
        self.activate_slot(slot, registry);
        Some(slot)
    }

    #[must_use]
    pub fn normalized(&self) -> Self {
        let registry = DefaultPerspectiveRegistry;
        let mut next = self.clone();
        for p in CommercialPerspectiveId::ALL {
            let spec = registry.perspective_spec(p);
            let entry = next
                .remembered_slot_by_perspective
                .entry(p)
                .or_insert(spec.default_slot);
            if !spec.slots.contains(entry) {
                *entry = spec.default_slot;
            }
        }
        for d in DrawerDomainId::ALL {
            let studios = registry.domain_studios(d);
            if let Some(&first) = studios.first() {
                let entry = next.remembered_slot_by_domain.entry(d).or_insert(first);
                if !studios.contains(entry) {
                    *entry = first;
                }
            }
        }
        let desc = registry.studio_descriptor(next.active_slot);
        if !registry
            .domain_studios(next.active_domain)
            .contains(&next.active_slot)
        {
            next.active_domain = desc.primary_domain;
        }
        next
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PerspectiveError {
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    ChecksumMismatch { expected: String, actual: String },
    MissingField { field: &'static str },
    Serialization { message: String },
    Deserialization { message: String },
}

impl fmt::Display for PerspectiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(f, "不支持的工作区透视配置版本 {found}，期望 {expected}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "工作区透视配置校验失败（期望 {expected}，实际 {actual}）"
                )
            }
            Self::MissingField { field } => {
                write!(f, "工作区透视配置缺少必需字段：{field}")
            }
            Self::Serialization { message } => {
                write!(f, "工作区透视配置序列化失败：{message}")
            }
            Self::Deserialization { message } => {
                write!(f, "工作区透视配置反序列化失败：{message}")
            }
        }
    }
}

impl std::error::Error for PerspectiveError {}
