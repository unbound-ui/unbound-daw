use std::collections::BTreeSet;

use super::{
    StudioCategory, StudioId, StudioMetadata, StudioRegistry, StudioRegistryError,
    StudioThemeCompatibility, ViewportContract,
};

pub const BUILTIN_STUDIO_COUNT: usize = 65;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioCapabilityDeclaration {
    pub studio_id: &'static str,
    pub alias_ids: &'static [&'static str],
    pub dsp_node_kind: &'static str,
    pub extension_keys: &'static [&'static str],
    pub supports_realtime_dsp: bool,
    pub supports_offline_render: bool,
    pub supports_project_persistence: bool,
    pub max_draw2d_primitives: u32,
}

pub const WAVE2_STUDIO_CAPABILITIES: [StudioCapabilityDeclaration; 3] = [
    StudioCapabilityDeclaration {
        studio_id: "amp_pedalboard_studio",
        alias_ids: &["amp_pedalboard"],
        dsp_node_kind: "fx.amp_pedalboard_studio",
        extension_keys: &["amp_pedalboard_v1"],
        supports_realtime_dsp: true,
        supports_offline_render: true,
        supports_project_persistence: true,
        max_draw2d_primitives: 2400,
    },
    StudioCapabilityDeclaration {
        studio_id: "foley_sound_design_studio",
        alias_ids: &["foley_studio"],
        dsp_node_kind: "fx.foley_impact_engine",
        extension_keys: &["foley_studio_v1"],
        supports_realtime_dsp: true,
        supports_offline_render: true,
        supports_project_persistence: true,
        max_draw2d_primitives: 2400,
    },
    StudioCapabilityDeclaration {
        studio_id: "collab_review_studio",
        alias_ids: &["collab_review"],
        dsp_node_kind: "fx.ab_mix_compare",
        extension_keys: &["project_alternatives_v1", "session_review_v1"],
        supports_realtime_dsp: true,
        supports_offline_render: true,
        supports_project_persistence: true,
        max_draw2d_primitives: 2400,
    },
];

#[must_use]
pub fn lookup_wave2_studio_capability(id_or_alias: &str) -> Option<StudioCapabilityDeclaration> {
    let normalized = id_or_alias.trim();
    if normalized.is_empty() {
        return None;
    }
    WAVE2_STUDIO_CAPABILITIES
        .iter()
        .copied()
        .find(|cap| cap.studio_id == normalized || cap.alias_ids.contains(&normalized))
}

#[must_use]
pub fn is_valid_dsp_node_kind(kind: &str) -> bool {
    let Some((namespace, slug)) = kind.split_once('.') else {
        return false;
    };
    if slug.is_empty() || slug.contains('.') {
        return false;
    }
    let valid_namespace = matches!(namespace, "fx" | "synth" | "drum" | "inst");
    if !valid_namespace {
        return false;
    }
    slug.bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

struct BuiltinSpec {
    id: &'static str,
    display_name_zh: &'static str,
    short_name_zh: &'static str,
    subtitle_zh: &'static str,
    category: StudioCategory,
    tags: &'static [&'static str],
    min_w: u32,
    min_h: u32,
    rec_w: u32,
    rec_h: u32,
    dsp_node_kind: Option<&'static str>,
}

const BUILTIN_SPECS: [BuiltinSpec; BUILTIN_STUDIO_COUNT] = [
    BuiltinSpec {
        id: "spatial_reverb_studio",
        display_name_zh: "空间混响工作室",
        short_name_zh: "空间混响",
        subtitle_zh: "三维声场房间建模、脉冲响应合成与早期反射定位",
        category: StudioCategory::SpatialAndReverb,
        tags: &["混响", "空间", "声场", "reverb", "spatial"],
        min_w: 960,
        min_h: 480,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: Some("fx.reverb_suite"),
    },
    BuiltinSpec {
        id: "modular_studio",
        display_name_zh: "模块化合成工作室",
        short_name_zh: "模块化",
        subtitle_zh: "自由跳线机架、控制电压路由与示波监测",
        category: StudioCategory::Synthesis,
        tags: &["模块化", "合成器", "跳线", "modular", "cv"],
        min_w: 960,
        min_h: 480,
        rec_w: 1440,
        rec_h: 860,
        dsp_node_kind: Some("synth.poly"),
    },
    BuiltinSpec {
        id: "tape_console_studio",
        display_name_zh: "磁带控台工作室",
        short_name_zh: "磁带控台",
        subtitle_zh: "模拟磁带饱和校准、母线串音与走带控制",
        category: StudioCategory::MixingAndConsole,
        tags: &["磁带", "控台", "模拟", "tape", "console"],
        min_w: 960,
        min_h: 520,
        rec_w: 1600,
        rec_h: 860,
        dsp_node_kind: Some("fx.tape_console_studio"),
    },
    BuiltinSpec {
        id: "polyrhythm_studio",
        display_name_zh: "复节奏生成工作室",
        short_name_zh: "复节奏",
        subtitle_zh: "欧几里得节奏轮盘、马尔可夫变奏与多轨步进",
        category: StudioCategory::MidiAndSequencing,
        tags: &["复节奏", "音序", "欧几里得", "polyrhythm", "midi"],
        min_w: 960,
        min_h: 520,
        rec_w: 1600,
        rec_h: 860,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "granular_morph_studio",
        display_name_zh: "粒子变形工作室",
        short_name_zh: "粒子变形",
        subtitle_zh: "颗粒云形态扫描、波表插值与调制矩阵",
        category: StudioCategory::Synthesis,
        tags: &["粒子", "波表", "变形", "granular", "wavetable"],
        min_w: 960,
        min_h: 520,
        rec_w: 1600,
        rec_h: 860,
        dsp_node_kind: Some("synth.granular_morph"),
    },
    BuiltinSpec {
        id: "spectral_dynamics_studio",
        display_name_zh: "频谱动态工作室",
        short_name_zh: "频谱动态",
        subtitle_zh: "实时共振抑制、瞬态整形与动态均衡",
        category: StudioCategory::DynamicsAndMastering,
        tags: &["频谱", "动态", "均衡", "spectral", "dynamics"],
        min_w: 960,
        min_h: 540,
        rec_w: 1600,
        rec_h: 960,
        dsp_node_kind: Some("fx.spectral_dynamics_studio"),
    },
    BuiltinSpec {
        id: "physical_model_studio",
        display_name_zh: "物理建模工作室",
        short_name_zh: "物理建模",
        subtitle_zh: "波导弦体激励器、模态共鸣腔与阻尼雕塑",
        category: StudioCategory::Synthesis,
        tags: &["物理建模", "共鸣", "弦乐", "physical", "modal"],
        min_w: 960,
        min_h: 520,
        rec_w: 1600,
        rec_h: 860,
        dsp_node_kind: Some("synth.phys_model_studio"),
    },
    BuiltinSpec {
        id: "modfx_studio",
        display_name_zh: "多抽头调制效果工作室",
        short_name_zh: "调制效果",
        subtitle_zh: "模拟斗链延迟、多抽头节拍同步与空间合唱",
        category: StudioCategory::EffectsAndModulation,
        tags: &["延迟", "调制", "合唱", "delay", "modfx"],
        min_w: 960,
        min_h: 500,
        rec_w: 1280,
        rec_h: 800,
        dsp_node_kind: Some("fx.multitap_bbd_mod"),
    },
    BuiltinSpec {
        id: "fm_additive_studio",
        display_name_zh: "调频加法合成工作室",
        short_name_zh: "调频加法",
        subtitle_zh: "多算子调频矩阵、谐波重合成与多段包络",
        category: StudioCategory::Synthesis,
        tags: &["调频", "加法", "谐波", "fm", "additive"],
        min_w: 960,
        min_h: 520,
        rec_w: 1640,
        rec_h: 860,
        dsp_node_kind: Some("synth.fm_additive_studio"),
    },
    BuiltinSpec {
        id: "vocal_pitch_harmony_studio",
        display_name_zh: "人声修音与和声工作室",
        short_name_zh: "人声和声",
        subtitle_zh: "音高气泡编辑、共振峰保真与多声部和声对齐",
        category: StudioCategory::VocalAndHarmony,
        tags: &["人声", "修音", "和声", "vocal", "pitch"],
        min_w: 960,
        min_h: 560,
        rec_w: 1600,
        rec_h: 1040,
        dsp_node_kind: Some("fx.vocal_pitch_harmony_studio"),
    },
    BuiltinSpec {
        id: "drum_trigger_studio",
        display_name_zh: "鼓触发替换工作室",
        short_name_zh: "鼓触发器",
        subtitle_zh: "瞬态检测阈值、多层采样叠层与相位对齐",
        category: StudioCategory::SamplingAndDrums,
        tags: &["鼓组", "触发", "替换", "drum", "trigger"],
        min_w: 960,
        min_h: 500,
        rec_w: 1280,
        rec_h: 800,
        dsp_node_kind: Some("fx.drum_trigger_studio"),
    },
    BuiltinSpec {
        id: "dj_stem_studio",
        display_name_zh: "分轨混音打碟工作室",
        short_name_zh: "分轨打碟",
        subtitle_zh: "双盘节拍同步、四轨分离混音与调性匹配",
        category: StudioCategory::ControlAndPerformance,
        tags: &["打碟", "分轨", "混音", "dj", "stem"],
        min_w: 960,
        min_h: 560,
        rec_w: 1640,
        rec_h: 1080,
        dsp_node_kind: Some("fx.dj_stem_studio"),
    },
    BuiltinSpec {
        id: "multiband_saturator_studio",
        display_name_zh: "多段饱和激励工作室",
        short_name_zh: "多段饱和",
        subtitle_zh: "四段抗混叠饱和拓扑、电子管染色与谐波激励",
        category: StudioCategory::DynamicsAndMastering,
        tags: &["饱和", "多段", "谐波", "saturator", "exciter"],
        min_w: 960,
        min_h: 540,
        rec_w: 1600,
        rec_h: 960,
        dsp_node_kind: Some("fx.multiband_saturator_studio"),
    },
    BuiltinSpec {
        id: "vocoder_studio",
        display_name_zh: "声码器与谈话盒工作室",
        short_name_zh: "声码器",
        subtitle_zh: "多频段载波滤波组、清浊音跟随与谈话盒塑形",
        category: StudioCategory::VocalAndHarmony,
        tags: &["声码器", "谈话盒", "滤波", "vocoder", "talkbox"],
        min_w: 960,
        min_h: 560,
        rec_w: 1600,
        rec_h: 1040,
        dsp_node_kind: Some("fx.channel_vocoder_studio"),
    },
    BuiltinSpec {
        id: "electric_piano_studio",
        display_name_zh: "电钢琴音色工作室",
        short_name_zh: "电钢琴",
        subtitle_zh: "音叉拾音力学建模、拨片硬度与立体声震音",
        category: StudioCategory::Synthesis,
        tags: &["电钢琴", "键盘", "复古", "epiano", "keys"],
        min_w: 960,
        min_h: 520,
        rec_w: 1280,
        rec_h: 920,
        dsp_node_kind: Some("synth.electric_piano_studio"),
    },
    BuiltinSpec {
        id: "tonewheel_organ_studio",
        display_name_zh: "音轮风琴与旋转箱工作室",
        short_name_zh: "音轮风琴",
        subtitle_zh: "九拉杆音栓配置、键盘击键噪声与多普勒旋转箱",
        category: StudioCategory::Synthesis,
        tags: &["风琴", "拉杆", "旋转箱", "organ", "rotary"],
        min_w: 960,
        min_h: 540,
        rec_w: 1280,
        rec_h: 1000,
        dsp_node_kind: Some("synth.tonewheel_organ_studio"),
    },
    BuiltinSpec {
        id: "analog_filterbank_studio",
        display_name_zh: "模拟滤波器组工作室",
        short_name_zh: "模拟滤波",
        subtitle_zh: "多阶梯形滤波拓扑、自激共振曲线与包络跟随",
        category: StudioCategory::EffectsAndModulation,
        tags: &["滤波", "模拟", "共振", "filterbank", "analog"],
        min_w: 960,
        min_h: 540,
        rec_w: 1280,
        rec_h: 1020,
        dsp_node_kind: Some("fx.analog_filterbank_studio"),
    },
    BuiltinSpec {
        id: "acoustic_drum_studio",
        display_name_zh: "原声鼓腔与串音工作室",
        short_name_zh: "原声鼓腔",
        subtitle_zh: "多话筒摆位、房间串音矩阵与鼓腔张力调校",
        category: StudioCategory::SamplingAndDrums,
        tags: &["原声鼓", "串音", "打击乐", "drums", "acoustic"],
        min_w: 960,
        min_h: 540,
        rec_w: 1600,
        rec_h: 960,
        dsp_node_kind: Some("synth.acoustic_drum_studio"),
    },
    BuiltinSpec {
        id: "control_surface_studio",
        display_name_zh: "硬件控台与映射工作室",
        short_name_zh: "硬件控台",
        subtitle_zh: "八通道电动推子甲板、软接管防回环与映射矩阵",
        category: StudioCategory::ControlAndPerformance,
        tags: &["硬件", "控台", "推子", "midi", "surface"],
        min_w: 960,
        min_h: 540,
        rec_w: 1280,
        rec_h: 1040,
        dsp_node_kind: Some("fx.control_surface_takeover"),
    },
    BuiltinSpec {
        id: "amp_pedalboard_studio",
        display_name_zh: "吉他音箱与效果链工作室",
        short_name_zh: "吉他音箱",
        subtitle_zh: "单块效果踏板串并联、前级箱头与箱体脉冲卷积",
        category: StudioCategory::EffectsAndModulation,
        tags: &[
            "吉他",
            "音箱",
            "踏板",
            "箱体卷积",
            "双麦摆位",
            "amp",
            "pedalboard",
            "cab_convolver",
        ],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 820,
        dsp_node_kind: Some("fx.amp_pedalboard_studio"),
    },
    BuiltinSpec {
        id: "mastering_rack_studio",
        display_name_zh: "母带处理机架工作室",
        short_name_zh: "母带机架",
        subtitle_zh: "线性相位均衡、多段压缩、真峰值限幅与响度表",
        category: StudioCategory::DynamicsAndMastering,
        tags: &["母带", "限幅", "响度", "mastering", "lufs"],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: Some("fx.soft_limiter"),
    },
    BuiltinSpec {
        id: "sampler_matrix_studio",
        display_name_zh: "采样矩阵与切片工作室",
        short_name_zh: "采样矩阵",
        subtitle_zh: "力度分层映射、轮循采样与切片止音编组",
        category: StudioCategory::SamplingAndDrums,
        tags: &["采样器", "切片", "矩阵", "sampler", "zones"],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "convolution_ir_studio",
        display_name_zh: "脉冲卷积设计工作室",
        short_name_zh: "脉冲卷积",
        subtitle_zh: "分区卷积引擎、包络裁剪与混响尾音瀑布图",
        category: StudioCategory::SpatialAndReverb,
        tags: &["卷积", "脉冲", "混响", "convolution", "ir"],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 800,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "ambisonics_dome_studio",
        display_name_zh: "全景声球幕定位工作室",
        short_name_zh: "全景声球幕",
        subtitle_zh: "高阶全景声编码、双耳渲染与扬声器阵列解码",
        category: StudioCategory::SpatialAndReverb,
        tags: &["全景声", "双耳", "环绕", "ambisonics", "binaural"],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "surround_matrix_studio",
        display_name_zh: "多声道环绕矩阵工作室",
        short_name_zh: "环绕矩阵",
        subtitle_zh: "多声道声像轨迹、低频效果管理与缩混监听",
        category: StudioCategory::SpatialAndReverb,
        tags: &["环绕声", "多声道", "缩混", "surround", "panning"],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 800,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "console_bus_studio",
        display_name_zh: "大控台母线通道工作室",
        short_name_zh: "母线通道",
        subtitle_zh: "英式通道条、模拟变压器驱动与分组母线压缩",
        category: StudioCategory::MixingAndConsole,
        tags: &["通道条", "母线", "混音", "console", "bus"],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "control_room_monitor_studio",
        display_name_zh: "控制室监听切换工作室",
        short_name_zh: "监听控制室",
        subtitle_zh: "多对音箱切换、耳机返听路由与参考音轨对比",
        category: StudioCategory::MixingAndConsole,
        tags: &["监听", "控制室", "参考", "monitor", "cue"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "headphone_crossfeed_studio",
        display_name_zh: "耳机声场校准工作室",
        short_name_zh: "耳机校准",
        subtitle_zh: "耳机交叉馈送、虚拟监听房间与频响补偿曲线",
        category: StudioCategory::MixingAndConsole,
        tags: &["耳机", "交叉馈送", "校准", "headphone", "crossfeed"],
        min_w: 840,
        min_h: 440,
        rec_w: 1280,
        rec_h: 740,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "foley_sound_design_studio",
        display_name_zh: "影视拟音分层工作室",
        short_name_zh: "影视拟音",
        subtitle_zh: "多图层撞击合成、时间码对齐与分类命名批处理",
        category: StudioCategory::SoundDesignAndFoley,
        tags: &[
            "拟音",
            "影视",
            "音效",
            "变体矩阵",
            "亚低频冲击",
            "foley",
            "foley_studio",
            "sfx",
            "ucs",
        ],
        min_w: 960,
        min_h: 500,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: Some("fx.foley_impact_engine"),
    },
    BuiltinSpec {
        id: "film_cue_conformer_studio",
        display_name_zh: "影视配乐对轨工作室",
        short_name_zh: "配乐对轨",
        subtitle_zh: "打击点求解、场记时间码尺与镜头变动自动适配",
        category: StudioCategory::SoundDesignAndFoley,
        tags: &["影视", "时间码", "打击点", "film", "cue"],
        min_w: 960,
        min_h: 500,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "adaptive_game_audio_studio",
        display_name_zh: "互动游戏配乐工作室",
        short_name_zh: "互动配乐",
        subtitle_zh: "状态机过渡图谱、实时参数曲线与段落无缝跳转",
        category: StudioCategory::SoundDesignAndFoley,
        tags: &["游戏音频", "互动", "状态机", "adaptive", "rtpc"],
        min_w: 960,
        min_h: 500,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "notation_score_studio",
        display_name_zh: "五线谱总谱编辑工作室",
        short_name_zh: "总谱编辑",
        subtitle_zh: "多声部排谱、表情记号工具箱与矢量乐谱导出",
        category: StudioCategory::NotationAndTheory,
        tags: &["乐谱", "五线谱", "排版", "notation", "score"],
        min_w: 960,
        min_h: 500,
        rec_w: 1440,
        rec_h: 860,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "microtonal_tuning_studio",
        display_name_zh: "微分音律制工作室",
        short_name_zh: "微分音律",
        subtitle_zh: "自定义音分轮盘、律制文件导入与等程键盘映射",
        category: StudioCategory::NotationAndTheory,
        tags: &["微分音", "律制", "音分", "microtonal", "tuning"],
        min_w: 920,
        min_h: 480,
        rec_w: 1360,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "harmony_assistant_studio",
        display_name_zh: "和声进行编配工作室",
        short_name_zh: "和声编配",
        subtitle_zh: "调式和弦推演、声部连接优化与色彩替代理念",
        category: StudioCategory::NotationAndTheory,
        tags: &["和声", "和弦", "乐理", "harmony", "chord"],
        min_w: 880,
        min_h: 460,
        rec_w: 1320,
        rec_h: 780,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "guitar_fretboard_studio",
        display_name_zh: "吉他指板与六线谱工作室",
        short_name_zh: "吉他指板",
        subtitle_zh: "智能把位指法推算、扫弦奏法与六线谱联动",
        category: StudioCategory::NotationAndTheory,
        tags: &["吉他", "指板", "六线谱", "guitar", "tab"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 800,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "expression_map_studio",
        display_name_zh: "管弦奏法映射工作室",
        short_name_zh: "奏法映射",
        subtitle_zh: "键位切换编译、表情通道曲线与管弦乐库映射",
        category: StudioCategory::MidiAndSequencing,
        tags: &["奏法", "管弦", "表情", "expression", "articulation"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "session_clip_launcher_studio",
        display_name_zh: "现场片段触发工作室",
        short_name_zh: "片段触发",
        subtitle_zh: "场景矩阵编排、量化发射引擎与实时编曲录制",
        category: StudioCategory::ControlAndPerformance,
        tags: &["现场", "片段", "场景", "session", "launcher"],
        min_w: 960,
        min_h: 500,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "step_sequencer_studio",
        display_name_zh: "多轨步进音序工作室",
        short_name_zh: "步进音序",
        subtitle_zh: "概率触发、棘轮连击、摇摆律动与子参数通道",
        category: StudioCategory::MidiAndSequencing,
        tags: &["步进", "音序器", "鼓机", "sequencer", "steps"],
        min_w: 880,
        min_h: 460,
        rec_w: 1360,
        rec_h: 780,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "midi_fx_rack_studio",
        display_name_zh: "音符效果链工作室",
        short_name_zh: "音符效果",
        subtitle_zh: "琶音器、音阶锁定、和弦生成与力度塑形链",
        category: StudioCategory::MidiAndSequencing,
        tags: &["琶音", "音阶", "音符", "midi_fx", "arp"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "groove_pool_studio",
        display_name_zh: "律动模板提取工作室",
        short_name_zh: "律动模板",
        subtitle_zh: "音频微时值提取、力度曲线量化与律动库管理",
        category: StudioCategory::MidiAndSequencing,
        tags: &["律动", "量化", "摇摆", "groove", "quantize"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "mpe_expression_studio",
        display_name_zh: "多维表情演奏工作室",
        short_name_zh: "多维表情",
        subtitle_zh: "单音弯音、触后压力与纵轴滑音精细曲线编辑",
        category: StudioCategory::ControlAndPerformance,
        tags: &["多维表情", "触后", "弯音", "mpe", "expression"],
        min_w: 920,
        min_h: 480,
        rec_w: 1360,
        rec_h: 800,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "vocal_choir_stage_studio",
        display_name_zh: "合唱声场舞台工作室",
        short_name_zh: "合唱舞台",
        subtitle_zh: "多人声部摆位、微音高散射与混响深度分层",
        category: StudioCategory::VocalAndHarmony,
        tags: &["合唱", "声部", "舞台", "choir", "ensemble"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "deesser_sibilance_studio",
        display_name_zh: "齿音抑制精修工作室",
        short_name_zh: "齿音精修",
        subtitle_zh: "高频齿音分离监听、动态衰减与气声保护",
        category: StudioCategory::VocalAndHarmony,
        tags: &["齿音", "人声", "动态", "deesser", "sibilance"],
        min_w: 840,
        min_h: 420,
        rec_w: 1280,
        rec_h: 740,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "broadcast_loudness_studio",
        display_name_zh: "广电响度合规工作室",
        short_name_zh: "响度合规",
        subtitle_zh: "响度雷达监测、真峰值限制与流媒体交付校验",
        category: StudioCategory::DynamicsAndMastering,
        tags: &["响度", "广电", "雷达", "loudness", "ebu"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "transient_shaper_studio",
        display_name_zh: "多段瞬态整形工作室",
        short_name_zh: "瞬态整形",
        subtitle_zh: "起音冲击增强、尾音延展控制与频段分频整形",
        category: StudioCategory::DynamicsAndMastering,
        tags: &["瞬态", "起音", "打击感", "transient", "shaper"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: Some("fx.transient_shaper"),
    },
    BuiltinSpec {
        id: "mid_side_eq_studio",
        display_name_zh: "中侧立体声均衡工作室",
        short_name_zh: "中侧均衡",
        subtitle_zh: "中置与侧翼独立频段雕刻、相位相关度监测",
        category: StudioCategory::DynamicsAndMastering,
        tags: &["中侧", "均衡", "立体声", "mid_side", "eq"],
        min_w: 880,
        min_h: 440,
        rec_w: 1320,
        rec_h: 760,
        dsp_node_kind: Some("fx.mid_side_eq"),
    },
    BuiltinSpec {
        id: "multiband_comp_studio",
        display_name_zh: "多段动态压缩工作室",
        short_name_zh: "多段压缩",
        subtitle_zh: "林克维茨分频、向上向下压缩与增益衰减历史",
        category: StudioCategory::DynamicsAndMastering,
        tags: &["压缩", "多段", "母带", "multiband", "compressor"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 820,
        dsp_node_kind: Some("fx.multiband_comp"),
    },
    BuiltinSpec {
        id: "sidechain_ducking_studio",
        display_name_zh: "侧链闪避路由工作室",
        short_name_zh: "侧链路由",
        subtitle_zh: "跨轨侧链触发矩阵、节奏包络闪避与频段避让",
        category: StudioCategory::MixingAndConsole,
        tags: &["侧链", "闪避", "路由", "sidechain", "ducking"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "automix_assistant_studio",
        display_name_zh: "智能自动混音工作室",
        short_name_zh: "自动混音",
        subtitle_zh: "频谱掩蔽诊断、轨道响度平衡与差异对比审听",
        category: StudioCategory::MixingAndConsole,
        tags: &["自动混音", "掩蔽", "平衡", "automix", "balance"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "wavetable_designer_studio",
        display_name_zh: "波表帧绘制工作室",
        short_name_zh: "波表绘制",
        subtitle_zh: "三维波形帧编辑、谐波绘制与频谱形态变形",
        category: StudioCategory::Synthesis,
        tags: &["波表", "合成器", "波形", "wavetable", "osc"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 820,
        dsp_node_kind: Some("synth.wavetable"),
    },
    BuiltinSpec {
        id: "subtractive_analog_studio",
        display_name_zh: "经典减法模拟合成工作室",
        short_name_zh: "减法合成",
        subtitle_zh: "双振荡器失谐、模拟漂移建模与梯形低通滤波",
        category: StudioCategory::Synthesis,
        tags: &["减法", "模拟", "振荡器", "subtractive", "analog"],
        min_w: 880,
        min_h: 460,
        rec_w: 1320,
        rec_h: 780,
        dsp_node_kind: Some("synth.lead"),
    },
    BuiltinSpec {
        id: "sub_bass_sculptor_studio",
        display_name_zh: "超低频贝斯雕塑工作室",
        short_name_zh: "低频雕塑",
        subtitle_zh: "纯正弦基频锁定、相位对齐泛音与单声道低切",
        category: StudioCategory::Synthesis,
        tags: &["贝斯", "低频", "合成", "bass", "sub"],
        min_w: 840,
        min_h: 440,
        rec_w: 1280,
        rec_h: 740,
        dsp_node_kind: Some("synth.bass"),
    },
    BuiltinSpec {
        id: "drum_synthesizer_studio",
        display_name_zh: "电子鼓合成设计工作室",
        short_name_zh: "电子鼓合成",
        subtitle_zh: "底鼓音高扫频、噪声军鼓调制与金属擦片谐振",
        category: StudioCategory::SamplingAndDrums,
        tags: &["电子鼓", "鼓机", "打击乐", "drum_synth", "percussion"],
        min_w: 900,
        min_h: 460,
        rec_w: 1360,
        rec_h: 800,
        dsp_node_kind: Some("synth.drum_designer"),
    },
    BuiltinSpec {
        id: "autosampler_loop_studio",
        display_name_zh: "自动采样与循环点工作室",
        short_name_zh: "自动采样",
        subtitle_zh: "无缝循环交叉淡化、键区自动映射与采样导出",
        category: StudioCategory::SamplingAndDrums,
        tags: &["自动采样", "循环点", "键区", "autosampler", "loop"],
        min_w: 920,
        min_h: 480,
        rec_w: 1400,
        rec_h: 820,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "lofi_bitcrusher_studio",
        display_name_zh: "复古降采样质感工作室",
        short_name_zh: "复古降采样",
        subtitle_zh: "位深量化、采样率折返滤波与黑胶底噪叠加",
        category: StudioCategory::EffectsAndModulation,
        tags: &["复古", "降采样", "失真", "lofi", "bitcrusher"],
        min_w: 820,
        min_h: 420,
        rec_w: 1240,
        rec_h: 720,
        dsp_node_kind: Some("fx.lofi_bitcrusher"),
    },
    BuiltinSpec {
        id: "phaser_flanger_studio",
        display_name_zh: "移相与镶边调制工作室",
        short_name_zh: "移相镶边",
        subtitle_zh: "全通级联陷波、零穿镶边反馈与立体声相位偏移",
        category: StudioCategory::EffectsAndModulation,
        tags: &["移相", "镶边", "调制", "phaser", "flanger"],
        min_w: 840,
        min_h: 420,
        rec_w: 1280,
        rec_h: 740,
        dsp_node_kind: Some("fx.multi_phaser"),
    },
    BuiltinSpec {
        id: "stereo_imager_studio",
        display_name_zh: "立体声像展宽工作室",
        short_name_zh: "立体声像",
        subtitle_zh: "分频宽度调节、李萨如相位示波器与单声道兼容检",
        category: StudioCategory::EffectsAndModulation,
        tags: &["立体声", "展宽", "相位", "imager", "stereo"],
        min_w: 840,
        min_h: 420,
        rec_w: 1280,
        rec_h: 740,
        dsp_node_kind: Some("fx.stereo_imager"),
    },
    BuiltinSpec {
        id: "tape_echo_delay_studio",
        display_name_zh: "磁带回声延迟工作室",
        short_name_zh: "磁带回声",
        subtitle_zh: "多磁头节奏组合、抖晃漂移与反馈自激饱和",
        category: StudioCategory::EffectsAndModulation,
        tags: &["回声", "磁带", "延迟", "tape_delay", "echo"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: Some("fx.tape_delay"),
    },
    BuiltinSpec {
        id: "audio_to_patch_studio",
        display_name_zh: "音频反推音色工作室",
        short_name_zh: "音频反推",
        subtitle_zh: "参考音频特征分析、自动合成匹配与候选对比",
        category: StudioCategory::SoundDesignAndFoley,
        tags: &["音频反推", "音色匹配", "分析", "audio_to_patch", "match"],
        min_w: 880,
        min_h: 460,
        rec_w: 1320,
        rec_h: 780,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "stage_live_performance_studio",
        display_name_zh: "舞台演出模式工作室",
        short_name_zh: "舞台模式",
        subtitle_zh: "高可视演出曲目单、一键音色切换与零断音保护",
        category: StudioCategory::ControlAndPerformance,
        tags: &["舞台", "演出", "曲目单", "stage", "live"],
        min_w: 920,
        min_h: 480,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "sound_library_browser_studio",
        display_name_zh: "音色素材库索引工作室",
        short_name_zh: "素材库索引",
        subtitle_zh: "高速标签检索、调性速度筛选与即时同步试听",
        category: StudioCategory::WorkflowAndUtility,
        tags: &["素材库", "检索", "试听", "library", "browser"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "keymap_shortcut_studio",
        display_name_zh: "快捷键与命令映射工作室",
        short_name_zh: "快捷键映射",
        subtitle_zh: "上下文快捷键方案、冲突检测与主流工作流预设",
        category: StudioCategory::WorkflowAndUtility,
        tags: &["快捷键", "命令", "预设", "keymap", "shortcuts"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "project_doctor_studio",
        display_name_zh: "工程诊断与性能巡检工作室",
        short_name_zh: "工程诊断",
        subtitle_zh: "实时算力热力图、冻结建议、缺失素材与延迟检查",
        category: StudioCategory::WorkflowAndUtility,
        tags: &["诊断", "性能", "冻结", "doctor", "telemetry"],
        min_w: 880,
        min_h: 460,
        rec_w: 1320,
        rec_h: 780,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "template_project_studio",
        display_name_zh: "工程模板与交付预设工作室",
        short_name_zh: "模板预设",
        subtitle_zh: "编曲混音母带起手模板、轨道色标与导出规范",
        category: StudioCategory::WorkflowAndUtility,
        tags: &["模板", "预设", "交付", "template", "workflow"],
        min_w: 860,
        min_h: 440,
        rec_w: 1280,
        rec_h: 760,
        dsp_node_kind: None,
    },
    BuiltinSpec {
        id: "collab_review_studio",
        display_name_zh: "版本方案与审阅协作工作室",
        short_name_zh: "审阅协作",
        subtitle_zh: "多版本工程分支、按轨三路合并、时间轴批注与响度对齐盲听",
        category: StudioCategory::WorkflowAndUtility,
        tags: &[
            "协作",
            "审阅",
            "版本分支",
            "差异合并",
            "盲听对比",
            "collab_review",
            "alternatives",
            "ab_compare",
        ],
        min_w: 960,
        min_h: 500,
        rec_w: 1440,
        rec_h: 840,
        dsp_node_kind: Some("fx.ab_mix_compare"),
    },
];

pub fn register_builtin_studios(registry: &mut StudioRegistry) -> Result<(), StudioRegistryError> {
    for (idx, spec) in BUILTIN_SPECS.iter().enumerate() {
        if let Some(kind) = spec.dsp_node_kind
            && !is_valid_dsp_node_kind(kind)
        {
            return Err(StudioRegistryError::InvalidMetadata {
                id: spec.id.to_owned(),
                reason: format!("invalid dsp_node_kind '{kind}'"),
            });
        }
        let id = StudioId::new(spec.id)?;
        let tags: BTreeSet<String> = spec.tags.iter().map(|s| (*s).to_owned()).collect();
        let meta = StudioMetadata {
            id,
            display_name_zh: spec.display_name_zh.to_owned(),
            short_name_zh: spec.short_name_zh.to_owned(),
            subtitle_zh: spec.subtitle_zh.to_owned(),
            category: spec.category,
            tags,
            viewport: ViewportContract::standard(spec.min_w, spec.min_h, spec.rec_w, spec.rec_h),
            theme_support: StudioThemeCompatibility::all_four(),
            dsp_node_kind: spec.dsp_node_kind.map(str::to_owned),
            priority_rank: u16::try_from(idx + 1).unwrap_or(u16::MAX),
            builtin: true,
        };
        registry.register(meta)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        BUILTIN_SPECS, BUILTIN_STUDIO_COUNT, WAVE2_STUDIO_CAPABILITIES, is_valid_dsp_node_kind,
        lookup_wave2_studio_capability,
    };
    use crate::studio_registry::{StudioCategory, StudioQuery, StudioRegistry, StudioThemeVariant};

    #[test]
    fn wave2_amp_pedalboard_studio_metadata_and_capability_are_complete() {
        let registry = match StudioRegistry::with_builtin_catalog() {
            Ok(reg) => reg,
            Err(err) => panic!("builtin catalog failed: {err}"),
        };
        let meta = match registry.get("amp_pedalboard_studio") {
            Some(m) => m,
            None => panic!("amp_pedalboard_studio missing"),
        };
        assert_eq!(meta.category, StudioCategory::EffectsAndModulation);
        assert_eq!(
            meta.dsp_node_kind.as_deref(),
            Some("fx.amp_pedalboard_studio")
        );
        assert!(meta.tags.contains("pedalboard"));
        assert!(meta.tags.contains("cab_convolver"));
        assert!(meta.theme_support.supports_all_four());
        assert!(meta.viewport.fits_viewport(1280, 720));

        let cap = match lookup_wave2_studio_capability("amp_pedalboard_studio") {
            Some(c) => c,
            None => panic!("amp_pedalboard_studio capability missing"),
        };
        assert_eq!(cap.dsp_node_kind, "fx.amp_pedalboard_studio");
        assert_eq!(cap.extension_keys, &["amp_pedalboard_v1"]);
        assert!(cap.supports_realtime_dsp);
        assert!(cap.supports_offline_render);
        assert!(cap.supports_project_persistence);
        assert_eq!(cap.max_draw2d_primitives, 2400);
        assert_eq!(lookup_wave2_studio_capability("amp_pedalboard"), Some(cap));
    }

    #[test]
    fn wave2_foley_studio_metadata_and_capability_are_complete() {
        let registry = match StudioRegistry::with_builtin_catalog() {
            Ok(reg) => reg,
            Err(err) => panic!("builtin catalog failed: {err}"),
        };
        let meta = match registry.get("foley_sound_design_studio") {
            Some(m) => m,
            None => panic!("foley_sound_design_studio missing"),
        };
        assert_eq!(meta.category, StudioCategory::SoundDesignAndFoley);
        assert_eq!(
            meta.dsp_node_kind.as_deref(),
            Some("fx.foley_impact_engine")
        );
        assert!(meta.tags.contains("foley_studio"));
        assert!(meta.tags.contains("ucs"));
        assert!(meta.theme_support.supports_all_four());
        assert!(meta.viewport.fits_viewport(1280, 720));

        let tag_hits = registry.by_tag("foley_studio");
        assert_eq!(tag_hits.len(), 1);
        assert_eq!(tag_hits[0].id.as_str(), "foley_sound_design_studio");

        let cap = match lookup_wave2_studio_capability("foley_studio") {
            Some(c) => c,
            None => panic!("foley_studio capability missing"),
        };
        assert_eq!(cap.studio_id, "foley_sound_design_studio");
        assert_eq!(cap.dsp_node_kind, "fx.foley_impact_engine");
        assert_eq!(cap.extension_keys, &["foley_studio_v1"]);
        assert!(cap.supports_realtime_dsp);
        assert!(cap.supports_offline_render);
        assert!(cap.supports_project_persistence);
        assert_eq!(cap.max_draw2d_primitives, 2400);
    }

    #[test]
    fn wave2_collab_review_studio_metadata_and_capability_are_complete() {
        let registry = match StudioRegistry::with_builtin_catalog() {
            Ok(reg) => reg,
            Err(err) => panic!("builtin catalog failed: {err}"),
        };
        let meta = match registry.get("collab_review_studio") {
            Some(m) => m,
            None => panic!("collab_review_studio missing"),
        };
        assert_eq!(meta.category, StudioCategory::WorkflowAndUtility);
        assert_eq!(meta.dsp_node_kind.as_deref(), Some("fx.ab_mix_compare"));
        assert!(meta.tags.contains("collab_review"));
        assert!(meta.tags.contains("ab_compare"));
        assert!(meta.theme_support.supports_all_four());
        assert!(meta.viewport.fits_viewport(1280, 720));

        let query_hits = registry.search(&StudioQuery {
            keyword: Some("collab_review".to_owned()),
            required_theme: Some(StudioThemeVariant::HighContrast),
            ..StudioQuery::default()
        });
        assert_eq!(query_hits.len(), 1);
        assert_eq!(query_hits[0].id.as_str(), "collab_review_studio");

        let cap = match lookup_wave2_studio_capability("collab_review") {
            Some(c) => c,
            None => panic!("collab_review capability missing"),
        };
        assert_eq!(cap.studio_id, "collab_review_studio");
        assert_eq!(cap.dsp_node_kind, "fx.ab_mix_compare");
        assert_eq!(
            cap.extension_keys,
            &["project_alternatives_v1", "session_review_v1"]
        );
        assert!(cap.supports_realtime_dsp);
        assert!(cap.supports_offline_render);
        assert!(cap.supports_project_persistence);
        assert_eq!(cap.max_draw2d_primitives, 2400);
    }

    #[test]
    fn all_builtin_dsp_node_kinds_and_wave2_capabilities_are_consistent() {
        let registry = match StudioRegistry::with_builtin_catalog() {
            Ok(reg) => reg,
            Err(err) => panic!("builtin catalog failed: {err}"),
        };
        assert_eq!(registry.len(), BUILTIN_STUDIO_COUNT);
        assert_eq!(BUILTIN_SPECS.len(), BUILTIN_STUDIO_COUNT);

        for spec in &BUILTIN_SPECS {
            if let Some(kind) = spec.dsp_node_kind {
                assert!(
                    is_valid_dsp_node_kind(kind),
                    "studio '{}' has invalid dsp_node_kind '{}'",
                    spec.id,
                    kind
                );
            }
        }

        for cap in WAVE2_STUDIO_CAPABILITIES {
            let meta = match registry.get(cap.studio_id) {
                Some(m) => m,
                None => panic!(
                    "capability studio '{}' missing from registry",
                    cap.studio_id
                ),
            };
            assert_eq!(meta.dsp_node_kind.as_deref(), Some(cap.dsp_node_kind));
            assert!(is_valid_dsp_node_kind(cap.dsp_node_kind));
            assert!(!cap.extension_keys.is_empty());
            assert!(cap.max_draw2d_primitives <= 2400);
        }
    }

    #[test]
    fn dsp_node_kind_validator_rejects_malformed_identifiers() {
        assert!(is_valid_dsp_node_kind("fx.amp_pedalboard_studio"));
        assert!(is_valid_dsp_node_kind("fx.foley_impact_engine"));
        assert!(is_valid_dsp_node_kind("fx.ab_mix_compare"));
        assert!(is_valid_dsp_node_kind("synth.wavetable"));
        assert!(is_valid_dsp_node_kind("drum.designer"));
        assert!(is_valid_dsp_node_kind("inst.multisample_builder"));

        assert!(!is_valid_dsp_node_kind(""));
        assert!(!is_valid_dsp_node_kind("fx."));
        assert!(!is_valid_dsp_node_kind(".amp"));
        assert!(!is_valid_dsp_node_kind("amp_pedalboard"));
        assert!(!is_valid_dsp_node_kind("unknown.node"));
        assert!(!is_valid_dsp_node_kind("fx.UpperCase"));
        assert!(!is_valid_dsp_node_kind("fx.has.two.dots"));
        assert!(!is_valid_dsp_node_kind("fx.has space"));
        assert!(lookup_wave2_studio_capability("").is_none());
        assert!(lookup_wave2_studio_capability("unknown_studio").is_none());
    }
}
