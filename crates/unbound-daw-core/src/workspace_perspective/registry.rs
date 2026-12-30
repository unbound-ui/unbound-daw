use super::model::{
    ActiveStudioSlotId, CommercialPerspectiveId, DrawerDomainId, PerspectiveSpec, SidebarPolicy,
    StudioDescriptor,
};

pub trait PerspectiveRegistryPort {
    fn perspective_spec(&self, id: CommercialPerspectiveId) -> PerspectiveSpec;
    fn domain_studios(&self, domain: DrawerDomainId) -> &'static [ActiveStudioSlotId];
    fn studio_descriptor(&self, slot: ActiveStudioSlotId) -> StudioDescriptor;
    fn resolve_legacy_drawer_key(&self, legacy_key: u64) -> Option<ActiveStudioSlotId>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultPerspectiveRegistry;

const DOMAIN_ARRANGEMENT_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::PianoRoll,
    ActiveStudioSlotId::SoundLibrary,
    ActiveStudioSlotId::ExpressionMap,
    ActiveStudioSlotId::GuitarTab,
    ActiveStudioSlotId::Polyrhythm,
    ActiveStudioSlotId::AcousticDrum,
    ActiveStudioSlotId::DrumTrigger,
];

const DOMAIN_SOUND_DESIGN_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::ElectricPiano,
    ActiveStudioSlotId::TonewheelOrgan,
    ActiveStudioSlotId::AnalogFilterbank,
    ActiveStudioSlotId::GranularMorph,
    ActiveStudioSlotId::FmAdditive,
    ActiveStudioSlotId::PhysicalModel,
    ActiveStudioSlotId::ModularRack,
    ActiveStudioSlotId::Vocoder,
];

const DOMAIN_MIXING_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::Mixer,
    ActiveStudioSlotId::Whitebox,
    ActiveStudioSlotId::ControlRoom,
    ActiveStudioSlotId::TapeConsole,
    ActiveStudioSlotId::SpatialReverb,
    ActiveStudioSlotId::SpectralDynamics,
    ActiveStudioSlotId::MultitapModFx,
    ActiveStudioSlotId::MultibandSaturator,
    ActiveStudioSlotId::VocalPitchHarmony,
];

const DOMAIN_MASTERING_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::MasteringSuite,
    ActiveStudioSlotId::BroadcastLoudness,
    ActiveStudioSlotId::ControlRoom,
    ActiveStudioSlotId::PerfExportHud,
    ActiveStudioSlotId::BounceQueueConsole,
];

const DOMAIN_SCORING_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::FilmScoring,
    ActiveStudioSlotId::ExpressionMap,
    ActiveStudioSlotId::SpatialReverb,
    ActiveStudioSlotId::PhysicalModel,
    ActiveStudioSlotId::ControlRoom,
];

const DOMAIN_LIVE_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::SessionLauncher,
    ActiveStudioSlotId::DjStemDeck,
    ActiveStudioSlotId::ControlSurface,
    ActiveStudioSlotId::Vocoder,
    ActiveStudioSlotId::Polyrhythm,
    ActiveStudioSlotId::PerfExportHud,
];

const DOMAIN_SYSTEM_DIAGNOSTICS_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::PerfExportHud,
    ActiveStudioSlotId::ProjectHealthHeatmap,
    ActiveStudioSlotId::BounceQueueConsole,
];

const PERSPECTIVE_ARRANGEMENT_DOMAINS: &[DrawerDomainId] = &[
    DrawerDomainId::Arrangement,
    DrawerDomainId::SoundDesign,
    DrawerDomainId::SystemDiagnostics,
];

const PERSPECTIVE_MIXING_DOMAINS: &[DrawerDomainId] =
    &[DrawerDomainId::Mixing, DrawerDomainId::SystemDiagnostics];

const PERSPECTIVE_MASTERING_DOMAINS: &[DrawerDomainId] =
    &[DrawerDomainId::Mastering, DrawerDomainId::SystemDiagnostics];

const PERSPECTIVE_SCORING_DOMAINS: &[DrawerDomainId] = &[
    DrawerDomainId::Scoring,
    DrawerDomainId::Arrangement,
    DrawerDomainId::Mixing,
];

const PERSPECTIVE_LIVE_DOMAINS: &[DrawerDomainId] = &[
    DrawerDomainId::LivePerformance,
    DrawerDomainId::SoundDesign,
    DrawerDomainId::SystemDiagnostics,
];

const PERSPECTIVE_ARRANGEMENT_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::PianoRoll,
    ActiveStudioSlotId::SoundLibrary,
    ActiveStudioSlotId::ExpressionMap,
    ActiveStudioSlotId::GuitarTab,
    ActiveStudioSlotId::Polyrhythm,
    ActiveStudioSlotId::AcousticDrum,
    ActiveStudioSlotId::DrumTrigger,
    ActiveStudioSlotId::ElectricPiano,
    ActiveStudioSlotId::TonewheelOrgan,
    ActiveStudioSlotId::AnalogFilterbank,
    ActiveStudioSlotId::GranularMorph,
    ActiveStudioSlotId::FmAdditive,
    ActiveStudioSlotId::PhysicalModel,
    ActiveStudioSlotId::ModularRack,
    ActiveStudioSlotId::Vocoder,
];

const PERSPECTIVE_MIXING_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::Mixer,
    ActiveStudioSlotId::Whitebox,
    ActiveStudioSlotId::ControlRoom,
    ActiveStudioSlotId::TapeConsole,
    ActiveStudioSlotId::SpatialReverb,
    ActiveStudioSlotId::SpectralDynamics,
    ActiveStudioSlotId::MultitapModFx,
    ActiveStudioSlotId::MultibandSaturator,
    ActiveStudioSlotId::VocalPitchHarmony,
    ActiveStudioSlotId::ProjectHealthHeatmap,
];

const PERSPECTIVE_MASTERING_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::MasteringSuite,
    ActiveStudioSlotId::BroadcastLoudness,
    ActiveStudioSlotId::ControlRoom,
    ActiveStudioSlotId::PerfExportHud,
    ActiveStudioSlotId::BounceQueueConsole,
];

const PERSPECTIVE_SCORING_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::FilmScoring,
    ActiveStudioSlotId::ExpressionMap,
    ActiveStudioSlotId::SpatialReverb,
    ActiveStudioSlotId::PhysicalModel,
    ActiveStudioSlotId::ControlRoom,
];

const PERSPECTIVE_LIVE_SLOTS: &[ActiveStudioSlotId] = &[
    ActiveStudioSlotId::SessionLauncher,
    ActiveStudioSlotId::DjStemDeck,
    ActiveStudioSlotId::ControlSurface,
    ActiveStudioSlotId::Vocoder,
    ActiveStudioSlotId::Polyrhythm,
    ActiveStudioSlotId::PerfExportHud,
];

impl PerspectiveRegistryPort for DefaultPerspectiveRegistry {
    fn perspective_spec(&self, id: CommercialPerspectiveId) -> PerspectiveSpec {
        match id {
            CommercialPerspectiveId::Arrangement => PerspectiveSpec {
                id,
                title_zh: id.display_name_zh(),
                short_label_zh: id.short_label_zh(),
                shortcut_hint: id.shortcut_hint(),
                default_sidebar: SidebarPolicy {
                    left_open: true,
                    right_open: true,
                    bottom_drawer_expanded: true,
                },
                primary_domain: DrawerDomainId::Arrangement,
                default_slot: ActiveStudioSlotId::PianoRoll,
                domains: PERSPECTIVE_ARRANGEMENT_DOMAINS,
                slots: PERSPECTIVE_ARRANGEMENT_SLOTS,
            },
            CommercialPerspectiveId::Mixing => PerspectiveSpec {
                id,
                title_zh: id.display_name_zh(),
                short_label_zh: id.short_label_zh(),
                shortcut_hint: id.shortcut_hint(),
                default_sidebar: SidebarPolicy {
                    left_open: false,
                    right_open: true,
                    bottom_drawer_expanded: true,
                },
                primary_domain: DrawerDomainId::Mixing,
                default_slot: ActiveStudioSlotId::Mixer,
                domains: PERSPECTIVE_MIXING_DOMAINS,
                slots: PERSPECTIVE_MIXING_SLOTS,
            },
            CommercialPerspectiveId::Mastering => PerspectiveSpec {
                id,
                title_zh: id.display_name_zh(),
                short_label_zh: id.short_label_zh(),
                shortcut_hint: id.shortcut_hint(),
                default_sidebar: SidebarPolicy {
                    left_open: false,
                    right_open: true,
                    bottom_drawer_expanded: true,
                },
                primary_domain: DrawerDomainId::Mastering,
                default_slot: ActiveStudioSlotId::MasteringSuite,
                domains: PERSPECTIVE_MASTERING_DOMAINS,
                slots: PERSPECTIVE_MASTERING_SLOTS,
            },
            CommercialPerspectiveId::Scoring => PerspectiveSpec {
                id,
                title_zh: id.display_name_zh(),
                short_label_zh: id.short_label_zh(),
                shortcut_hint: id.shortcut_hint(),
                default_sidebar: SidebarPolicy {
                    left_open: true,
                    right_open: true,
                    bottom_drawer_expanded: true,
                },
                primary_domain: DrawerDomainId::Scoring,
                default_slot: ActiveStudioSlotId::FilmScoring,
                domains: PERSPECTIVE_SCORING_DOMAINS,
                slots: PERSPECTIVE_SCORING_SLOTS,
            },
            CommercialPerspectiveId::LivePerformance => PerspectiveSpec {
                id,
                title_zh: id.display_name_zh(),
                short_label_zh: id.short_label_zh(),
                shortcut_hint: id.shortcut_hint(),
                default_sidebar: SidebarPolicy {
                    left_open: false,
                    right_open: false,
                    bottom_drawer_expanded: true,
                },
                primary_domain: DrawerDomainId::LivePerformance,
                default_slot: ActiveStudioSlotId::SessionLauncher,
                domains: PERSPECTIVE_LIVE_DOMAINS,
                slots: PERSPECTIVE_LIVE_SLOTS,
            },
        }
    }

    fn domain_studios(&self, domain: DrawerDomainId) -> &'static [ActiveStudioSlotId] {
        match domain {
            DrawerDomainId::Arrangement => DOMAIN_ARRANGEMENT_SLOTS,
            DrawerDomainId::SoundDesign => DOMAIN_SOUND_DESIGN_SLOTS,
            DrawerDomainId::Mixing => DOMAIN_MIXING_SLOTS,
            DrawerDomainId::Mastering => DOMAIN_MASTERING_SLOTS,
            DrawerDomainId::Scoring => DOMAIN_SCORING_SLOTS,
            DrawerDomainId::LivePerformance => DOMAIN_LIVE_SLOTS,
            DrawerDomainId::SystemDiagnostics => DOMAIN_SYSTEM_DIAGNOSTICS_SLOTS,
        }
    }

    fn studio_descriptor(&self, slot: ActiveStudioSlotId) -> StudioDescriptor {
        match slot {
            ActiveStudioSlotId::PianoRoll => StudioDescriptor {
                slot,
                title_zh: "钢琴卷帘",
                short_label_zh: "钢琴卷帘",
                pinyin_initials: "gqjl",
                primary_domain: DrawerDomainId::Arrangement,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1450,
            },
            ActiveStudioSlotId::Mixer => StudioDescriptor {
                slot,
                title_zh: "混音台",
                short_label_zh: "混音台",
                pinyin_initials: "hxt",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1500,
            },
            ActiveStudioSlotId::Whitebox => StudioDescriptor {
                slot,
                title_zh: "白盒参数",
                short_label_zh: "白盒参数",
                pinyin_initials: "bhcs",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1200,
            },
            ActiveStudioSlotId::SoundLibrary => StudioDescriptor {
                slot,
                title_zh: "音色库试听",
                short_label_zh: "音色库",
                pinyin_initials: "yskst",
                primary_domain: DrawerDomainId::Arrangement,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1250,
            },
            ActiveStudioSlotId::ExpressionMap => StudioDescriptor {
                slot,
                title_zh: "演奏法映射",
                short_label_zh: "演奏法",
                pinyin_initials: "yzfys",
                primary_domain: DrawerDomainId::Arrangement,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1300,
            },
            ActiveStudioSlotId::GuitarTab => StudioDescriptor {
                slot,
                title_zh: "吉他指板六线谱",
                short_label_zh: "吉他指板",
                pinyin_initials: "jtzblxp",
                primary_domain: DrawerDomainId::Arrangement,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1400,
            },
            ActiveStudioSlotId::Polyrhythm => StudioDescriptor {
                slot,
                title_zh: "复节奏算法作曲",
                short_label_zh: "复节奏",
                pinyin_initials: "fjzsfzq",
                primary_domain: DrawerDomainId::Arrangement,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1320,
            },
            ActiveStudioSlotId::AcousticDrum => StudioDescriptor {
                slot,
                title_zh: "原声鼓腔",
                short_label_zh: "原声鼓",
                pinyin_initials: "ysgq",
                primary_domain: DrawerDomainId::Arrangement,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1360,
            },
            ActiveStudioSlotId::DrumTrigger => StudioDescriptor {
                slot,
                title_zh: "鼓瞬态替换",
                short_label_zh: "鼓替换",
                pinyin_initials: "gstth",
                primary_domain: DrawerDomainId::Arrangement,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1280,
            },
            ActiveStudioSlotId::ElectricPiano => StudioDescriptor {
                slot,
                title_zh: "机电电钢",
                short_label_zh: "机电电钢",
                pinyin_initials: "jddg",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1320,
            },
            ActiveStudioSlotId::TonewheelOrgan => StudioDescriptor {
                slot,
                title_zh: "音轮风琴",
                short_label_zh: "音轮风琴",
                pinyin_initials: "ylfq",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1340,
            },
            ActiveStudioSlotId::AnalogFilterbank => StudioDescriptor {
                slot,
                title_zh: "模拟滤波组",
                short_label_zh: "模拟滤波",
                pinyin_initials: "mnlbz",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1300,
            },
            ActiveStudioSlotId::GranularMorph => StudioDescriptor {
                slot,
                title_zh: "粒子波表变形",
                short_label_zh: "粒子波表",
                pinyin_initials: "lzbbbx",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1420,
            },
            ActiveStudioSlotId::FmAdditive => StudioDescriptor {
                slot,
                title_zh: "调频与加性合成",
                short_label_zh: "调频合成",
                pinyin_initials: "tpyjxhc",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1440,
            },
            ActiveStudioSlotId::PhysicalModel => StudioDescriptor {
                slot,
                title_zh: "物理建模乐器",
                short_label_zh: "物理建模",
                pinyin_initials: "wljmyq",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1360,
            },
            ActiveStudioSlotId::ModularRack => StudioDescriptor {
                slot,
                title_zh: "模块化机架",
                short_label_zh: "模块化机架",
                pinyin_initials: "mkhjj",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1520,
            },
            ActiveStudioSlotId::Vocoder => StudioDescriptor {
                slot,
                title_zh: "声码器",
                short_label_zh: "声码器",
                pinyin_initials: "smq",
                primary_domain: DrawerDomainId::SoundDesign,
                primary_perspective: CommercialPerspectiveId::Arrangement,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1320,
            },
            ActiveStudioSlotId::TapeConsole => StudioDescriptor {
                slot,
                title_zh: "模拟磁带控台",
                short_label_zh: "磁带控台",
                pinyin_initials: "mncdkt",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1400,
            },
            ActiveStudioSlotId::SpatialReverb => StudioDescriptor {
                slot,
                title_zh: "空间混响声学",
                short_label_zh: "空间混响",
                pinyin_initials: "kjhxsx",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1460,
            },
            ActiveStudioSlotId::SpectralDynamics => StudioDescriptor {
                slot,
                title_zh: "频谱动态与瞬态",
                short_label_zh: "频谱动态",
                pinyin_initials: "ppdtyst",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1440,
            },
            ActiveStudioSlotId::MultitapModFx => StudioDescriptor {
                slot,
                title_zh: "多抽头延迟调制",
                short_label_zh: "多抽头延迟",
                pinyin_initials: "dctyctz",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1380,
            },
            ActiveStudioSlotId::MultibandSaturator => StudioDescriptor {
                slot,
                title_zh: "多段谐波饱和",
                short_label_zh: "多段饱和",
                pinyin_initials: "ddxbbh",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1360,
            },
            ActiveStudioSlotId::VocalPitchHarmony => StudioDescriptor {
                slot,
                title_zh: "人声修音和声",
                short_label_zh: "人声修音",
                pinyin_initials: "rsxyhs",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1480,
            },
            ActiveStudioSlotId::ControlRoom => StudioDescriptor {
                slot,
                title_zh: "控制室监听",
                short_label_zh: "控制室",
                pinyin_initials: "kzsjt",
                primary_domain: DrawerDomainId::Mixing,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1340,
            },
            ActiveStudioSlotId::BroadcastLoudness => StudioDescriptor {
                slot,
                title_zh: "广播响度质检",
                short_label_zh: "广播响度",
                pinyin_initials: "gbxdzj",
                primary_domain: DrawerDomainId::Mastering,
                primary_perspective: CommercialPerspectiveId::Mastering,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1380,
            },
            ActiveStudioSlotId::MasteringSuite => StudioDescriptor {
                slot,
                title_zh: "母带套件",
                short_label_zh: "母带套件",
                pinyin_initials: "mdtj",
                primary_domain: DrawerDomainId::Mastering,
                primary_perspective: CommercialPerspectiveId::Mastering,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1420,
            },
            ActiveStudioSlotId::FilmScoring => StudioDescriptor {
                slot,
                title_zh: "影视配乐时间码",
                short_label_zh: "影视配乐",
                pinyin_initials: "ysplsjm",
                primary_domain: DrawerDomainId::Scoring,
                primary_perspective: CommercialPerspectiveId::Scoring,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1420,
            },
            ActiveStudioSlotId::SessionLauncher => StudioDescriptor {
                slot,
                title_zh: "现场片段发射",
                short_label_zh: "片段发射",
                pinyin_initials: "xcpdfs",
                primary_domain: DrawerDomainId::LivePerformance,
                primary_perspective: CommercialPerspectiveId::LivePerformance,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1460,
            },
            ActiveStudioSlotId::DjStemDeck => StudioDescriptor {
                slot,
                title_zh: "双碟分轨演出",
                short_label_zh: "分轨演出",
                pinyin_initials: "sdfgyc",
                primary_domain: DrawerDomainId::LivePerformance,
                primary_perspective: CommercialPerspectiveId::LivePerformance,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1440,
            },
            ActiveStudioSlotId::ControlSurface => StudioDescriptor {
                slot,
                title_zh: "硬件控台映射",
                short_label_zh: "硬件控台",
                pinyin_initials: "yjktys",
                primary_domain: DrawerDomainId::LivePerformance,
                primary_perspective: CommercialPerspectiveId::LivePerformance,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1300,
            },
            ActiveStudioSlotId::PerfExportHud => StudioDescriptor {
                slot,
                title_zh: "性能与导出监控",
                short_label_zh: "性能导出",
                pinyin_initials: "xnydcjk",
                primary_domain: DrawerDomainId::SystemDiagnostics,
                primary_perspective: CommercialPerspectiveId::Mastering,
                shared_across_perspectives: true,
                suggested_budget_primitives: 1180,
            },
            ActiveStudioSlotId::ProjectHealthHeatmap => StudioDescriptor {
                slot,
                title_zh: "工程健康热力图",
                short_label_zh: "工程健康",
                pinyin_initials: "gcjkrlt",
                primary_domain: DrawerDomainId::SystemDiagnostics,
                primary_perspective: CommercialPerspectiveId::Mixing,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1260,
            },
            ActiveStudioSlotId::BounceQueueConsole => StudioDescriptor {
                slot,
                title_zh: "离线并轨队列",
                short_label_zh: "并轨队列",
                pinyin_initials: "lxbgdl",
                primary_domain: DrawerDomainId::SystemDiagnostics,
                primary_perspective: CommercialPerspectiveId::Mastering,
                shared_across_perspectives: false,
                suggested_budget_primitives: 1220,
            },
        }
    }

    fn resolve_legacy_drawer_key(&self, legacy_key: u64) -> Option<ActiveStudioSlotId> {
        match legacy_key {
            0xD2A0_0009 => Some(ActiveStudioSlotId::SpatialReverb),
            0xD2A0_000E => Some(ActiveStudioSlotId::Mixer),
            0xD2A0_000F => Some(ActiveStudioSlotId::PerfExportHud),
            0xD2A0_0010 => Some(ActiveStudioSlotId::PianoRoll),
            0xD2A0_0011 => Some(ActiveStudioSlotId::PianoRoll),
            0xD2A0_0012 => Some(ActiveStudioSlotId::SoundLibrary),
            0xD2A0_0013 => Some(ActiveStudioSlotId::MasteringSuite),
            0xD2A0_0014 => Some(ActiveStudioSlotId::SoundLibrary),
            0xD2A0_0015 => Some(ActiveStudioSlotId::PerfExportHud),
            0xD2A0_0016 => Some(ActiveStudioSlotId::TapeConsole),
            0xD2A0_0017 => Some(ActiveStudioSlotId::ModularRack),
            0xD2A0_0018 => Some(ActiveStudioSlotId::Polyrhythm),
            0xD2A0_0019 => Some(ActiveStudioSlotId::GranularMorph),
            0xD2A0_001A => Some(ActiveStudioSlotId::SpatialReverb),
            0xD2A0_001B => Some(ActiveStudioSlotId::SpectralDynamics),
            0xD2A0_001C => Some(ActiveStudioSlotId::PhysicalModel),
            0xD2A0_001D => Some(ActiveStudioSlotId::MultitapModFx),
            0xD2A0_001E => Some(ActiveStudioSlotId::FmAdditive),
            0xD2A0_001F => Some(ActiveStudioSlotId::VocalPitchHarmony),
            0xD2A0_0020 => Some(ActiveStudioSlotId::DrumTrigger),
            0xD2A0_0021 => Some(ActiveStudioSlotId::DjStemDeck),
            0xD2A0_0022 => Some(ActiveStudioSlotId::MultibandSaturator),
            0xD2A0_0023 => Some(ActiveStudioSlotId::Vocoder),
            0xD2A0_0024 => Some(ActiveStudioSlotId::ElectricPiano),
            0xD2A0_0025 => Some(ActiveStudioSlotId::TonewheelOrgan),
            0xD2A0_0026 => Some(ActiveStudioSlotId::AnalogFilterbank),
            0xD2A0_0027 => Some(ActiveStudioSlotId::AcousticDrum),
            0xD2A0_0028 => Some(ActiveStudioSlotId::ControlSurface),
            0xD2A0_0029 => Some(ActiveStudioSlotId::BroadcastLoudness),
            0xD2A0_002A => Some(ActiveStudioSlotId::SessionLauncher),
            0xD2A0_002B => Some(ActiveStudioSlotId::GuitarTab),
            0xD2A0_002C => Some(ActiveStudioSlotId::ControlRoom),
            0xD2A0_002D => Some(ActiveStudioSlotId::SoundLibrary),
            0xD2A0_002E => Some(ActiveStudioSlotId::ExpressionMap),
            0xD2A0_002F => Some(ActiveStudioSlotId::FilmScoring),
            0xD2A0_0030 => Some(ActiveStudioSlotId::PianoRoll),
            0xD2A0_0031 => Some(ActiveStudioSlotId::SpatialReverb),
            _ => None,
        }
    }
}
