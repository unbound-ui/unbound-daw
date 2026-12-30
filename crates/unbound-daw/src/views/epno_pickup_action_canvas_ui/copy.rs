use crate::views::epno_pickup_action_canvas_ui::state::EpnoCanvasModelKind;
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "机电电钢拾音与击弦主画布";
pub const COPY_VIEW_SUBTITLE: &str =
    "剖面拾音器与音叉振动几何、偶极子非线性传递曲线、八段泛音与立体声颤音";
pub const COPY_FOOTER_HINT: &str =
    "拖拽磁极十字准星调节水平偏移与垂直间距 · 实时观测泛音与吠叫强度变化";

pub const COPY_PICKUP_PANEL_TITLE: &str = "剖面拾音器与音叉几何画布";
pub const COPY_PICKUP_LEGEND_VIBRATION: &str = "实时振动偏移";
pub const COPY_PICKUP_LEGEND_FLUX: &str = "磁通感应弧线";
pub const COPY_PICKUP_LEGEND_CROSSHAIR: &str = "拾音磁极准星";

pub const COPY_READOUT_HORIZONTAL_OFFSET: &str = "水平偏移";
pub const COPY_READOUT_VERTICAL_DISTANCE: &str = "垂直间距";
pub const COPY_READOUT_BARK_INTENSITY: &str = "吠叫强度";
pub const COPY_READOUT_ACTIVE_VOICES: &str = "发声复音";

pub const COPY_STRUCTURE_TINE_STAGE: &str = "音叉尖端与共鸣音条";
pub const COPY_STRUCTURE_TINE_MARK: &str = "高刚性音叉与双极磁芯";
pub const COPY_STRUCTURE_REED_200A: &str = "金属簧片与梳状静电极板";
pub const COPY_STRUCTURE_CLAV_D6: &str = "橡胶砧切向击弦与双轨拾音";

pub const COPY_TRANSFER_PANEL_TITLE: &str = "非线性传递曲线与八段谐波";
pub const COPY_TRANSFER_SUBTITLE_CURVE: &str = "偶极子磁通传递曲线";
pub const COPY_TRANSFER_SUBTITLE_HARMONIC: &str = "泛音阶次能量柱";
pub const COPY_TRANSFER_AXIS_IN: &str = "振动位移";
pub const COPY_TRANSFER_AXIS_OUT: &str = "感应电压";
pub const COPY_HARMONIC_LEGEND_FUND: &str = "基频";
pub const COPY_HARMONIC_LEGEND_EVEN: &str = "偶次泛音";
pub const COPY_HARMONIC_LEGEND_ODD: &str = "奇次泛音";

pub const COPY_VELOCITY_PANEL_TITLE: &str = "力度曲线与立体声颤音";
pub const COPY_VELOCITY_SUBTITLE_CURVE: &str = "力度曲线";
pub const COPY_VELOCITY_AXIS_IN: &str = "按键力度";
pub const COPY_VELOCITY_AXIS_OUT: &str = "击弦能量";
pub const COPY_TREMOLO_SUBTITLE: &str = "颤音摆动相位";
pub const COPY_TREMOLO_LEFT: &str = "左";
pub const COPY_TREMOLO_CENTER: &str = "中";
pub const COPY_TREMOLO_RIGHT: &str = "右";
pub const COPY_METER_SUBTITLE: &str = "输出峰值";
pub const COPY_METER_LEFT: &str = "左声道";
pub const COPY_METER_RIGHT: &str = "右声道";

pub const COPY_ACC_ROOT: &str = "机电电钢拾音与击弦主画布容器";
pub const COPY_ACC_CANVAS: &str = "交互式剖面拾音器几何、非线性传递曲线、八段谐波与立体声颤音画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_PICKUP_PANEL_TITLE,
    COPY_PICKUP_LEGEND_VIBRATION,
    COPY_PICKUP_LEGEND_FLUX,
    COPY_PICKUP_LEGEND_CROSSHAIR,
    COPY_READOUT_HORIZONTAL_OFFSET,
    COPY_READOUT_VERTICAL_DISTANCE,
    COPY_READOUT_BARK_INTENSITY,
    COPY_READOUT_ACTIVE_VOICES,
    COPY_STRUCTURE_TINE_STAGE,
    COPY_STRUCTURE_TINE_MARK,
    COPY_STRUCTURE_REED_200A,
    COPY_STRUCTURE_CLAV_D6,
    COPY_TRANSFER_PANEL_TITLE,
    COPY_TRANSFER_SUBTITLE_CURVE,
    COPY_TRANSFER_SUBTITLE_HARMONIC,
    COPY_TRANSFER_AXIS_IN,
    COPY_TRANSFER_AXIS_OUT,
    COPY_HARMONIC_LEGEND_FUND,
    COPY_HARMONIC_LEGEND_EVEN,
    COPY_HARMONIC_LEGEND_ODD,
    COPY_VELOCITY_PANEL_TITLE,
    COPY_VELOCITY_SUBTITLE_CURVE,
    COPY_VELOCITY_AXIS_IN,
    COPY_VELOCITY_AXIS_OUT,
    COPY_TREMOLO_SUBTITLE,
    COPY_TREMOLO_LEFT,
    COPY_TREMOLO_CENTER,
    COPY_TREMOLO_RIGHT,
    COPY_METER_SUBTITLE,
    COPY_METER_LEFT,
    COPY_METER_RIGHT,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "暗夜工作室",
        DawThemeId::Light => "日光工作室",
        DawThemeId::WarmAnalog => "暖模拟硬件",
        DawThemeId::HighContrast => "高对比无障碍",
    }
}

#[must_use]
pub const fn model_name_zh(model: EpnoCanvasModelKind) -> &'static str {
    match model {
        EpnoCanvasModelKind::Stage1973Tine => "七三舞台音叉",
        EpnoCanvasModelKind::MarkI1978Bark => "标志款咆哮音叉",
        EpnoCanvasModelKind::Reed200AClassic => "二百型静电簧片",
        EpnoCanvasModelKind::ClavinetD6Funk => "六型切向击弦",
    }
}

#[must_use]
pub const fn model_structure_caption_zh(model: EpnoCanvasModelKind) -> &'static str {
    match model {
        EpnoCanvasModelKind::Stage1973Tine => COPY_STRUCTURE_TINE_STAGE,
        EpnoCanvasModelKind::MarkI1978Bark => COPY_STRUCTURE_TINE_MARK,
        EpnoCanvasModelKind::Reed200AClassic => COPY_STRUCTURE_REED_200A,
        EpnoCanvasModelKind::ClavinetD6Funk => COPY_STRUCTURE_CLAV_D6,
    }
}

#[must_use]
pub fn format_offset_zh(offset: f32) -> String {
    let v = if offset.is_finite() {
        offset.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let mm = v * 2.5;
    if mm >= 0.0 {
        format!("+{mm:.2} 毫米")
    } else {
        format!("{mm:.2} 毫米")
    }
}

#[must_use]
pub fn format_vertical_distance_zh(distance: f32) -> String {
    let v = if distance.is_finite() {
        distance.clamp(0.1, 1.0)
    } else {
        0.35
    };
    let mm = v * 3.0;
    format!("{mm:.2} 毫米")
}

#[must_use]
pub fn format_bark_percent_zh(intensity: f32) -> String {
    let v = if intensity.is_finite() {
        intensity.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!("{v:.0}%")
}

#[must_use]
pub fn format_voices_zh(voices: u8) -> String {
    format!("{} / 32 声部", voices.min(32))
}

#[must_use]
pub fn format_harmonic_order_zh(order_1based: usize) -> String {
    if order_1based <= 1 {
        "基频".to_owned()
    } else {
        format!("{order_1based}次")
    }
}

#[must_use]
pub fn format_tremolo_rate_depth_zh(rate_hz: f32, depth: f32) -> String {
    let r = if rate_hz.is_finite() {
        rate_hz.clamp(0.5, 14.0)
    } else {
        4.2
    };
    let d = if depth.is_finite() {
        depth.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!("{r:.1} 赫兹 · {d:.0}%")
}

#[must_use]
pub fn format_velocity_curve_zh(curve: f32) -> String {
    let v = if curve.is_finite() {
        curve.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if v > 0.15 {
        format!("重击偏置 +{:.0}%", v * 100.0)
    } else if v < -0.15 {
        format!("柔触偏置 {:.0}%", v * 100.0)
    } else {
        "均衡线性".to_owned()
    }
}

#[must_use]
pub fn format_peak_db_zh(linear_peak: f32) -> String {
    let p = if linear_peak.is_finite() {
        linear_peak.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if p <= 0.001 {
        "-60.0 分贝".to_owned()
    } else {
        let db = (20.0 * p.log10()).clamp(-60.0, 0.0);
        format!("{db:.1} 分贝")
    }
}
