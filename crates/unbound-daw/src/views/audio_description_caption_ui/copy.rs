pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "口述影像与辅助字幕时间轴"),
    ("tab_all", "全部轨道"),
    ("tab_ad", "口述影像"),
    ("tab_sdh", "听障字幕"),
    ("tab_issues", "仅看告警"),
    ("col_timecode", "时间码"),
    ("col_tag", "语义标签"),
    ("col_speaker", "说话人"),
    ("col_text", "字幕与声效描述"),
    ("col_cps", "语速"),
    ("badge_compliant", "合规"),
    ("badge_over_cps", "语速超限"),
    ("badge_overlap", "时间重叠"),
    ("badge_gap_warn", "间隙不足"),
    ("action_export_vtt", "导出 WebVTT"),
    ("action_export_srt", "导出 SRT"),
    ("action_toggle_duck", "联动旁白闪避"),
    ("empty_state", "当前暂无口述影像或辅助字幕条目"),
];

pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}
