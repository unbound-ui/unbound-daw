use crate::views::physical_exciter_panel_ui::state::{
    AcousticBodyKind, ExciterKind, PhysicalPresetCategoryFilter, ResonatorKind,
};

pub const COPY_ACC_ROOT: &str = "物理激励器参数台与预设浏览器根容器";
pub const COPY_ACC_CANVAS: &str = "物理激励器参数台与预设浏览器画布";

pub const COPY_PANEL_TITLE: &str = "物理建模激励台与原声预设库";
pub const COPY_SECTION_EXCITER: &str = "激励器模式与上下文参数";
pub const COPY_SECTION_BODY_MACRO: &str = "共鸣箱体选择与声学宏控";
pub const COPY_SECTION_PRESETS: &str = "原声物理预设浏览器";

pub const COPY_EXCITER_MALLET: &str = "槌击";
pub const COPY_EXCITER_PLUCK: &str = "拨弦";
pub const COPY_EXCITER_BOW: &str = "拉弓";
pub const COPY_EXCITER_BLOWN_REED: &str = "气柱";

pub const COPY_EXCITER_DESC_MALLET: &str = "非线性槌头碰撞脉冲，适合木琴、颤音琴与定音鼓";
pub const COPY_EXCITER_DESC_PLUCK: &str = "弹性拨片释放驻波瞬态，适合古筝、琵琶与钢弦吉他";
pub const COPY_EXCITER_DESC_BOW: &str = "非对称松香黏滑摩擦持续激励，适合二胡与大提琴";
pub const COPY_EXCITER_DESC_BLOWN_REED: &str = "气柱射流反射与气息噪声耦合，适合箫笛与竹管";

pub const COPY_RESONATOR_WAVEGUIDE: &str = "波导弦";
pub const COPY_RESONATOR_MODAL_BAR: &str = "模态棒片";
pub const COPY_RESONATOR_MEMBRANE: &str = "圆形鼓膜";
pub const COPY_RESONATOR_TUBE: &str = "声学管腔";

pub const COPY_BODY_NONE: &str = "无箱体";
pub const COPY_BODY_WOOD_CHAMBER: &str = "木质共鸣腔";
pub const COPY_BODY_SPRUCE_SOUNDBOARD: &str = "云杉面板";
pub const COPY_BODY_BRONZE_SHELL: &str = "青铜共鸣筒";
pub const COPY_BODY_KETTLE_CAVITY: &str = "定音鼓锅腔";
pub const COPY_BODY_GLASS_VESSEL: &str = "玻璃器皿";
pub const COPY_BODY_BAMBOO_BORE: &str = "竹管气腔";

pub const COPY_PARAM_MALLET_HARDNESS: &str = "槌头硬度";
pub const COPY_PARAM_MALLET_MASS: &str = "槌头质量";
pub const COPY_PARAM_MALLET_FORCE: &str = "敲击力度";
pub const COPY_PARAM_MALLET_POS: &str = "击打位置";

pub const COPY_PARAM_PLUCK_STIFFNESS: &str = "拨片刚度";
pub const COPY_PARAM_PLUCK_WIDTH: &str = "拨片宽度";
pub const COPY_PARAM_PLUCK_DECAY: &str = "拨弦衰减";
pub const COPY_PARAM_PLUCK_POS: &str = "拨弦位置";

pub const COPY_PARAM_BOW_PRESSURE: &str = "弓弦压力";
pub const COPY_PARAM_BOW_VELOCITY: &str = "拉弓速度";
pub const COPY_PARAM_BOW_ROSIN: &str = "松香摩擦";
pub const COPY_PARAM_BOW_POS: &str = "擦弦位置";

pub const COPY_PARAM_REED_PRESSURE: &str = "吹奏气压";
pub const COPY_PARAM_REED_STIFFNESS: &str = "簧片刚度";
pub const COPY_PARAM_BREATH_NOISE: &str = "气噪比例";
pub const COPY_PARAM_REED_POS: &str = "吹口位置";

pub const COPY_MACRO_BODY_SIZE: &str = "箱体尺寸";
pub const COPY_MACRO_HF_DAMPING: &str = "高频阻尼";
pub const COPY_MACRO_DISPERSION: &str = "弦体色散";
pub const COPY_MACRO_BODY_MIX: &str = "共鸣混合度";

pub const COPY_FILTER_ALL: &str = "全部";
pub const COPY_FILTER_PLUCKED: &str = "弹拨";
pub const COPY_FILTER_BOWED: &str = "弓弦";
pub const COPY_FILTER_PERCUSSION: &str = "打击";
pub const COPY_FILTER_WIND: &str = "吹管";

pub const COPY_PRESET_GUZHENG: &str = "古筝拨弦";
pub const COPY_PRESET_ERHU: &str = "二胡弓弦";
pub const COPY_PRESET_MARIMBA: &str = "马林巴木琴";
pub const COPY_PRESET_VIBRAPHONE: &str = "颤音琴钢片";
pub const COPY_PRESET_TIMPANI: &str = "定音鼓膜";
pub const COPY_PRESET_XIAO_FLUTE: &str = "箫笛气柱";
pub const COPY_PRESET_STEEL_GUITAR: &str = "钢弦吉他";
pub const COPY_PRESET_GLASS_HARP: &str = "玻璃竖琴";
pub const COPY_PRESET_PIPA: &str = "琵琶轮指";
pub const COPY_PRESET_CELLO: &str = "大提琴连弓";
pub const COPY_PRESET_TUBULAR_BELLS: &str = "管钟青铜";
pub const COPY_PRESET_KALIMBA: &str = "非洲卡林巴";

pub const COPY_BTN_AUDITION_MAIN: &str = "一键试听";
pub const COPY_BTN_AUDITION_SHORT: &str = "试听";
pub const COPY_STATUS_AUDITION_ACTIVE: &str = "试听发声中";
pub const COPY_STATUS_AUDITION_IDLE: &str = "试听待机";
pub const COPY_CURVE_TITLE: &str = "激励能量包络示意";
pub const COPY_FOOTER_HINT: &str = "点击预设卡片即时切换音色，点击试听触发原声试奏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_SECTION_EXCITER,
    COPY_SECTION_BODY_MACRO,
    COPY_SECTION_PRESETS,
    COPY_EXCITER_MALLET,
    COPY_EXCITER_PLUCK,
    COPY_EXCITER_BOW,
    COPY_EXCITER_BLOWN_REED,
    COPY_EXCITER_DESC_MALLET,
    COPY_EXCITER_DESC_PLUCK,
    COPY_EXCITER_DESC_BOW,
    COPY_EXCITER_DESC_BLOWN_REED,
    COPY_RESONATOR_WAVEGUIDE,
    COPY_RESONATOR_MODAL_BAR,
    COPY_RESONATOR_MEMBRANE,
    COPY_RESONATOR_TUBE,
    COPY_BODY_NONE,
    COPY_BODY_WOOD_CHAMBER,
    COPY_BODY_SPRUCE_SOUNDBOARD,
    COPY_BODY_BRONZE_SHELL,
    COPY_BODY_KETTLE_CAVITY,
    COPY_BODY_GLASS_VESSEL,
    COPY_BODY_BAMBOO_BORE,
    COPY_PARAM_MALLET_HARDNESS,
    COPY_PARAM_MALLET_MASS,
    COPY_PARAM_MALLET_FORCE,
    COPY_PARAM_MALLET_POS,
    COPY_PARAM_PLUCK_STIFFNESS,
    COPY_PARAM_PLUCK_WIDTH,
    COPY_PARAM_PLUCK_DECAY,
    COPY_PARAM_PLUCK_POS,
    COPY_PARAM_BOW_PRESSURE,
    COPY_PARAM_BOW_VELOCITY,
    COPY_PARAM_BOW_ROSIN,
    COPY_PARAM_BOW_POS,
    COPY_PARAM_REED_PRESSURE,
    COPY_PARAM_REED_STIFFNESS,
    COPY_PARAM_BREATH_NOISE,
    COPY_PARAM_REED_POS,
    COPY_MACRO_BODY_SIZE,
    COPY_MACRO_HF_DAMPING,
    COPY_MACRO_DISPERSION,
    COPY_MACRO_BODY_MIX,
    COPY_FILTER_ALL,
    COPY_FILTER_PLUCKED,
    COPY_FILTER_BOWED,
    COPY_FILTER_PERCUSSION,
    COPY_FILTER_WIND,
    COPY_PRESET_GUZHENG,
    COPY_PRESET_ERHU,
    COPY_PRESET_MARIMBA,
    COPY_PRESET_VIBRAPHONE,
    COPY_PRESET_TIMPANI,
    COPY_PRESET_XIAO_FLUTE,
    COPY_PRESET_STEEL_GUITAR,
    COPY_PRESET_GLASS_HARP,
    COPY_PRESET_PIPA,
    COPY_PRESET_CELLO,
    COPY_PRESET_TUBULAR_BELLS,
    COPY_PRESET_KALIMBA,
    COPY_BTN_AUDITION_MAIN,
    COPY_BTN_AUDITION_SHORT,
    COPY_STATUS_AUDITION_ACTIVE,
    COPY_STATUS_AUDITION_IDLE,
    COPY_CURVE_TITLE,
    COPY_FOOTER_HINT,
];

#[must_use]
pub const fn exciter_kind_label(kind: ExciterKind) -> &'static str {
    match kind {
        ExciterKind::Mallet => COPY_EXCITER_MALLET,
        ExciterKind::Pluck => COPY_EXCITER_PLUCK,
        ExciterKind::Bow => COPY_EXCITER_BOW,
        ExciterKind::BlownReed => COPY_EXCITER_BLOWN_REED,
    }
}

#[must_use]
pub const fn exciter_kind_desc(kind: ExciterKind) -> &'static str {
    match kind {
        ExciterKind::Mallet => COPY_EXCITER_DESC_MALLET,
        ExciterKind::Pluck => COPY_EXCITER_DESC_PLUCK,
        ExciterKind::Bow => COPY_EXCITER_DESC_BOW,
        ExciterKind::BlownReed => COPY_EXCITER_DESC_BLOWN_REED,
    }
}

#[must_use]
pub const fn resonator_kind_label(kind: ResonatorKind) -> &'static str {
    match kind {
        ResonatorKind::WaveguideString => COPY_RESONATOR_WAVEGUIDE,
        ResonatorKind::ModalBar => COPY_RESONATOR_MODAL_BAR,
        ResonatorKind::CircularMembrane => COPY_RESONATOR_MEMBRANE,
        ResonatorKind::CylindricalTube => COPY_RESONATOR_TUBE,
    }
}

#[must_use]
pub const fn body_kind_label(kind: AcousticBodyKind) -> &'static str {
    match kind {
        AcousticBodyKind::None => COPY_BODY_NONE,
        AcousticBodyKind::WoodChamber => COPY_BODY_WOOD_CHAMBER,
        AcousticBodyKind::SpruceSoundboard => COPY_BODY_SPRUCE_SOUNDBOARD,
        AcousticBodyKind::BronzeShell => COPY_BODY_BRONZE_SHELL,
        AcousticBodyKind::KettleCavity => COPY_BODY_KETTLE_CAVITY,
        AcousticBodyKind::GlassVessel => COPY_BODY_GLASS_VESSEL,
        AcousticBodyKind::BambooBore => COPY_BODY_BAMBOO_BORE,
    }
}

#[must_use]
pub const fn category_filter_label(filter: PhysicalPresetCategoryFilter) -> &'static str {
    match filter {
        PhysicalPresetCategoryFilter::All => COPY_FILTER_ALL,
        PhysicalPresetCategoryFilter::Plucked => COPY_FILTER_PLUCKED,
        PhysicalPresetCategoryFilter::Bowed => COPY_FILTER_BOWED,
        PhysicalPresetCategoryFilter::Percussion => COPY_FILTER_PERCUSSION,
        PhysicalPresetCategoryFilter::Wind => COPY_FILTER_WIND,
    }
}

#[must_use]
pub fn format_percent(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("{pct}%")
}

#[must_use]
pub fn format_decay_seconds(seconds: f32) -> String {
    let clamped = if seconds.is_finite() {
        seconds.clamp(0.1, 16.0)
    } else {
        2.5
    };
    format!("{clamped:.1} 秒")
}

#[must_use]
pub fn format_topology_badge(
    exciter: ExciterKind,
    resonator: ResonatorKind,
    body: AcousticBodyKind,
) -> String {
    format!(
        "{} · {} · {}",
        exciter_kind_label(exciter),
        resonator_kind_label(resonator),
        body_kind_label(body),
    )
}

#[must_use]
pub fn format_active_patch_subtitle(
    patch_name: &str,
    exciter: ExciterKind,
    resonator: ResonatorKind,
    body: AcousticBodyKind,
) -> String {
    format!(
        "当前音色：{} · {} → {} → {}",
        patch_name,
        exciter_kind_label(exciter),
        resonator_kind_label(resonator),
        body_kind_label(body),
    )
}

#[must_use]
pub fn format_preset_count(shown: usize, total: usize) -> String {
    format!("显示 {shown} / {total} 套")
}

#[must_use]
pub fn format_audition_summary(active: bool, midi_pitch: u8, count: u32) -> String {
    let note_names = [
        "大字音",
        "升音",
        "重音",
        "小三",
        "大三",
        "纯四",
        "增四",
        "纯五",
        "小六",
        "大六",
        "小七",
        "大七",
    ];
    let octave = i32::from(midi_pitch / 12) - 1;
    let degree = note_names[usize::from(midi_pitch % 12)];
    if active {
        format!("试听中 · 第 {octave} 组{degree} · 已试奏 {count} 次")
    } else {
        format!("试听待机 · 第 {octave} 组{degree} · 累计 {count} 次")
    }
}
