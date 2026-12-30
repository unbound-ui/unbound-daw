pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "数字音频水印嵌入控制台"),
    (
        "panel_subtitle",
        "不可感知版权水印、载荷校验与试听防盗策略编排",
    ),
    ("status_ready", "策略就绪"),
    ("status_guard_on", "防盗保护已启用"),
    ("status_guard_off", "防盗保护已停用"),
    ("section_scheme", "水印嵌入方案"),
    ("scheme_spread", "扩频水印"),
    ("scheme_echo", "回声隐藏"),
    ("scheme_hybrid", "双核混合"),
    ("scheme_hint_spread", "抗重采样与有损压缩"),
    ("scheme_hint_echo", "高隐蔽度双核延迟"),
    ("scheme_hint_hybrid", "兼顾鲁棒性与听感透明"),
    ("section_strength", "嵌入强度控制"),
    ("strength_label", "目标嵌入强度"),
    ("strength_unit", "分贝"),
    ("strength_guide", "推荐透明阈值"),
    ("section_identity", "版权载荷与编码"),
    ("isrc_label", "国际标准录音代码"),
    ("isrc_valid", "格式校验通过"),
    ("isrc_invalid", "格式待修正"),
    ("payload_crc_hint", "启用帧级校验防篡改"),
    ("section_guard", "试听防盗策略"),
    ("guard_toggle_label", "周期提示音保护"),
    ("guard_interval_label", "触发间隔时间"),
    ("guard_interval_unit", "秒"),
    ("guard_level_label", "提示音电平"),
    ("guard_level_unit", "满刻度分贝"),
    ("section_timeline", "保护时间线预览"),
    ("timeline_axis_start", "起点"),
    ("timeline_axis_end", "六十秒窗口"),
    ("timeline_marker_hint", "竖线表示防盗提示音触发点"),
    ("footer_prefix", "当前方案"),
    ("footer_budget_ok", "渲染预算正常"),
];

#[must_use]
pub fn copy_value(key: &str) -> &'static str {
    let mut index = 0;
    while index < UI_COPY_CATALOG.len() {
        let entry = UI_COPY_CATALOG[index];
        if entry.0 == key {
            return entry.1;
        }
        index += 1;
    }
    ""
}
