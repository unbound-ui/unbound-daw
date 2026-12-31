pub const COPY_TITLE: &str = "本地白盒频谱分离控制台";
pub const COPY_SUBTITLE: &str = "谐波 / 瞬态 / 中侧分解与频段掩码参数";

pub const COPY_ACC_ROOT: &str = "本地白盒频谱分离工作室主面板";
pub const COPY_ACC_CANVAS: &str = "分离模式切换、中值窗口参数、四路分轨实时能量表与频段规则视图";

pub const COPY_MODE_HPSS: &str = "仅谐波瞬态";
pub const COPY_MODE_MS: &str = "仅中侧分解";
pub const COPY_MODE_COMBINED: &str = "谐波瞬态 + 中侧";

pub const COPY_MASK_WIENER: &str = "维纳功率掩码";
pub const COPY_MASK_SOFT_RATIO: &str = "软比率掩码";
pub const COPY_MASK_BINARY: &str = "硬阈值掩码";

pub const COPY_LANE_HARMONIC_MID: &str = "谐波 · 中置";
pub const COPY_LANE_HARMONIC_SIDE: &str = "谐波 · 侧边";
pub const COPY_LANE_PERCUSSIVE_MID: &str = "瞬态 · 中置";
pub const COPY_LANE_PERCUSSIVE_SIDE: &str = "瞬态 · 侧边";

pub const COPY_PARAM_SECTION: &str = "分离核心参数";
pub const COPY_PARAM_FFT_SIZE: &str = "分析窗长";
pub const COPY_PARAM_HOP_SIZE: &str = "帧移步长";
pub const COPY_PARAM_HARMONIC_WINDOW: &str = "谐波中值帧";
pub const COPY_PARAM_PERCUSSIVE_WINDOW: &str = "瞬态中值频点";
pub const COPY_PARAM_MASK_EXPONENT: &str = "掩码指数";
pub const COPY_PARAM_RESIDUAL_FLOOR: &str = "残差底噪";

pub const COPY_METER_SECTION: &str = "分轨实时能量";
pub const COPY_BAND_TABLE_SECTION: &str = "频段规则";
pub const COPY_EMPTY_BANDS: &str = "当前未配置频段规则";

pub const COPY_BADGE_MUTED: &str = "静音";
pub const COPY_BADGE_SOLO: &str = "独奏";
pub const COPY_BADGE_ENABLED: &str = "启用";
pub const COPY_BADGE_DISABLED: &str = "旁路";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("subtitle", COPY_SUBTITLE),
    ("mode_hpss", COPY_MODE_HPSS),
    ("mode_ms", COPY_MODE_MS),
    ("mode_combined", COPY_MODE_COMBINED),
    ("mask_wiener", COPY_MASK_WIENER),
    ("mask_soft_ratio", COPY_MASK_SOFT_RATIO),
    ("mask_binary", COPY_MASK_BINARY),
    ("lane_harmonic_mid", COPY_LANE_HARMONIC_MID),
    ("lane_harmonic_side", COPY_LANE_HARMONIC_SIDE),
    ("lane_percussive_mid", COPY_LANE_PERCUSSIVE_MID),
    ("lane_percussive_side", COPY_LANE_PERCUSSIVE_SIDE),
    ("meter_section", COPY_METER_SECTION),
    ("band_table_section", COPY_BAND_TABLE_SECTION),
    ("empty_bands", COPY_EMPTY_BANDS),
];
