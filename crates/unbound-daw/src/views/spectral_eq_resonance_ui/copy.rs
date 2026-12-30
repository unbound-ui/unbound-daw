pub const COPY_ACC_ROOT: &str = "频谱动态均衡与共振抑制差值画布工作台";
pub const COPY_ACC_CANVAS: &str =
    "高帧率对数频谱分析仪、掩蔽碰撞高亮热力带、十二节点动态均衡曲线与频谱共振抑制差值画布";

pub const COPY_VIEW_TITLE: &str = "频谱动态均衡";
pub const COPY_VIEW_SUBTITLE: &str = "高帧率对数频谱 · 十二节点动态均衡 · 频谱共振抑制差值";

pub const COPY_RESONANCE_TITLE: &str = "共振抑制";
pub const COPY_RESONANCE_ENABLED: &str = "共振抑制开";
pub const COPY_RESONANCE_BYPASS: &str = "共振抑制关";
pub const COPY_MODE_SOFT: &str = "柔顺模式";
pub const COPY_MODE_PRECISE: &str = "精准模式";

pub const COPY_PARAM_DEPTH: &str = "深度";
pub const COPY_PARAM_SHARPNESS: &str = "锐度";
pub const COPY_PARAM_SELECTIVITY: &str = "选择性";

pub const COPY_TOGGLE_SIDECHAIN: &str = "侧链叠加";
pub const COPY_TOGGLE_COLLISION: &str = "掩蔽碰撞高亮";

pub const COPY_CHANNEL_STEREO: &str = "立体声";
pub const COPY_CHANNEL_MID: &str = "中置";
pub const COPY_CHANNEL_SIDE: &str = "侧翼";
pub const COPY_CHANNEL_LEFT: &str = "左声道";
pub const COPY_CHANNEL_RIGHT: &str = "右声道";

pub const COPY_DYNAMIC_RANGE_LABEL: &str = "动态范围";
pub const COPY_STATIC_GAIN_LABEL: &str = "静态增益";
pub const COPY_LIVE_OFFSET_LABEL: &str = "实时偏移";
pub const COPY_FREQ_LABEL: &str = "中心频率";
pub const COPY_SOLO_BADGE: &str = "独奏";
pub const COPY_ENABLED_BADGE: &str = "启用";
pub const COPY_BYPASSED_BADGE: &str = "旁路";
pub const COPY_WEIGHT_ANCHOR_LABEL: &str = "共振权重";

pub const COPY_LEGEND_MAIN_SPEC: &str = "主轨频谱";
pub const COPY_LEGEND_SIDECHAIN: &str = "侧链轮廓";
pub const COPY_LEGEND_STATIC_EQ: &str = "静态曲线";
pub const COPY_LEGEND_DYNAMIC_EQ: &str = "动态响应";
pub const COPY_LEGEND_RESONANCE: &str = "共振衰减差值";
pub const COPY_LEGEND_COLLISION: &str = "掩蔽冲突带";

pub const COPY_STATUS_READY: &str =
    "频谱动态均衡画布就绪 · 支持节点拖拽、动态范围调节与频谱共振权重微调";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_RESONANCE_TITLE,
    COPY_RESONANCE_ENABLED,
    COPY_RESONANCE_BYPASS,
    COPY_MODE_SOFT,
    COPY_MODE_PRECISE,
    COPY_PARAM_DEPTH,
    COPY_PARAM_SHARPNESS,
    COPY_PARAM_SELECTIVITY,
    COPY_TOGGLE_SIDECHAIN,
    COPY_TOGGLE_COLLISION,
    COPY_CHANNEL_STEREO,
    COPY_CHANNEL_MID,
    COPY_CHANNEL_SIDE,
    COPY_CHANNEL_LEFT,
    COPY_CHANNEL_RIGHT,
    COPY_DYNAMIC_RANGE_LABEL,
    COPY_STATIC_GAIN_LABEL,
    COPY_LIVE_OFFSET_LABEL,
    COPY_FREQ_LABEL,
    COPY_SOLO_BADGE,
    COPY_ENABLED_BADGE,
    COPY_BYPASSED_BADGE,
    COPY_WEIGHT_ANCHOR_LABEL,
    COPY_LEGEND_MAIN_SPEC,
    COPY_LEGEND_SIDECHAIN,
    COPY_LEGEND_STATIC_EQ,
    COPY_LEGEND_DYNAMIC_EQ,
    COPY_LEGEND_RESONANCE,
    COPY_LEGEND_COLLISION,
    COPY_STATUS_READY,
];

#[must_use]
pub fn format_freq_hz_zh(freq_hz: f32) -> String {
    let safe = if freq_hz.is_finite() {
        freq_hz.clamp(20.0, 20_000.0)
    } else {
        1000.0
    };
    if safe >= 1000.0 {
        let khz = safe / 1000.0;
        if khz >= 10.0 {
            format!("{khz:.1} kHz")
        } else {
            format!("{khz:.2} kHz")
        }
    } else {
        format!("{} Hz", safe.round() as u32)
    }
}

#[must_use]
pub fn format_db_signed(db: f32) -> String {
    let safe = if db.is_finite() {
        db.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if safe.abs() < 0.05 {
        "0.0 dB".to_string()
    } else if safe > 0.0 {
        format!("+{safe:.1} dB")
    } else {
        format!("{safe:.1} dB")
    }
}

#[must_use]
pub fn format_percent_norm(norm: f32) -> String {
    let safe = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{}%", (safe * 100.0).round() as u32)
}

#[must_use]
pub fn format_node_label_zh(node_id: u8) -> String {
    format!("节点 {node_id}")
}

#[must_use]
pub fn format_weight_anchor_label_zh(index: u8) -> String {
    format!("权重 {}", index.saturating_add(1))
}
