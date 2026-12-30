pub const COPY_ACC_ROOT: &str = "模块化机架面板与跳线画布工作台";
pub const COPY_ACC_CANVAS: &str =
    "虚拟模块机架、三次贝塞尔重力垂坠跳线、实时微缩示波器与端口电平光环画布";
pub const COPY_VIEW_TITLE: &str = "模块化机架跳线台";
pub const COPY_VIEW_SUBTITLE: &str = "重力垂坠跳线 · 语义信号着色 · 实时波形监测";

pub const COPY_DOMAIN_AUDIO: &str = "音频";
pub const COPY_DOMAIN_PITCH: &str = "音高";
pub const COPY_DOMAIN_GATE: &str = "门控";
pub const COPY_DOMAIN_TRIGGER: &str = "触发";
pub const COPY_DOMAIN_CV_BIPOLAR: &str = "双极控制";
pub const COPY_DOMAIN_CV_UNIPOLAR: &str = "单极控制";

pub const COPY_MODULE_OSCILLATOR: &str = "振荡器";
pub const COPY_MODULE_FILTER: &str = "滤波器";
pub const COPY_MODULE_ENVELOPE: &str = "包络";
pub const COPY_MODULE_LFO: &str = "低频";
pub const COPY_MODULE_AMPLIFIER: &str = "放大器";
pub const COPY_MODULE_SAMPLE_HOLD: &str = "采样保持";
pub const COPY_MODULE_MIXER: &str = "混音器";

pub const COPY_MODULE_TITLE_VCO: &str = "主压控振荡器";
pub const COPY_MODULE_TITLE_VCF: &str = "多模滤波器";
pub const COPY_MODULE_TITLE_ADSR: &str = "四段包络发生器";
pub const COPY_MODULE_TITLE_LFO: &str = "低频调制源";
pub const COPY_MODULE_TITLE_VCA: &str = "双路压控放大";
pub const COPY_MODULE_TITLE_SH: &str = "采样与保持";
pub const COPY_MODULE_TITLE_MIXER: &str = "四路混音与反相";

pub const COPY_KNOB_FREQ: &str = "频率";
pub const COPY_KNOB_SHAPE: &str = "波形";
pub const COPY_KNOB_PWM: &str = "脉宽";
pub const COPY_KNOB_CUTOFF: &str = "截止";
pub const COPY_KNOB_RESONANCE: &str = "共振";
pub const COPY_KNOB_DRIVE: &str = "驱动";
pub const COPY_KNOB_ATTACK: &str = "起音";
pub const COPY_KNOB_DECAY: &str = "衰减";
pub const COPY_KNOB_SUSTAIN: &str = "延音";
pub const COPY_KNOB_RELEASE: &str = "释放";
pub const COPY_KNOB_RATE: &str = "速率";
pub const COPY_KNOB_DEPTH: &str = "深度";
pub const COPY_KNOB_GAIN: &str = "增益";
pub const COPY_KNOB_BIAS: &str = "偏置";
pub const COPY_KNOB_NOISE: &str = "噪声";
pub const COPY_KNOB_SLEW: &str = "滑音";
pub const COPY_KNOB_CH1: &str = "通道一";
pub const COPY_KNOB_CH2: &str = "通道二";
pub const COPY_KNOB_MASTER: &str = "主电平";

pub const COPY_PORT_PITCH_IN: &str = "音高";
pub const COPY_PORT_FM_IN: &str = "调频";
pub const COPY_PORT_AUDIO_OUT: &str = "音频";
pub const COPY_PORT_SAW_OUT: &str = "锯齿";
pub const COPY_PORT_AUDIO_IN: &str = "输入";
pub const COPY_PORT_CUTOFF_IN: &str = "截止";
pub const COPY_PORT_LP_OUT: &str = "低通";
pub const COPY_PORT_BP_OUT: &str = "带通";
pub const COPY_PORT_GATE_IN: &str = "门控";
pub const COPY_PORT_TRIG_IN: &str = "触发";
pub const COPY_PORT_ENV_OUT: &str = "包络";
pub const COPY_PORT_SYNC_IN: &str = "同步";
pub const COPY_PORT_LFO_BI_OUT: &str = "双极";
pub const COPY_PORT_LFO_UNI_OUT: &str = "单极";
pub const COPY_PORT_CV_IN: &str = "控制";
pub const COPY_PORT_MIX_OUT: &str = "输出";
pub const COPY_PORT_STEP_OUT: &str = "阶梯";
pub const COPY_PORT_IN_A: &str = "输入甲";
pub const COPY_PORT_IN_B: &str = "输入乙";
pub const COPY_PORT_FB_IN: &str = "反馈";

pub const COPY_SCOPE_TITLE: &str = "实时示波器";
pub const COPY_SCOPE_PEAK_LABEL: &str = "峰值";
pub const COPY_SCOPE_RMS_LABEL: &str = "均方根";
pub const COPY_FEEDBACK_BADGE: &str = "单采样反馈环";
pub const COPY_FEEDBACK_SHORT: &str = "滞后一拍";
pub const COPY_LEGEND_TITLE: &str = "信号色标";

pub const COPY_STATUS_READY: &str = "机架就绪 · 拖拽插孔可预览垂坠跳线，点按模块可选择并重排";
pub const COPY_STATUS_CABLE_SELECTED: &str = "已选中跳线 · 再次点按或执行移除意图即可断开连接";
pub const COPY_STATUS_CABLE_DRAG: &str = "正在拖拽连线 · 移至目标插孔松开即可完成跳线";
pub const COPY_STATUS_MODULE_SELECTED: &str = "已选中模块面板 · 可预览机架导轨重排位置";
pub const COPY_STATUS_FEEDBACK_TOGGLED: &str = "已切换单采样反馈边高亮显示";
pub const COPY_STATUS_KNOB_ADJUSTED: &str = "已派发旋钮参数调节意图";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_DOMAIN_AUDIO,
    COPY_DOMAIN_PITCH,
    COPY_DOMAIN_GATE,
    COPY_DOMAIN_TRIGGER,
    COPY_DOMAIN_CV_BIPOLAR,
    COPY_DOMAIN_CV_UNIPOLAR,
    COPY_MODULE_OSCILLATOR,
    COPY_MODULE_FILTER,
    COPY_MODULE_ENVELOPE,
    COPY_MODULE_LFO,
    COPY_MODULE_AMPLIFIER,
    COPY_MODULE_SAMPLE_HOLD,
    COPY_MODULE_MIXER,
    COPY_MODULE_TITLE_VCO,
    COPY_MODULE_TITLE_VCF,
    COPY_MODULE_TITLE_ADSR,
    COPY_MODULE_TITLE_LFO,
    COPY_MODULE_TITLE_VCA,
    COPY_MODULE_TITLE_SH,
    COPY_MODULE_TITLE_MIXER,
    COPY_KNOB_FREQ,
    COPY_KNOB_SHAPE,
    COPY_KNOB_PWM,
    COPY_KNOB_CUTOFF,
    COPY_KNOB_RESONANCE,
    COPY_KNOB_DRIVE,
    COPY_KNOB_ATTACK,
    COPY_KNOB_DECAY,
    COPY_KNOB_SUSTAIN,
    COPY_KNOB_RELEASE,
    COPY_KNOB_RATE,
    COPY_KNOB_DEPTH,
    COPY_KNOB_GAIN,
    COPY_KNOB_BIAS,
    COPY_KNOB_NOISE,
    COPY_KNOB_SLEW,
    COPY_KNOB_CH1,
    COPY_KNOB_CH2,
    COPY_KNOB_MASTER,
    COPY_PORT_PITCH_IN,
    COPY_PORT_FM_IN,
    COPY_PORT_AUDIO_OUT,
    COPY_PORT_SAW_OUT,
    COPY_PORT_AUDIO_IN,
    COPY_PORT_CUTOFF_IN,
    COPY_PORT_LP_OUT,
    COPY_PORT_BP_OUT,
    COPY_PORT_GATE_IN,
    COPY_PORT_TRIG_IN,
    COPY_PORT_ENV_OUT,
    COPY_PORT_SYNC_IN,
    COPY_PORT_LFO_BI_OUT,
    COPY_PORT_LFO_UNI_OUT,
    COPY_PORT_CV_IN,
    COPY_PORT_MIX_OUT,
    COPY_PORT_STEP_OUT,
    COPY_PORT_IN_A,
    COPY_PORT_IN_B,
    COPY_PORT_FB_IN,
    COPY_SCOPE_TITLE,
    COPY_SCOPE_PEAK_LABEL,
    COPY_SCOPE_RMS_LABEL,
    COPY_FEEDBACK_BADGE,
    COPY_FEEDBACK_SHORT,
    COPY_LEGEND_TITLE,
    COPY_STATUS_READY,
    COPY_STATUS_CABLE_SELECTED,
    COPY_STATUS_CABLE_DRAG,
    COPY_STATUS_MODULE_SELECTED,
    COPY_STATUS_FEEDBACK_TOGGLED,
    COPY_STATUS_KNOB_ADJUSTED,
];

#[must_use]
pub fn format_rack_summary_zh(
    module_count: usize,
    cable_count: usize,
    feedback_count: usize,
) -> String {
    format!("模块 {module_count} · 跳线 {cable_count} · 反馈环 {feedback_count}")
}

#[must_use]
pub fn format_scope_stats_zh(peak: f32, rms: f32) -> String {
    let p = peak.clamp(0.0, 1.5);
    let r = rms.clamp(0.0, 1.5);
    format!("{COPY_SCOPE_PEAK_LABEL} {p:.2} · {COPY_SCOPE_RMS_LABEL} {r:.2}")
}

#[must_use]
pub fn format_hp_badge_zh(hp_width: u8) -> String {
    format!("{hp_width} 格")
}
