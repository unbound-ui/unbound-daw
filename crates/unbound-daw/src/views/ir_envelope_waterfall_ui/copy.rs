use unbound_daw_core::convolution_reverb_studio::IrChannelTopology;

pub const COPY_VIEW_TITLE: &str = "卷积混响频域衰减与包络塑形";
pub const COPY_ACC_ROOT: &str = "卷积混响脉冲波形与三维频域衰减瀑布图工作区";
pub const COPY_ACC_CANVAS: &str = "脉冲响应包络塑形与频域瀑布交互画布";

pub const COPY_MODE_WATERFALL: &str = "频域瀑布";
pub const COPY_MODE_WAVEFORM: &str = "波形包络";
pub const COPY_MODE_DUAL_SPLIT: &str = "双视图";

pub const COPY_TOGGLE_REVERSE: &str = "反转脉冲";
pub const COPY_TOGGLE_DIVIDER: &str = "早晚分界";
pub const COPY_BTN_REMOVE_NODE: &str = "移除节点";

pub const COPY_WATERFALL_HEADING: &str = "三维频域衰减瀑布图";
pub const COPY_WATERFALL_FREQ_AXIS: &str = "频率轴";
pub const COPY_WATERFALL_TIME_AXIS: &str = "衰减时间";
pub const COPY_WATERFALL_LEVEL_AXIS: &str = "能量衰减";

pub const COPY_WAVEFORM_HEADING: &str = "双声道脉冲波形与包络塑形";
pub const COPY_CHANNEL_LEFT: &str = "左声道";
pub const COPY_CHANNEL_RIGHT: &str = "右声道";
pub const COPY_AMP_ENVELOPE_LEGEND: &str = "音量包络";
pub const COPY_FILTER_ENVELOPE_LEGEND: &str = "滤波包络";
pub const COPY_EARLY_REFLECTION_ZONE: &str = "早期反射";
pub const COPY_LATE_REVERB_ZONE: &str = "晚期混响";
pub const COPY_PRE_DELAY_LABEL: &str = "预延迟";

pub const COPY_METERS_HEADING: &str = "实时湿声与闪避";
pub const COPY_WET_LEVEL_LABEL: &str = "湿声电平";
pub const COPY_DUCKING_GR_LABEL: &str = "闪避衰减";
pub const COPY_CROSSFADE_LABEL: &str = "热切换平滑";
pub const COPY_TOPOLOGY_LABEL: &str = "声道架构";
pub const COPY_STATUS_ACTIVE: &str = "运行中";
pub const COPY_STATUS_REVERSED: &str = "已反转";
pub const COPY_STATUS_NORMAL: &str = "正向";
pub const COPY_EMPTY_WATERFALL_HINT: &str = "暂无频域切片数据";
pub const COPY_EMPTY_WAVEFORM_HINT: &str = "暂无脉冲波形预览";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_MODE_WATERFALL,
    COPY_MODE_WAVEFORM,
    COPY_MODE_DUAL_SPLIT,
    COPY_TOGGLE_REVERSE,
    COPY_TOGGLE_DIVIDER,
    COPY_BTN_REMOVE_NODE,
    COPY_WATERFALL_HEADING,
    COPY_WATERFALL_FREQ_AXIS,
    COPY_WATERFALL_TIME_AXIS,
    COPY_WATERFALL_LEVEL_AXIS,
    COPY_WAVEFORM_HEADING,
    COPY_CHANNEL_LEFT,
    COPY_CHANNEL_RIGHT,
    COPY_AMP_ENVELOPE_LEGEND,
    COPY_FILTER_ENVELOPE_LEGEND,
    COPY_EARLY_REFLECTION_ZONE,
    COPY_LATE_REVERB_ZONE,
    COPY_PRE_DELAY_LABEL,
    COPY_METERS_HEADING,
    COPY_WET_LEVEL_LABEL,
    COPY_DUCKING_GR_LABEL,
    COPY_CROSSFADE_LABEL,
    COPY_TOPOLOGY_LABEL,
    COPY_STATUS_ACTIVE,
    COPY_STATUS_REVERSED,
    COPY_STATUS_NORMAL,
    COPY_EMPTY_WATERFALL_HINT,
    COPY_EMPTY_WAVEFORM_HINT,
];

#[must_use]
pub fn topology_short_label(topology: IrChannelTopology) -> &'static str {
    topology.display_name_zh()
}

#[must_use]
pub fn format_pre_delay_readout(pre_delay_ms: f64) -> String {
    let clamped = if pre_delay_ms.is_finite() {
        pre_delay_ms.clamp(0.0, 500.0)
    } else {
        0.0
    };
    format!("预延迟 {clamped:.1} ms")
}

#[must_use]
pub fn format_early_late_badge(split_ms: f64) -> String {
    let clamped = if split_ms.is_finite() {
        split_ms.clamp(10.0, 250.0)
    } else {
        80.0
    };
    format!("分界 {clamped:.0} ms")
}

#[must_use]
pub fn format_db_readout(db: f32) -> String {
    if !db.is_finite() || db <= -90.0 {
        "-96.0 dB".to_string()
    } else {
        format!("{db:+.1} dB")
    }
}

#[must_use]
pub fn format_ducking_readout(reduction_db: f32) -> String {
    let safe = if reduction_db.is_finite() {
        reduction_db.abs().clamp(0.0, 36.0)
    } else {
        0.0
    };
    format!("-{safe:.1} dB")
}

#[must_use]
pub fn format_duration_ms(ms: f64) -> String {
    let safe = if ms.is_finite() && ms >= 0.0 { ms } else { 0.0 };
    if safe >= 1000.0 {
        format!("{:.2} s", safe / 1000.0)
    } else {
        format!("{safe:.0} ms")
    }
}

#[must_use]
pub fn format_waterfall_summary(slice_count: usize, max_time_ms: f64) -> String {
    format!(
        "32 频段 · {slice_count} 切片 · {}",
        format_duration_ms(max_time_ms)
    )
}

#[must_use]
pub fn format_ir_frames_readout(frames: usize, dry_wet_pct: f64) -> String {
    let mix = if dry_wet_pct.is_finite() {
        dry_wet_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("干湿 {mix:.0}% · {frames} 采样")
}
