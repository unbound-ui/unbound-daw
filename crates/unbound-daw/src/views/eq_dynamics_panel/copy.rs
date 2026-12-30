use crate::views::dsp_curves::biquad_response::EqBandKind;

pub const COPY_PANEL_TITLE: &str = "频谱均衡与动态压缩面板";
pub const COPY_PANEL_SUBTITLE: &str = "实时频谱叠加多段均衡交互曲线、压缩动态工作点与增益衰减历史";

pub const COPY_EQ_TITLE: &str = "频谱叠加交互均衡";
pub const COPY_EQ_SPECTRUM_MODE_PREFIX: &str = "频谱模式";
pub const COPY_EQ_SPECTRUM_OFF: &str = "关闭频谱";
pub const COPY_EQ_SPECTRUM_PRE: &str = "处理前";
pub const COPY_EQ_SPECTRUM_POST: &str = "处理后";
pub const COPY_EQ_SPECTRUM_DUAL: &str = "双叠对比";
pub const COPY_EQ_PEAK_HOLD_ON: &str = "峰值保持：开";
pub const COPY_EQ_PEAK_HOLD_OFF: &str = "峰值保持：关";
pub const COPY_EQ_RESET_PEAK_HOLD: &str = "复位频谱峰值";
pub const COPY_EQ_RESET_BAND: &str = "复位频段";
pub const COPY_EQ_RESET_ALL: &str = "全部归零";

pub const COPY_EQ_BAND_PREFIX: &str = "频段";
pub const COPY_EQ_LABEL_TYPE: &str = "滤波类型";
pub const COPY_EQ_LABEL_FREQ: &str = "频率";
pub const COPY_EQ_LABEL_GAIN: &str = "增益";
pub const COPY_EQ_LABEL_Q: &str = "带宽";
pub const COPY_EQ_BAND_ACTIVE: &str = "启用中";
pub const COPY_EQ_BAND_BYPASSED: &str = "已旁通";
pub const COPY_EQ_BAND_SOLO: &str = "独奏";
pub const COPY_EQ_BAND_SOLO_ACTIVE: &str = "独奏中";
pub const COPY_EQ_CLEAR_SOLO: &str = "退出独奏";

pub const COPY_EQ_KIND_HIGH_PASS: &str = "低切滤波";
pub const COPY_EQ_KIND_LOW_SHELF: &str = "低频搁架";
pub const COPY_EQ_KIND_PEAK: &str = "钟形均衡";
pub const COPY_EQ_KIND_HIGH_SHELF: &str = "高频搁架";
pub const COPY_EQ_KIND_LOW_PASS: &str = "高切滤波";

pub const COPY_EQ_INTERACTION_HINT: &str =
    "拖拽节点调节频率与增益，滚轮调节带宽，按住微调键十倍精调，双击复位";
pub const COPY_EQ_LEGEND_PRE: &str = "处理前频谱";
pub const COPY_EQ_LEGEND_POST: &str = "处理后频谱";
pub const COPY_EQ_LEGEND_PEAK: &str = "频谱峰值保持";
pub const COPY_EQ_LEGEND_RESPONSE: &str = "总幅频响应";

pub const COPY_EQ_ACC_CANVAS: &str =
    "频谱叠加多段均衡交互画布，支持拖拽节点、滚轮调带宽、双击复位与独奏旁通";
pub const COPY_EQ_ACC_TOOLBAR: &str = "均衡频段与频谱模式控制栏";

pub const COPY_DYN_TITLE: &str = "动态压缩与增益衰减";
pub const COPY_DYN_TRACK_ACTIVE: &str = "实时遥测追踪中";
pub const COPY_DYN_TRACK_IDLE: &str = "等待信号输入";
pub const COPY_DYN_BYPASS_ON: &str = "压缩已旁通";
pub const COPY_DYN_BYPASS_OFF: &str = "压缩已启用";
pub const COPY_DYN_OPERATING_POINT: &str = "动态工作点";
pub const COPY_DYN_LIVE_GR: &str = "当前衰减";
pub const COPY_DYN_PEAK_GR: &str = "峰值衰减";
pub const COPY_DYN_ACC_SECTION: &str = "动态压缩传递曲线与实时增益衰减历史面板";

pub const COPY_STATUS_READY: &str = "频谱均衡与动态面板已就绪";
pub const COPY_STATUS_BAND_UPDATED: &str = "已更新均衡频段参数";
pub const COPY_STATUS_BAND_RESET: &str = "已复位当前频段参数";
pub const COPY_STATUS_ALL_RESET: &str = "已归零全部均衡频段";
pub const COPY_STATUS_BAND_BYPASS_TOGGLED: &str = "已切换频段旁通状态";
pub const COPY_STATUS_BAND_SOLO_ON: &str = "已开启频段独奏试听";
pub const COPY_STATUS_BAND_SOLO_OFF: &str = "已关闭频段独奏试听";
pub const COPY_STATUS_SPECTRUM_MODE_CHANGED: &str = "已切换实时频谱显示模式";
pub const COPY_STATUS_PEAK_HOLD_RESET: &str = "已复位频谱峰值保持";
pub const COPY_STATUS_DYNAMICS_UPDATED: &str = "已更新压缩动态参数";
pub const COPY_STATUS_GR_RESET: &str = "已复位增益衰减峰值";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_EQ_TITLE,
    COPY_EQ_SPECTRUM_MODE_PREFIX,
    COPY_EQ_SPECTRUM_OFF,
    COPY_EQ_SPECTRUM_PRE,
    COPY_EQ_SPECTRUM_POST,
    COPY_EQ_SPECTRUM_DUAL,
    COPY_EQ_PEAK_HOLD_ON,
    COPY_EQ_PEAK_HOLD_OFF,
    COPY_EQ_RESET_PEAK_HOLD,
    COPY_EQ_RESET_BAND,
    COPY_EQ_RESET_ALL,
    COPY_EQ_BAND_PREFIX,
    COPY_EQ_LABEL_TYPE,
    COPY_EQ_LABEL_FREQ,
    COPY_EQ_LABEL_GAIN,
    COPY_EQ_LABEL_Q,
    COPY_EQ_BAND_ACTIVE,
    COPY_EQ_BAND_BYPASSED,
    COPY_EQ_BAND_SOLO,
    COPY_EQ_BAND_SOLO_ACTIVE,
    COPY_EQ_CLEAR_SOLO,
    COPY_EQ_KIND_HIGH_PASS,
    COPY_EQ_KIND_LOW_SHELF,
    COPY_EQ_KIND_PEAK,
    COPY_EQ_KIND_HIGH_SHELF,
    COPY_EQ_KIND_LOW_PASS,
    COPY_EQ_INTERACTION_HINT,
    COPY_EQ_LEGEND_PRE,
    COPY_EQ_LEGEND_POST,
    COPY_EQ_LEGEND_PEAK,
    COPY_EQ_LEGEND_RESPONSE,
    COPY_EQ_ACC_CANVAS,
    COPY_EQ_ACC_TOOLBAR,
    COPY_DYN_TITLE,
    COPY_DYN_TRACK_ACTIVE,
    COPY_DYN_TRACK_IDLE,
    COPY_DYN_BYPASS_ON,
    COPY_DYN_BYPASS_OFF,
    COPY_DYN_OPERATING_POINT,
    COPY_DYN_LIVE_GR,
    COPY_DYN_PEAK_GR,
    COPY_DYN_ACC_SECTION,
    COPY_STATUS_READY,
    COPY_STATUS_BAND_UPDATED,
    COPY_STATUS_BAND_RESET,
    COPY_STATUS_ALL_RESET,
    COPY_STATUS_BAND_BYPASS_TOGGLED,
    COPY_STATUS_BAND_SOLO_ON,
    COPY_STATUS_BAND_SOLO_OFF,
    COPY_STATUS_SPECTRUM_MODE_CHANGED,
    COPY_STATUS_PEAK_HOLD_RESET,
    COPY_STATUS_DYNAMICS_UPDATED,
    COPY_STATUS_GR_RESET,
];

pub fn eq_panel_band_kind_label(kind: EqBandKind) -> &'static str {
    match kind {
        EqBandKind::HighPass => COPY_EQ_KIND_HIGH_PASS,
        EqBandKind::LowShelf => COPY_EQ_KIND_LOW_SHELF,
        EqBandKind::Peak => COPY_EQ_KIND_PEAK,
        EqBandKind::HighShelf => COPY_EQ_KIND_HIGH_SHELF,
        EqBandKind::LowPass => COPY_EQ_KIND_LOW_PASS,
    }
}

pub fn format_panel_freq_label(freq_hz: f64) -> String {
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(20.0, 20_000.0)
    } else {
        1_000.0
    };
    if f >= 1_000.0 {
        format!("{:.2} kHz", f / 1_000.0)
    } else {
        format!("{f:.0} Hz")
    }
}

pub fn format_panel_gain_label(gain_db: f64) -> String {
    let g = if gain_db.is_finite() {
        gain_db.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    format!("{g:+.1} dB")
}

pub fn format_panel_q_label(q: f64) -> String {
    let clean = if q.is_finite() {
        q.clamp(0.3, 12.0)
    } else {
        1.0
    };
    format!("{clean:.2}")
}

pub fn format_panel_gr_label(gr_db: f32) -> String {
    let clean = if gr_db.is_finite() {
        gr_db.abs().clamp(0.0, 36.0)
    } else {
        0.0
    };
    format!("-{clean:.1} dB")
}
