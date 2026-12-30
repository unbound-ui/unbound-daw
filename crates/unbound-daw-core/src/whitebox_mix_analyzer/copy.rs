use crate::whitebox_mix_analyzer::model::{DiagnosticCategory, DiagnosticSeverity};

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("category.spectral_balance", "频谱平衡"),
    ("category.low_end_mono", "低频单声道一致性"),
    ("category.frequency_masking", "频段遮蔽冲突"),
    ("category.dynamic_range", "动态余量"),
    ("category.sibilance_control", "齿音控制"),
    ("category.resonance_peak", "窄带共振尖峰"),
    ("category.headroom_safety", "峰值余量安全"),
    ("severity.info", "提示"),
    ("severity.notice", "关注"),
    ("severity.warning", "警告"),
    ("severity.critical", "严重"),
    ("rule.tilt_bright.title", "高频能量偏亮"),
    (
        "rule.tilt_bright.rationale",
        "当前频谱倾斜斜率高于目标区间上限，整体听感偏尖锐，建议适度衰减高频架形均衡。",
    ),
    (
        "rule.tilt_bright.evidence",
        "频谱倾斜斜率超过目标上限，高频占比过高。",
    ),
    ("rule.tilt_dark.title", "整体频谱偏暗"),
    (
        "rule.tilt_dark.rationale",
        "当前频谱倾斜斜率低于目标区间下限，清晰度与空气感不足，建议适度提升高频架形均衡。",
    ),
    (
        "rule.tilt_dark.evidence",
        "频谱倾斜斜率低于目标下限，高频能量偏弱。",
    ),
    ("rule.low_end_mono.title", "低频相位相关度偏低"),
    (
        "rule.low_end_mono.rationale",
        "低频声道相关性低于安全阈值，单声道回放时可能出现抵消与低频发虚，建议收窄低频立体声宽度。",
    ),
    (
        "rule.low_end_mono.evidence",
        "低频立体声相关度低于单声道兼容性阈值。",
    ),
    ("rule.masking.title", "中频段遮蔽指数偏高"),
    (
        "rule.masking.rationale",
        "频段遮蔽指数超出建议阈值，主次声部存在能量重叠，建议适度削减中低频浑浊区。",
    ),
    (
        "rule.masking.evidence",
        "频段遮蔽指数高于目标上限，存在听感掩蔽。",
    ),
    ("rule.dynamic_range.title", "动态余量不足"),
    (
        "rule.dynamic_range.rationale",
        "波峰因数低于目标最小值，信号可能存在过度压缩，建议降低压缩比例或抬高阈值。",
    ),
    (
        "rule.dynamic_range.evidence",
        "波峰因数低于建议下限，瞬态冲击力受损。",
    ),
    ("rule.sibilance.title", "齿音能量比偏高"),
    (
        "rule.sibilance.rationale",
        "高频齿音区间能量比例超出建议值，容易产生刺耳听感，建议增加去齿音处理。",
    ),
    (
        "rule.sibilance.evidence",
        "齿音能量比高于安全上限，局部高频过强。",
    ),
    ("rule.resonance.title", "检测到窄带共振尖峰"),
    (
        "rule.resonance.rationale",
        "指定频点出现明显窄带能量突起，建议启用窄带宽陷波均衡进行精准衰减。",
    ),
    ("rule.resonance.evidence", "窄带共振突起幅度超过目标阈值。"),
    ("rule.headroom.title", "真实峰值超出余量上限"),
    (
        "rule.headroom.rationale",
        "真实峰值高于安全上限，存在削波与解码失真风险，建议下调输出增益。",
    ),
    (
        "rule.headroom.evidence",
        "真实峰值超过安全顶限，必须优先降低电平。",
    ),
];

pub fn lookup_copy(key: &str) -> Option<&'static str> {
    UI_COPY_CATALOG
        .iter()
        .find(|(entry_key, _)| *entry_key == key)
        .map(|(_, text)| *text)
}

pub fn category_label(category: DiagnosticCategory) -> &'static str {
    match category {
        DiagnosticCategory::SpectralBalance => "频谱平衡",
        DiagnosticCategory::LowEndMono => "低频单声道一致性",
        DiagnosticCategory::FrequencyMasking => "频段遮蔽冲突",
        DiagnosticCategory::DynamicRange => "动态余量",
        DiagnosticCategory::SibilanceControl => "齿音控制",
        DiagnosticCategory::ResonancePeak => "窄带共振尖峰",
        DiagnosticCategory::HeadroomSafety => "峰值余量安全",
    }
}

pub fn severity_label(severity: DiagnosticSeverity) -> &'static str {
    match severity {
        DiagnosticSeverity::Info => "提示",
        DiagnosticSeverity::Notice => "关注",
        DiagnosticSeverity::Warning => "警告",
        DiagnosticSeverity::Critical => "严重",
    }
}
