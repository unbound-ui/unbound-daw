pub const COPY_ACC_ROOT: &str = "双盘磁带机与磁滞分析工作台";
pub const COPY_ACC_CANVAS: &str =
    "双卷盘走带动画、双通道模拟 VU 表、B-H 磁滞回线与头隆频响叠绘面板";
pub const COPY_VIEW_TITLE: &str = "双盘模拟磁带机与磁滞工作台";
pub const COPY_VIEW_SUBTITLE: &str = "双卷盘 10.5 英寸 · 阻尼模拟 VU 表 · 磁滞回线 B-H · 头隆频响";

pub const COPY_REEL_PANEL_TITLE: &str = "双卷盘走带机构";
pub const COPY_REEL_LEFT_LABEL: &str = "左卷盘 · 供带";
pub const COPY_REEL_RIGHT_LABEL: &str = "右卷盘 · 收带";
pub const COPY_TENSION_LEFT_LABEL: &str = "左张力臂";
pub const COPY_TENSION_RIGHT_LABEL: &str = "右张力臂";
pub const COPY_HEAD_BRIDGE_LABEL: &str = "三磁头桥组件";
pub const COPY_HEAD_ERASE: &str = "擦音";
pub const COPY_HEAD_RECORD: &str = "录音";
pub const COPY_HEAD_REPRODUCE: &str = "放音";

pub const COPY_VU_PANEL_TITLE: &str = "双通道模拟 VU 表";
pub const COPY_VU_LEFT_CHANNEL: &str = "左声道";
pub const COPY_VU_RIGHT_CHANNEL: &str = "右声道";
pub const COPY_VU_REFERENCE_NOTE: &str = "基准 0 VU = -18 dBFS";
pub const COPY_VU_PEAK_LABEL: &str = "峰值";
pub const COPY_VU_OVERLOAD_LABEL: &str = "过载";
pub const COPY_VU_BALLISTIC_NOTE: &str = "300 毫秒阻尼弹道";

pub const COPY_CURVE_PANEL_TITLE: &str = "磁滞回线 B-H 与头隆频响叠绘";
pub const COPY_HYSTERESIS_TITLE: &str = "磁滞回线 B-H";
pub const COPY_HYSTERESIS_AXIS_H: &str = "驱动磁场";
pub const COPY_HYSTERESIS_AXIS_B: &str = "磁通密度";
pub const COPY_HYSTERESIS_KNEE_LABEL: &str = "饱和拐点";
pub const COPY_HYSTERESIS_REMANENCE_LABEL: &str = "剩磁宽度";

pub const COPY_HEAD_BUMP_TITLE: &str = "头隆频响";
pub const COPY_HEAD_BUMP_SUBTITLE: &str = "低频磁头隆起与高频间隙滚降";
pub const COPY_HEAD_BUMP_AXIS_HZ_LOW: &str = "20 Hz";
pub const COPY_HEAD_BUMP_AXIS_HZ_MID: &str = "1 kHz";
pub const COPY_HEAD_BUMP_AXIS_HZ_HIGH: &str = "20 kHz";
pub const COPY_HEAD_BUMP_BASELINE_LEGEND: &str = "基准线";
pub const COPY_HEAD_BUMP_ACTIVE_LEGEND: &str = "当前曲线";

pub const COPY_COMPARE_ON: &str = "基准对比：开";
pub const COPY_COMPARE_OFF: &str = "基准对比：关";
pub const COPY_CALIBRATE_IDLE: &str = "偏磁校准";
pub const COPY_CALIBRATE_ACTIVE: &str = "校准中";

pub const COPY_TRANSPORT_STOPPED: &str = "已停止";
pub const COPY_TRANSPORT_PLAYING: &str = "走带播放";
pub const COPY_TRANSPORT_RECORDING: &str = "录音走带";
pub const COPY_TRANSPORT_REWINDING: &str = "快速倒带";
pub const COPY_TRANSPORT_FAST_FORWARD: &str = "快速前进";

pub const COPY_FORMULA_PREFIX: &str = "磁带配方";
pub const COPY_FORMULA_456: &str = "456 经典";
pub const COPY_FORMULA_900: &str = "900 高输出";
pub const COPY_FORMULA_GP9: &str = "GP9 高磁通";
pub const COPY_FORMULA_250: &str = "250 复古";

pub const COPY_SPEED_PREFIX: &str = "带速";
pub const COPY_SPEED_7_5: &str = "7.5 IPS";
pub const COPY_SPEED_15: &str = "15 IPS";
pub const COPY_SPEED_30: &str = "30 IPS";

pub const COPY_STATUS_READY: &str = "系统就绪 · 点击带速、配方或基准对比可实时预览物理响应";
pub const COPY_STATUS_CALIBRATED: &str = "已完成偏磁校准 · 0 VU 精确对齐 -18 dBFS";
pub const COPY_STATUS_OVERLOAD: &str = "检测到电平过载 · 请回调输入驱动或切换高净空配方";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_REEL_PANEL_TITLE,
    COPY_REEL_LEFT_LABEL,
    COPY_REEL_RIGHT_LABEL,
    COPY_TENSION_LEFT_LABEL,
    COPY_TENSION_RIGHT_LABEL,
    COPY_HEAD_BRIDGE_LABEL,
    COPY_HEAD_ERASE,
    COPY_HEAD_RECORD,
    COPY_HEAD_REPRODUCE,
    COPY_VU_PANEL_TITLE,
    COPY_VU_LEFT_CHANNEL,
    COPY_VU_RIGHT_CHANNEL,
    COPY_VU_REFERENCE_NOTE,
    COPY_VU_PEAK_LABEL,
    COPY_VU_OVERLOAD_LABEL,
    COPY_VU_BALLISTIC_NOTE,
    COPY_CURVE_PANEL_TITLE,
    COPY_HYSTERESIS_TITLE,
    COPY_HYSTERESIS_AXIS_H,
    COPY_HYSTERESIS_AXIS_B,
    COPY_HYSTERESIS_KNEE_LABEL,
    COPY_HYSTERESIS_REMANENCE_LABEL,
    COPY_HEAD_BUMP_TITLE,
    COPY_HEAD_BUMP_SUBTITLE,
    COPY_HEAD_BUMP_BASELINE_LEGEND,
    COPY_HEAD_BUMP_ACTIVE_LEGEND,
    COPY_COMPARE_ON,
    COPY_COMPARE_OFF,
    COPY_CALIBRATE_IDLE,
    COPY_CALIBRATE_ACTIVE,
    COPY_TRANSPORT_STOPPED,
    COPY_TRANSPORT_PLAYING,
    COPY_TRANSPORT_RECORDING,
    COPY_TRANSPORT_REWINDING,
    COPY_TRANSPORT_FAST_FORWARD,
    COPY_FORMULA_PREFIX,
    COPY_FORMULA_456,
    COPY_FORMULA_900,
    COPY_FORMULA_GP9,
    COPY_FORMULA_250,
    COPY_SPEED_PREFIX,
    COPY_STATUS_READY,
    COPY_STATUS_CALIBRATED,
    COPY_STATUS_OVERLOAD,
];

#[must_use]
pub fn format_vu_readout(vu_db: f32) -> String {
    let clamped = if vu_db.is_finite() {
        vu_db.clamp(-20.0, 3.0)
    } else {
        -20.0
    };
    if clamped >= 0.05 {
        format!("+{clamped:.1} VU")
    } else if clamped <= -0.05 {
        format!("{clamped:.1} VU")
    } else {
        "0.0 VU".to_string()
    }
}

#[must_use]
pub fn format_drive_bias_zh(drive_db: f32, bias_db: f32) -> String {
    let d = if drive_db.is_finite() {
        drive_db.clamp(-12.0, 12.0)
    } else {
        0.0
    };
    let b = if bias_db.is_finite() {
        bias_db.clamp(-3.0, 3.0)
    } else {
        0.0
    };
    let d_sign = if d >= 0.05 { "+" } else { "" };
    let b_sign = if b >= 0.05 { "+" } else { "" };
    format!("驱动 {d_sign}{d:.1} · 偏磁 {b_sign}{b:.1}")
}

#[must_use]
pub fn format_formula_badge(label_zh: &str) -> String {
    format!("{COPY_FORMULA_PREFIX}：{label_zh}")
}

#[must_use]
pub fn format_speed_badge(speed_label: &str) -> String {
    format!("{COPY_SPEED_PREFIX} {speed_label}")
}

#[must_use]
pub fn format_head_bump_peak_zh(freq_hz: f32, bump_db: f32) -> String {
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(20.0, 300.0)
    } else {
        85.0
    };
    let g = if bump_db.is_finite() {
        bump_db.clamp(0.0, 6.0)
    } else {
        2.0
    };
    format!("隆起 {f:.0} Hz (+{g:.1})")
}

#[must_use]
pub fn format_remanence_zh(remanence: f32, coercivity: f32) -> String {
    let rem = if remanence.is_finite() {
        remanence.clamp(0.0, 1.0)
    } else {
        0.45
    };
    let coe = if coercivity.is_finite() {
        coercivity.clamp(0.0, 1.0)
    } else {
        0.35
    };
    format!("剩磁 {rem:.2} · 矫顽 {coe:.2}")
}
