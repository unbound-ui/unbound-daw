#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GrooveSpiralCopyKey {
    PanelTitle,
    SideALabel,
    SideBLabel,
    InnerRiskLegend,
    PitchCurveLegend,
    CapacityWarningBadge,
}

pub const UI_COPY_CATALOG: &[(GrooveSpiralCopyKey, &str)] = &[
    (GrooveSpiralCopyKey::PanelTitle, "A/B 面沟槽排布与螺线预览"),
    (GrooveSpiralCopyKey::SideALabel, "A 面"),
    (GrooveSpiralCopyKey::SideBLabel, "B 面"),
    (GrooveSpiralCopyKey::InnerRiskLegend, "内圈失真热区"),
    (GrooveSpiralCopyKey::PitchCurveLegend, "变距曲线 (LPI)"),
    (GrooveSpiralCopyKey::CapacityWarningBadge, "容量告警"),
];

#[must_use]
pub fn copy_for(key: GrooveSpiralCopyKey) -> &'static str {
    for (entry_key, text) in UI_COPY_CATALOG {
        if *entry_key == key {
            return text;
        }
    }
    ""
}
