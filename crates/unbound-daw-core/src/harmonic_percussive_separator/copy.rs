use super::model::{MaskCurveKind, SeparationMode, StemLaneKind};

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "本地白盒谐波瞬态分离调度器"),
    ("subtitle", "确定性中值比率软掩码与中侧分解方案配置"),
    ("mode_hpss_only", "仅谐波瞬态"),
    ("mode_mid_side_only", "仅中侧分解"),
    ("mode_hpss_and_ms", "谐波瞬态 + 中侧"),
    ("lane_harmonic_mid", "谐波 · 中置"),
    ("lane_harmonic_side", "谐波 · 侧边"),
    ("lane_percussive_mid", "瞬态 · 中置"),
    ("lane_percussive_side", "瞬态 · 侧边"),
    ("mask_wiener_power", "维纳功率掩码"),
    ("mask_soft_ratio", "软比率掩码"),
    ("mask_binary_clamp", "硬阈值掩码"),
    ("section_schedule", "分帧调度计划"),
    ("section_bands", "频段规则调度"),
    ("empty_band_rules", "当前未配置频段规则"),
    ("status_ready", "调度计划就绪"),
];

pub const fn separation_mode_label(mode: SeparationMode) -> &'static str {
    match mode {
        SeparationMode::HpssOnly => "仅谐波瞬态",
        SeparationMode::MidSideOnly => "仅中侧分解",
        SeparationMode::HpssAndMidSide => "谐波瞬态 + 中侧",
    }
}

pub const fn stem_lane_label(lane: StemLaneKind) -> &'static str {
    match lane {
        StemLaneKind::HarmonicMid => "谐波 · 中置",
        StemLaneKind::HarmonicSide => "谐波 · 侧边",
        StemLaneKind::PercussiveMid => "瞬态 · 中置",
        StemLaneKind::PercussiveSide => "瞬态 · 侧边",
    }
}

pub const fn mask_curve_label(curve: MaskCurveKind) -> &'static str {
    match curve {
        MaskCurveKind::WienerPower => "维纳功率掩码",
        MaskCurveKind::SoftRatio => "软比率掩码",
        MaskCurveKind::BinaryClamp => "硬阈值掩码",
    }
}
