pub const COPY_DIALOG_TITLE: &str = "总谱导出设置";
pub const COPY_DIALOG_SUBTITLE: &str = "排版格式配置、导出前预检清单与批量声部分谱导出";
pub const COPY_ACC_ROOT: &str = "总谱导出配置面板主容器";
pub const COPY_ACC_CANVAS: &str = "总谱导出配置、预检清单与批量声部导出画布";

pub const COPY_SECTION_FORMAT: &str = "导出格式";
pub const COPY_SECTION_PAPER: &str = "纸张规格";
pub const COPY_SECTION_ORIENTATION: &str = "页面方向";
pub const COPY_SECTION_SCOPE: &str = "导出范围与分谱";
pub const COPY_SECTION_PREFLIGHT: &str = "导出前预检清单";
pub const COPY_SECTION_PROGRESS: &str = "导出进度与执行";

pub const COPY_FORMAT_XML: &str = "乐谱交换格式四版";
pub const COPY_FORMAT_PDF: &str = "矢量印刷文档";
pub const COPY_FORMAT_SVG: &str = "多页矢量图稿";

pub const COPY_PAPER_A4: &str = "国际标准四号纸";
pub const COPY_PAPER_A3: &str = "国际标准三号纸";
pub const COPY_PAPER_LETTER: &str = "北美信纸规格";
pub const COPY_PAPER_TABLOID: &str = "北美小报规格";
pub const COPY_PAPER_B4: &str = "国际标准四开纸";

pub const COPY_ORIENT_PORTRAIT: &str = "纵向排版";
pub const COPY_ORIENT_LANDSCAPE: &str = "横向排版";

pub const COPY_TOGGLE_FULL_SCORE: &str = "包含完整总谱";
pub const COPY_TOGGLE_BATCH_PARTS: &str = "批量导出分谱";
pub const COPY_BTN_EXPORT_SCORE: &str = "导出总谱";
pub const COPY_BTN_CANCEL_EXPORT: &str = "取消导出";

pub const COPY_PREFLIGHT_PASSED: &str = "预检通过";
pub const COPY_PREFLIGHT_WARNING: &str = "发现版面告警";
pub const COPY_PREFLIGHT_ERROR: &str = "发现阻断错误";
pub const COPY_PREFLIGHT_EMPTY: &str = "暂无预检条目";

pub const COPY_SEVERITY_PASS: &str = "通过";
pub const COPY_SEVERITY_WARN: &str = "告警";
pub const COPY_SEVERITY_ERR: &str = "错误";

pub const COPY_HINT_EXPORT_READY: &str = "配置已就绪，可执行总谱与分谱导出";
pub const COPY_HINT_EXPORT_RUNNING: &str = "正在生成乐谱矢量文件，请稍候";
pub const COPY_HINT_EXPORT_DONE: &str = "全部所选乐谱文件已完成导出";
pub const COPY_HINT_EXPORT_BLOCKED: &str = "存在阻断性预检错误，请先修正后再导出";

pub const COPY_LABEL_PROGRESS: &str = "当前进度";
pub const COPY_LABEL_PART_MODE_ON: &str = "将按声部逐一输出独立分谱文件";
pub const COPY_LABEL_PART_MODE_OFF: &str = "仅输出总谱文件，不拆分独立声部";
pub const COPY_LABEL_SCOPE_BOTH: &str = "总谱与批量分谱同时导出";
pub const COPY_LABEL_SCOPE_FULL_ONLY: &str = "仅导出完整总谱";
pub const COPY_LABEL_SCOPE_PARTS_ONLY: &str = "仅批量导出独立分谱";
pub const COPY_LABEL_SCOPE_NONE: &str = "尚未选择导出内容";

pub const COPY_DEFAULT_PREFLIGHT_PAGE: &str = "纸张边距与谱表线距符合排版要求";
pub const COPY_DEFAULT_PREFLIGHT_PARTS: &str = "全部已启用声部均具备有效谱号配置";
pub const COPY_DEFAULT_PREFLIGHT_OVERFLOW: &str = "第三小节高音区存在轻度谱面拥挤建议";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_DIALOG_TITLE,
    COPY_DIALOG_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_SECTION_FORMAT,
    COPY_SECTION_PAPER,
    COPY_SECTION_ORIENTATION,
    COPY_SECTION_SCOPE,
    COPY_SECTION_PREFLIGHT,
    COPY_SECTION_PROGRESS,
    COPY_FORMAT_XML,
    COPY_FORMAT_PDF,
    COPY_FORMAT_SVG,
    COPY_PAPER_A4,
    COPY_PAPER_A3,
    COPY_PAPER_LETTER,
    COPY_PAPER_TABLOID,
    COPY_PAPER_B4,
    COPY_ORIENT_PORTRAIT,
    COPY_ORIENT_LANDSCAPE,
    COPY_TOGGLE_FULL_SCORE,
    COPY_TOGGLE_BATCH_PARTS,
    COPY_BTN_EXPORT_SCORE,
    COPY_BTN_CANCEL_EXPORT,
    COPY_PREFLIGHT_PASSED,
    COPY_PREFLIGHT_WARNING,
    COPY_PREFLIGHT_ERROR,
    COPY_PREFLIGHT_EMPTY,
    COPY_SEVERITY_PASS,
    COPY_SEVERITY_WARN,
    COPY_SEVERITY_ERR,
    COPY_HINT_EXPORT_READY,
    COPY_HINT_EXPORT_RUNNING,
    COPY_HINT_EXPORT_DONE,
    COPY_HINT_EXPORT_BLOCKED,
    COPY_LABEL_PROGRESS,
    COPY_LABEL_PART_MODE_ON,
    COPY_LABEL_PART_MODE_OFF,
    COPY_LABEL_SCOPE_BOTH,
    COPY_LABEL_SCOPE_FULL_ONLY,
    COPY_LABEL_SCOPE_PARTS_ONLY,
    COPY_LABEL_SCOPE_NONE,
    COPY_DEFAULT_PREFLIGHT_PAGE,
    COPY_DEFAULT_PREFLIGHT_PARTS,
    COPY_DEFAULT_PREFLIGHT_OVERFLOW,
];

pub const FORMAT_LABELS: [&str; 3] = [COPY_FORMAT_XML, COPY_FORMAT_PDF, COPY_FORMAT_SVG];

pub const PAPER_LABELS: [&str; 5] = [
    COPY_PAPER_A4,
    COPY_PAPER_A3,
    COPY_PAPER_LETTER,
    COPY_PAPER_TABLOID,
    COPY_PAPER_B4,
];

#[must_use]
pub fn format_label(index: usize) -> &'static str {
    FORMAT_LABELS[index % FORMAT_LABELS.len()]
}

#[must_use]
pub fn paper_label(index: usize) -> &'static str {
    PAPER_LABELS[index % PAPER_LABELS.len()]
}

#[must_use]
pub fn format_progress_percent(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let percent = (clamped * 100.0).round() as u32;
    format!("{percent}%")
}
