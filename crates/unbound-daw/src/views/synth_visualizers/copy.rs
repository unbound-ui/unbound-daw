use unbound_daw_dsp::nodes::granular::{GranularBuiltinSource, GranularWindowKind};
use unbound_daw_dsp::nodes::wavetable::{WarpMode, WavetableBankKind};

pub const COPY_WORKSPACE_TITLE: &str = "旗舰合成器可视化工作区";
pub const COPY_WORKSPACE_SUBTITLE: &str = "波表立体轮廓、四算子调频拓扑与颗粒云实时游标联动视图";

pub const COPY_TAB_ALL: &str = "全景三联视图";
pub const COPY_TAB_WAVETABLE: &str = "波表轮廓";
pub const COPY_TAB_FM_TOPOLOGY: &str = "调频拓扑";
pub const COPY_TAB_GRANULAR: &str = "颗粒云画布";

pub const COPY_WT_SECTION_TITLE: &str = "波表实时轮廓面板";
pub const COPY_WT_MODE_2D: &str = "二维波形";
pub const COPY_WT_MODE_3D: &str = "立体轮廓";
pub const COPY_WT_LABEL_BANK: &str = "波表库";
pub const COPY_WT_LABEL_MORPH: &str = "形态扫描";
pub const COPY_WT_LABEL_WARP: &str = "波形畸变";
pub const COPY_WT_LABEL_MOD_OFFSET: &str = "实时调制";
pub const COPY_WT_RESET: &str = "复位波表";
pub const COPY_WT_DRAG_HINT: &str = "在画布内上下拖拽扫描形态，左右拖拽调节波形畸变";
pub const COPY_WT_ACC_CANVAS: &str = "波表二维与立体轮廓画布，支持画布内拖拽扫描形态与波形畸变";

pub const COPY_WT_BANK_BASIC_ANALOG: &str = "经典模拟";
pub const COPY_WT_BANK_PWM_SYNC: &str = "脉宽同步";
pub const COPY_WT_BANK_FORMANT: &str = "共振峰人声";
pub const COPY_WT_BANK_DIGITAL_BELL: &str = "数字钟铃";
pub const COPY_WT_BANK_HARMONIC_SERIES: &str = "泛音列";

pub const COPY_WT_WARP_NONE: &str = "无畸变";
pub const COPY_WT_WARP_BEND_PLUS: &str = "正向弯曲";
pub const COPY_WT_WARP_BEND_MINUS: &str = "反向弯曲";
pub const COPY_WT_WARP_ASYM: &str = "非对称拉伸";
pub const COPY_WT_WARP_FOLD: &str = "波形折叠";
pub const COPY_WT_WARP_HARD_SYNC: &str = "硬同步";

pub const COPY_FM_SECTION_TITLE: &str = "四算子调频算法拓扑图";
pub const COPY_FM_LABEL_ALGORITHM: &str = "当前算法";
pub const COPY_FM_LABEL_FEEDBACK: &str = "四号算子自反馈";
pub const COPY_FM_LABEL_MOD_DEPTH: &str = "总调制深度";
pub const COPY_FM_LABEL_FOCUSED_OP: &str = "聚焦算子";
pub const COPY_FM_ROLE_CARRIER: &str = "载波输出";
pub const COPY_FM_ROLE_MODULATOR: &str = "调制器";
pub const COPY_FM_LABEL_RATIO: &str = "倍频比";
pub const COPY_FM_LABEL_DETUNE: &str = "微调音分";
pub const COPY_FM_LABEL_LEVEL: &str = "算子电平";
pub const COPY_FM_LABEL_ENVELOPE: &str = "包络参数";
pub const COPY_FM_OUTPUT_BUS: &str = "立体声输出总线";
pub const COPY_FM_RESET: &str = "复位拓扑";
pub const COPY_FM_CLICK_HINT: &str = "点击上方缩略算法切换结构，点击画布算子聚焦编辑";
pub const COPY_FM_ACC_CANVAS: &str = "四算子调频算法拓扑交互画布，可点击算子节点聚焦参数";

pub const COPY_GR_SECTION_TITLE: &str = "颗粒云实时游标画布";
pub const COPY_GR_LABEL_SOURCE: &str = "源素材";
pub const COPY_GR_LABEL_WINDOW: &str = "颗粒窗形";
pub const COPY_GR_LABEL_POSITION: &str = "扫描位置";
pub const COPY_GR_LABEL_SPRAY: &str = "离散范围";
pub const COPY_GR_LABEL_ACTIVE_GRAINS: &str = "活跃颗粒";
pub const COPY_GR_FREEZE_ON: &str = "位置已冻结";
pub const COPY_GR_FREEZE_OFF: &str = "实时扫描中";
pub const COPY_GR_WINDOW_PREVIEW: &str = "窗形包络";
pub const COPY_GR_RESET: &str = "复位颗粒";
pub const COPY_GR_DRAG_HINT: &str = "在波形画布内拖拽定位播放头，点击冻结锁定当前纹理切片";
pub const COPY_GR_ACC_CANVAS: &str = "颗粒合成源波形与实时活跃颗粒游标云画布";

pub const COPY_GR_SOURCE_HARMONIC_PAD: &str = "和声铺底";
pub const COPY_GR_SOURCE_BELL_CHORD: &str = "钟鸣和弦";
pub const COPY_GR_SOURCE_WARM_SAW: &str = "温暖锯齿";
pub const COPY_GR_SOURCE_PURE_SINE: &str = "纯净正弦";

pub const COPY_GR_WINDOW_HANN: &str = "汉宁窗";
pub const COPY_GR_WINDOW_TUKEY: &str = "图基窗";
pub const COPY_GR_WINDOW_GAUSSIAN: &str = "高斯窗";
pub const COPY_GR_WINDOW_TRIANGLE: &str = "三角窗";

pub const COPY_STATUS_READY: &str = "旗舰合成器可视化已就绪";
pub const COPY_STATUS_WT_UPDATED: &str = "已更新波表轮廓参数";
pub const COPY_STATUS_FM_UPDATED: &str = "已更新调频拓扑视图";
pub const COPY_STATUS_GR_UPDATED: &str = "已更新颗粒云游标视图";

pub const fn wavetable_bank_label(kind: WavetableBankKind) -> &'static str {
    match kind {
        WavetableBankKind::BasicAnalog => COPY_WT_BANK_BASIC_ANALOG,
        WavetableBankKind::PwmSync => COPY_WT_BANK_PWM_SYNC,
        WavetableBankKind::Formant => COPY_WT_BANK_FORMANT,
        WavetableBankKind::DigitalBell => COPY_WT_BANK_DIGITAL_BELL,
        WavetableBankKind::HarmonicSeries => COPY_WT_BANK_HARMONIC_SERIES,
    }
}

pub const fn warp_mode_label(mode: WarpMode) -> &'static str {
    match mode {
        WarpMode::None => COPY_WT_WARP_NONE,
        WarpMode::BendPlus => COPY_WT_WARP_BEND_PLUS,
        WarpMode::BendMinus => COPY_WT_WARP_BEND_MINUS,
        WarpMode::Asym => COPY_WT_WARP_ASYM,
        WarpMode::Fold => COPY_WT_WARP_FOLD,
        WarpMode::HardSync => COPY_WT_WARP_HARD_SYNC,
    }
}

pub const fn granular_source_label(kind: GranularBuiltinSource) -> &'static str {
    match kind {
        GranularBuiltinSource::HarmonicPad => COPY_GR_SOURCE_HARMONIC_PAD,
        GranularBuiltinSource::BellChord => COPY_GR_SOURCE_BELL_CHORD,
        GranularBuiltinSource::WarmSaw => COPY_GR_SOURCE_WARM_SAW,
        GranularBuiltinSource::PureSine440 => COPY_GR_SOURCE_PURE_SINE,
    }
}

pub const fn granular_window_label(kind: GranularWindowKind) -> &'static str {
    match kind {
        GranularWindowKind::Hann => COPY_GR_WINDOW_HANN,
        GranularWindowKind::Tukey => COPY_GR_WINDOW_TUKEY,
        GranularWindowKind::Gaussian => COPY_GR_WINDOW_GAUSSIAN,
        GranularWindowKind::Triangle => COPY_GR_WINDOW_TRIANGLE,
    }
}

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKSPACE_TITLE,
    COPY_WORKSPACE_SUBTITLE,
    COPY_TAB_ALL,
    COPY_TAB_WAVETABLE,
    COPY_TAB_FM_TOPOLOGY,
    COPY_TAB_GRANULAR,
    COPY_WT_SECTION_TITLE,
    COPY_WT_MODE_2D,
    COPY_WT_MODE_3D,
    COPY_WT_LABEL_BANK,
    COPY_WT_LABEL_MORPH,
    COPY_WT_LABEL_WARP,
    COPY_WT_LABEL_MOD_OFFSET,
    COPY_WT_RESET,
    COPY_WT_DRAG_HINT,
    COPY_WT_ACC_CANVAS,
    COPY_WT_BANK_BASIC_ANALOG,
    COPY_WT_BANK_PWM_SYNC,
    COPY_WT_BANK_FORMANT,
    COPY_WT_BANK_DIGITAL_BELL,
    COPY_WT_BANK_HARMONIC_SERIES,
    COPY_WT_WARP_NONE,
    COPY_WT_WARP_BEND_PLUS,
    COPY_WT_WARP_BEND_MINUS,
    COPY_WT_WARP_ASYM,
    COPY_WT_WARP_FOLD,
    COPY_WT_WARP_HARD_SYNC,
    COPY_FM_SECTION_TITLE,
    COPY_FM_LABEL_ALGORITHM,
    COPY_FM_LABEL_FEEDBACK,
    COPY_FM_LABEL_MOD_DEPTH,
    COPY_FM_LABEL_FOCUSED_OP,
    COPY_FM_ROLE_CARRIER,
    COPY_FM_ROLE_MODULATOR,
    COPY_FM_LABEL_RATIO,
    COPY_FM_LABEL_DETUNE,
    COPY_FM_LABEL_LEVEL,
    COPY_FM_LABEL_ENVELOPE,
    COPY_FM_OUTPUT_BUS,
    COPY_FM_RESET,
    COPY_FM_CLICK_HINT,
    COPY_FM_ACC_CANVAS,
    COPY_GR_SECTION_TITLE,
    COPY_GR_LABEL_SOURCE,
    COPY_GR_LABEL_WINDOW,
    COPY_GR_LABEL_POSITION,
    COPY_GR_LABEL_SPRAY,
    COPY_GR_LABEL_ACTIVE_GRAINS,
    COPY_GR_FREEZE_ON,
    COPY_GR_FREEZE_OFF,
    COPY_GR_WINDOW_PREVIEW,
    COPY_GR_RESET,
    COPY_GR_DRAG_HINT,
    COPY_GR_ACC_CANVAS,
    COPY_GR_SOURCE_HARMONIC_PAD,
    COPY_GR_SOURCE_BELL_CHORD,
    COPY_GR_SOURCE_WARM_SAW,
    COPY_GR_SOURCE_PURE_SINE,
    COPY_GR_WINDOW_HANN,
    COPY_GR_WINDOW_TUKEY,
    COPY_GR_WINDOW_GAUSSIAN,
    COPY_GR_WINDOW_TRIANGLE,
    COPY_STATUS_READY,
    COPY_STATUS_WT_UPDATED,
    COPY_STATUS_FM_UPDATED,
    COPY_STATUS_GR_UPDATED,
];
