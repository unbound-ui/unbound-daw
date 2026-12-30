use unbound_daw_core::convolution_reverb_studio::IrChannelTopology;

pub const COPY_VIEW_TITLE: &str = "厅堂声学建模与空间设计";
pub const COPY_ACC_ROOT: &str = "卷积混响厅堂几何建模、建材吸声与声学指标工作区";
pub const COPY_ACC_CANVAS: &str = "厅堂平面图、空间预设浏览器与声学控制交互画布";

pub const COPY_TAB_PRESETS: &str = "空间预设";
pub const COPY_TAB_GEOMETRY: &str = "厅堂几何";
pub const COPY_TAB_MATERIALS: &str = "墙面吸声";
pub const COPY_TAB_MOD_DUCKING: &str = "调制闪避";
pub const COPY_TAB_SWEEP: &str = "扫频实录";

pub const COPY_TOPOLOGY_MONO: &str = "单声道";
pub const COPY_TOPOLOGY_STEREO: &str = "双声道";
pub const COPY_TOPOLOGY_TRUE_STEREO: &str = "真立体声";
pub const COPY_BTN_PREVIEW_IMPULSE: &str = "试听脉冲";

pub const COPY_PRESETS_HEADING: &str = "内置中文声学空间预设库";
pub const COPY_PRESETS_FILTER_ALL: &str = "全部空间分类";
pub const COPY_PRESETS_EMPTY_HINT: &str = "未匹配到符合条件的空间预设";

pub const COPY_GEOMETRY_HEADING: &str = "二维厅堂俯视图与一阶镜像反射";
pub const COPY_SOURCE_LABEL: &str = "声源";
pub const COPY_LISTENER_LABEL: &str = "双耳拾音";
pub const COPY_DIRECT_RAY_LEGEND: &str = "直达声";
pub const COPY_REFLECTION_RAY_LEGEND: &str = "一阶反射";
pub const COPY_DIM_LENGTH: &str = "厅堂长度";
pub const COPY_DIM_WIDTH: &str = "厅堂宽度";
pub const COPY_DIM_HEIGHT: &str = "厅堂高度";

pub const COPY_WALL_NAMES: [&str; 6] = ["前墙", "后墙", "左墙", "右墙", "顶棚", "地面"];
pub const COPY_BAND_LABELS: [&str; 6] = ["125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz"];

pub const COPY_MATERIALS_HEADING: &str = "六墙面六频段建材吸声调节";
pub const COPY_MATERIAL_PRESETS_LABEL: &str = "一键套用建材";
pub const COPY_MATERIAL_WOOD: &str = "木质护墙";
pub const COPY_MATERIAL_FOAM: &str = "吸声棉";
pub const COPY_MATERIAL_CONCRETE: &str = "混凝土";
pub const COPY_MATERIAL_VELVET: &str = "丝绒幕布";
pub const COPY_MATERIAL_GLASS: &str = "玻璃";

pub const COPY_MOD_HEADING: &str = "真立体声通路、调制微光与闪避";
pub const COPY_MATRIX_TITLE: &str = "四通道声学矩阵状态";
pub const COPY_MATRIX_LL: &str = "左入至左出";
pub const COPY_MATRIX_LR: &str = "左入至右出";
pub const COPY_MATRIX_RL: &str = "右入至左出";
pub const COPY_MATRIX_RR: &str = "右入至右出";
pub const COPY_MOD_RATE: &str = "调制速率";
pub const COPY_MOD_DEPTH: &str = "调制深度";
pub const COPY_SHIMMER_MIX: &str = "微光混合";
pub const COPY_SHIMMER_PITCH: &str = "微光移调";
pub const COPY_DUCK_THRESHOLD: &str = "闪避阈值";
pub const COPY_DUCK_DEPTH: &str = "闪避深度";
pub const COPY_DUCK_RELEASE: &str = "闪避释放";
pub const COPY_DRY_WET: &str = "干湿比例";

pub const COPY_SWEEP_HEADING: &str = "正弦扫频实录与脉冲反卷积向导";
pub const COPY_SWEEP_STEP1_TITLE: &str = "步骤一 · 生成对数扫频";
pub const COPY_SWEEP_STEP1_DESC: &str = "输出二十赫兹至二十千赫兹确定性对数扫频激励与逆滤波器";
pub const COPY_SWEEP_STEP2_TITLE: &str = "步骤二 · 厅堂播放实录";
pub const COPY_SWEEP_STEP2_DESC: &str = "在目标空间播放扫频信号并以立体声话筒录制完整残响尾音";
pub const COPY_SWEEP_STEP3_TITLE: &str = "步骤三 · 反卷积提取脉冲";
pub const COPY_SWEEP_STEP3_DESC: &str = "剥离谐波失真尾影，提取高信噪比线性空间脉冲响应";
pub const COPY_BTN_GENERATE_SWEEP: &str = "生成对数扫频";
pub const COPY_BTN_DECONVOLVE: &str = "反卷积提取脉冲";
pub const COPY_SWEEP_STATUS_IDLE: &str = "就绪：点击生成对数扫频开始实录采样";
pub const COPY_SWEEP_STATUS_GENERATED: &str = "已生成三秒对数扫频激励，等待导入实录音频";
pub const COPY_SWEEP_STATUS_DECONVOLVED: &str = "反卷积提取完成，脉冲响应已更新至当前工作台";

pub const COPY_ISO_HEADING: &str = "声学指标面板";
pub const COPY_ISO_RT60: &str = "RT60 混响时间";
pub const COPY_ISO_EDT: &str = "EDT 早期衰减";
pub const COPY_ISO_C80: &str = "C80 音乐清晰度";
pub const COPY_ISO_D50: &str = "D50 语音清晰度";
pub const COPY_ISO_BAND_TITLE: &str = "六频段混响衰减分布";
pub const COPY_WALL_OVERVIEW_TITLE: &str = "当前墙面吸声系数";
pub const COPY_TELEMETRY_TITLE: &str = "实时引擎遥测";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_TAB_PRESETS,
    COPY_TAB_GEOMETRY,
    COPY_TAB_MATERIALS,
    COPY_TAB_MOD_DUCKING,
    COPY_TAB_SWEEP,
    COPY_TOPOLOGY_MONO,
    COPY_TOPOLOGY_STEREO,
    COPY_TOPOLOGY_TRUE_STEREO,
    COPY_BTN_PREVIEW_IMPULSE,
    COPY_PRESETS_HEADING,
    COPY_PRESETS_FILTER_ALL,
    COPY_PRESETS_EMPTY_HINT,
    COPY_GEOMETRY_HEADING,
    COPY_SOURCE_LABEL,
    COPY_LISTENER_LABEL,
    COPY_DIRECT_RAY_LEGEND,
    COPY_REFLECTION_RAY_LEGEND,
    COPY_DIM_LENGTH,
    COPY_DIM_WIDTH,
    COPY_DIM_HEIGHT,
    COPY_WALL_NAMES[0],
    COPY_WALL_NAMES[1],
    COPY_WALL_NAMES[2],
    COPY_WALL_NAMES[3],
    COPY_WALL_NAMES[4],
    COPY_WALL_NAMES[5],
    COPY_MATERIALS_HEADING,
    COPY_MATERIAL_PRESETS_LABEL,
    COPY_MATERIAL_WOOD,
    COPY_MATERIAL_FOAM,
    COPY_MATERIAL_CONCRETE,
    COPY_MATERIAL_VELVET,
    COPY_MATERIAL_GLASS,
    COPY_MOD_HEADING,
    COPY_MATRIX_TITLE,
    COPY_MATRIX_LL,
    COPY_MATRIX_LR,
    COPY_MATRIX_RL,
    COPY_MATRIX_RR,
    COPY_MOD_RATE,
    COPY_MOD_DEPTH,
    COPY_SHIMMER_MIX,
    COPY_SHIMMER_PITCH,
    COPY_DUCK_THRESHOLD,
    COPY_DUCK_DEPTH,
    COPY_DUCK_RELEASE,
    COPY_DRY_WET,
    COPY_SWEEP_HEADING,
    COPY_SWEEP_STEP1_TITLE,
    COPY_SWEEP_STEP1_DESC,
    COPY_SWEEP_STEP2_TITLE,
    COPY_SWEEP_STEP2_DESC,
    COPY_SWEEP_STEP3_TITLE,
    COPY_SWEEP_STEP3_DESC,
    COPY_BTN_GENERATE_SWEEP,
    COPY_BTN_DECONVOLVE,
    COPY_SWEEP_STATUS_IDLE,
    COPY_SWEEP_STATUS_GENERATED,
    COPY_SWEEP_STATUS_DECONVOLVED,
    COPY_ISO_HEADING,
    COPY_ISO_RT60,
    COPY_ISO_EDT,
    COPY_ISO_C80,
    COPY_ISO_D50,
    COPY_ISO_BAND_TITLE,
    COPY_WALL_OVERVIEW_TITLE,
    COPY_TELEMETRY_TITLE,
];

#[must_use]
pub const fn topology_pill_label(topology: IrChannelTopology) -> &'static str {
    match topology {
        IrChannelTopology::Mono => COPY_TOPOLOGY_MONO,
        IrChannelTopology::Stereo => COPY_TOPOLOGY_STEREO,
        IrChannelTopology::TrueStereo4Ch => COPY_TOPOLOGY_TRUE_STEREO,
    }
}

#[must_use]
pub fn format_seconds(val: f64) -> String {
    let safe = if val.is_finite() {
        val.clamp(0.0, 30.0)
    } else {
        0.0
    };
    format!("{safe:.2} s")
}

#[must_use]
pub fn format_db_signed(val: f64) -> String {
    let safe = if val.is_finite() {
        val.clamp(-60.0, 36.0)
    } else {
        0.0
    };
    format!("{safe:+.1} dB")
}

#[must_use]
pub fn format_percent(val: f64) -> String {
    let safe = if val.is_finite() {
        val.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{safe:.1}%")
}

#[must_use]
pub fn format_meters(val: f64) -> String {
    let safe = if val.is_finite() {
        val.clamp(0.0, 200.0)
    } else {
        0.0
    };
    format!("{safe:.1} m")
}

#[must_use]
pub fn format_room_summary(length_m: f64, width_m: f64, height_m: f64) -> String {
    let l = if length_m.is_finite() {
        length_m.clamp(2.0, 120.0)
    } else {
        20.0
    };
    let w = if width_m.is_finite() {
        width_m.clamp(2.0, 80.0)
    } else {
        14.0
    };
    let h = if height_m.is_finite() {
        height_m.clamp(2.0, 50.0)
    } else {
        10.0
    };
    let vol = l * w * h;
    format!("长 {l:.1} m · 宽 {w:.1} m · 高 {h:.1} m · 容积 {vol:.0} m³")
}

#[must_use]
pub fn format_ts_and_volume(ts_ms: f64, volume_m3: f64) -> String {
    let ts = if ts_ms.is_finite() {
        ts_ms.clamp(0.0, 2000.0)
    } else {
        0.0
    };
    let vol = if volume_m3.is_finite() {
        volume_m3.clamp(0.0, 500_000.0)
    } else {
        0.0
    };
    format!("重心时间 {ts:.0} ms · 容积 {vol:.0} m³")
}

#[must_use]
pub fn format_telemetry_badge(cpu_pct: f32, wet_l_db: f32, wet_r_db: f32) -> String {
    let cpu = if cpu_pct.is_finite() {
        cpu_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let peak = wet_l_db.max(wet_r_db);
    let peak_str = if !peak.is_finite() || peak <= -90.0 {
        "-96.0 dB".to_string()
    } else {
        format!("{peak:+.1} dB")
    };
    format!("负载 {cpu:.1}% · 湿声 {peak_str}")
}

#[must_use]
pub fn format_alpha(alpha: f64) -> String {
    let safe = if alpha.is_finite() {
        alpha.clamp(0.01, 0.99)
    } else {
        0.10
    };
    format!("{safe:.2}")
}
