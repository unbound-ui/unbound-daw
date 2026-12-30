pub const COPY_VIEW_TITLE: &str = "频谱波表与粒子云画布";
pub const COPY_VIEW_SUBTITLE: &str = "等轴测波表地形 · 实时频谱剖面 · 粒子播头群落";

pub const COPY_MODE_ISOMETRIC: &str = "等轴测地形";
pub const COPY_MODE_SPECTRUM: &str = "频谱剖面";
pub const COPY_MODE_OVERLAY: &str = "双层叠加";

pub const COPY_WINDOW_HANN: &str = "汉宁窗";
pub const COPY_WINDOW_TUKEY: &str = "图基窗";
pub const COPY_WINDOW_BLACKMAN: &str = "布莱克曼窗";
pub const COPY_WINDOW_GAUSSIAN: &str = "高斯窗";

pub const COPY_TERRAIN_PANEL_TITLE: &str = "等轴测三维波表地形";
pub const COPY_SPECTRUM_PANEL_TITLE: &str = "实时频谱剖面与共振峰包络";
pub const COPY_FORMANT_HANDLE_LABEL: &str = "共振峰拖拽柄";

pub const COPY_LEGEND_FORWARD: &str = "正向粒子";
pub const COPY_LEGEND_REVERSE: &str = "倒放粒子";
pub const COPY_LEGEND_FORMANT: &str = "共振峰包络";
pub const COPY_LEGEND_ACTIVE_FRAME: &str = "当前激活帧";

pub const COPY_THEME_DARK: &str = "深色工作室";
pub const COPY_THEME_LIGHT: &str = "浅色工作室";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比度";

pub const COPY_FOOTER_HINT: &str = "拖拽地形扫表 · 拖拽手柄调共振峰 · 点击胶囊切视角与窗形";
pub const COPY_ACC_ROOT: &str = "频谱波表与粒子云画布根容器";
pub const COPY_ACC_CANVAS: &str = "频谱波表与粒子云实时绘制画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_MODE_ISOMETRIC,
    COPY_MODE_SPECTRUM,
    COPY_MODE_OVERLAY,
    COPY_WINDOW_HANN,
    COPY_WINDOW_TUKEY,
    COPY_WINDOW_BLACKMAN,
    COPY_WINDOW_GAUSSIAN,
    COPY_TERRAIN_PANEL_TITLE,
    COPY_SPECTRUM_PANEL_TITLE,
    COPY_FORMANT_HANDLE_LABEL,
    COPY_LEGEND_FORWARD,
    COPY_LEGEND_REVERSE,
    COPY_LEGEND_FORMANT,
    COPY_LEGEND_ACTIVE_FRAME,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HC,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub fn format_frame_readout_zh(frame_one_based: usize, total_frames: usize) -> String {
    let clamped = frame_one_based.clamp(1, total_frames.max(1));
    format!("第 {clamped}/{total_frames} 帧")
}

#[must_use]
pub fn format_active_grains_zh(active: usize, max_grains: usize) -> String {
    let clamped = active.min(max_grains);
    format!("活跃粒子 {clamped}/{max_grains}")
}

#[must_use]
pub fn format_formant_window_badge_zh(semitones: f32, window_label: &str) -> String {
    let safe = if semitones.is_finite() {
        semitones.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if safe > 0.05 {
        format!("共振峰 +{safe:.1} 半音 · {window_label}")
    } else if safe < -0.05 {
        format!("共振峰 {safe:.1} 半音 · {window_label}")
    } else {
        format!("共振峰 0.0 半音 · {window_label}")
    }
}

#[must_use]
pub fn format_harmonic_tilt_zh(tilt: f32) -> String {
    let safe = if tilt.is_finite() {
        tilt.clamp(-2.0, 2.0)
    } else {
        0.0
    };
    if safe > 0.005 {
        format!("谐波倾斜 +{safe:.2}")
    } else if safe < -0.005 {
        format!("谐波倾斜 {safe:.2}")
    } else {
        String::from("谐波倾斜 0.00")
    }
}

#[must_use]
pub fn format_morph_percent_zh(position_norm: f32) -> String {
    let safe = if position_norm.is_finite() {
        position_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (safe * 100.0).round() as u32;
    format!("扫表进度 {pct}%")
}
