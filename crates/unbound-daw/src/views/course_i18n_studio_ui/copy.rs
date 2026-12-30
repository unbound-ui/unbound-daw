use crate::views::course_i18n_studio_ui::state::{
    AssertionStatus, LocaleTag, StudioTab, TermDomain, TermIssueKind,
};

pub const COPY_STUDIO_TITLE: &str = "课程与多语言工作室";
pub const COPY_STUDIO_SUBTITLE: &str = "互动教学关卡评估与多语言术语审校中心";
pub const COPY_TAB_COURSE: &str = "互动课程";
pub const COPY_TAB_TERMINOLOGY: &str = "术语本地化";
pub const COPY_COURSE_PROGRESS_TITLE: &str = "课程完成进度";
pub const COPY_COURSE_LESSON_LIST_TITLE: &str = "关卡目录";
pub const COPY_COURSE_STEP_INSTRUCTION_LABEL: &str = "当前步骤指引";
pub const COPY_COURSE_HINT_EXPAND: &str = "展开提示";
pub const COPY_COURSE_HINT_COLLAPSE: &str = "收起提示";
pub const COPY_COURSE_ASSERTIONS_HEADER: &str = "通关校验清单";
pub const COPY_COURSE_SCORE_PREFIX: &str = "当前得分";
pub const COPY_STATUS_PASSED: &str = "已通过";
pub const COPY_STATUS_FAILED: &str = "未通过";
pub const COPY_STATUS_PENDING: &str = "待校验";
pub const COPY_TERM_COVERAGE_LABEL: &str = "译文覆盖率";
pub const COPY_TERM_DOMAIN_ALL: &str = "全部领域";
pub const COPY_TERM_COL_KEY: &str = "术语键名";
pub const COPY_TERM_COL_DOMAIN: &str = "所属领域";
pub const COPY_TERM_COL_SOURCE: &str = "简体源文";
pub const COPY_TERM_COL_TARGET: &str = "目标译文";
pub const COPY_TERM_COL_ISSUE: &str = "审校状态";
pub const COPY_TERM_PREVIEW_HEADER: &str = "实时插值预览";
pub const COPY_TERM_PREVIEW_EMPTY: &str = "请选择一条术语查看插值渲染效果";
pub const COPY_TERM_MISSING_PLACEHOLDER: &str = "缺失译文";
pub const COPY_ISSUE_NONE: &str = "正常";
pub const COPY_ISSUE_MISSING_KEY: &str = "缺键";
pub const COPY_ISSUE_PLACEHOLDER_MISMATCH: &str = "占位符不匹配";
pub const COPY_ISSUE_FORBIDDEN_VARIANT: &str = "禁用变体";
pub const COPY_LOCALE_ZH_CN: &str = "简体中文";
pub const COPY_LOCALE_ZH_TW: &str = "繁体中文";
pub const COPY_LOCALE_EN_US: &str = "美式英语";
pub const COPY_LOCALE_JA_JP: &str = "日语";
pub const COPY_LOCALE_DE_DE: &str = "德语";
pub const COPY_DOMAIN_TRANSPORT: &str = "走带控制";
pub const COPY_DOMAIN_MIXER: &str = "调音台";
pub const COPY_DOMAIN_AUTOMATION: &str = "自动化";
pub const COPY_DOMAIN_MIDI: &str = "音符编辑";
pub const COPY_DOMAIN_SYNTHESIS: &str = "合成器";
pub const COPY_DOMAIN_SPATIAL_AUDIO: &str = "空间音频";
pub const COPY_DOMAIN_MASTERING: &str = "母带处理";
pub const COPY_DOMAIN_EDUCATION: &str = "教学引导";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE,
    COPY_STUDIO_SUBTITLE,
    COPY_TAB_COURSE,
    COPY_TAB_TERMINOLOGY,
    COPY_COURSE_PROGRESS_TITLE,
    COPY_COURSE_LESSON_LIST_TITLE,
    COPY_COURSE_STEP_INSTRUCTION_LABEL,
    COPY_COURSE_HINT_EXPAND,
    COPY_COURSE_HINT_COLLAPSE,
    COPY_COURSE_ASSERTIONS_HEADER,
    COPY_COURSE_SCORE_PREFIX,
    COPY_STATUS_PASSED,
    COPY_STATUS_FAILED,
    COPY_STATUS_PENDING,
    COPY_TERM_COVERAGE_LABEL,
    COPY_TERM_DOMAIN_ALL,
    COPY_TERM_COL_KEY,
    COPY_TERM_COL_DOMAIN,
    COPY_TERM_COL_SOURCE,
    COPY_TERM_COL_TARGET,
    COPY_TERM_COL_ISSUE,
    COPY_TERM_PREVIEW_HEADER,
    COPY_TERM_PREVIEW_EMPTY,
    COPY_TERM_MISSING_PLACEHOLDER,
    COPY_ISSUE_NONE,
    COPY_ISSUE_MISSING_KEY,
    COPY_ISSUE_PLACEHOLDER_MISMATCH,
    COPY_ISSUE_FORBIDDEN_VARIANT,
    COPY_LOCALE_ZH_CN,
    COPY_LOCALE_ZH_TW,
    COPY_LOCALE_EN_US,
    COPY_LOCALE_JA_JP,
    COPY_LOCALE_DE_DE,
    COPY_DOMAIN_TRANSPORT,
    COPY_DOMAIN_MIXER,
    COPY_DOMAIN_AUTOMATION,
    COPY_DOMAIN_MIDI,
    COPY_DOMAIN_SYNTHESIS,
    COPY_DOMAIN_SPATIAL_AUDIO,
    COPY_DOMAIN_MASTERING,
    COPY_DOMAIN_EDUCATION,
];

#[must_use]
pub const fn tab_label_zh(tab: StudioTab) -> &'static str {
    match tab {
        StudioTab::Course => COPY_TAB_COURSE,
        StudioTab::Terminology => COPY_TAB_TERMINOLOGY,
    }
}

#[must_use]
pub const fn assertion_status_label_zh(status: AssertionStatus) -> &'static str {
    match status {
        AssertionStatus::Passed => COPY_STATUS_PASSED,
        AssertionStatus::Failed => COPY_STATUS_FAILED,
        AssertionStatus::Pending => COPY_STATUS_PENDING,
    }
}

#[must_use]
pub const fn issue_label_zh(issue: TermIssueKind) -> &'static str {
    match issue {
        TermIssueKind::None => COPY_ISSUE_NONE,
        TermIssueKind::MissingKey => COPY_ISSUE_MISSING_KEY,
        TermIssueKind::PlaceholderMismatch => COPY_ISSUE_PLACEHOLDER_MISMATCH,
        TermIssueKind::ForbiddenVariant => COPY_ISSUE_FORBIDDEN_VARIANT,
    }
}

#[must_use]
pub const fn locale_label_zh(locale: LocaleTag) -> &'static str {
    match locale {
        LocaleTag::ZhCn => COPY_LOCALE_ZH_CN,
        LocaleTag::ZhTw => COPY_LOCALE_ZH_TW,
        LocaleTag::EnUs => COPY_LOCALE_EN_US,
        LocaleTag::JaJp => COPY_LOCALE_JA_JP,
        LocaleTag::DeDe => COPY_LOCALE_DE_DE,
    }
}

#[must_use]
pub const fn domain_label_zh(domain: TermDomain) -> &'static str {
    match domain {
        TermDomain::Transport => COPY_DOMAIN_TRANSPORT,
        TermDomain::Mixer => COPY_DOMAIN_MIXER,
        TermDomain::Automation => COPY_DOMAIN_AUTOMATION,
        TermDomain::Midi => COPY_DOMAIN_MIDI,
        TermDomain::Synthesis => COPY_DOMAIN_SYNTHESIS,
        TermDomain::SpatialAudio => COPY_DOMAIN_SPATIAL_AUDIO,
        TermDomain::Mastering => COPY_DOMAIN_MASTERING,
        TermDomain::Education => COPY_DOMAIN_EDUCATION,
    }
}

#[must_use]
pub fn format_coverage_pct_zh(coverage_bps: u16) -> String {
    let clamped = coverage_bps.min(10_000);
    let whole = clamped / 100;
    let frac = clamped % 100;
    format!("{COPY_TERM_COVERAGE_LABEL} {whole}.{frac:02}%")
}

#[must_use]
pub fn format_step_progress_zh(passed: usize, total: usize) -> String {
    format!("第 {passed}/{total} 项通过")
}

#[must_use]
pub fn format_score_badge_zh(earned: u32, total: u32) -> String {
    format!("{COPY_COURSE_SCORE_PREFIX} {earned}/{total} 分")
}

#[must_use]
pub fn format_issue_summary_zh(missing: usize, mismatch: usize, forbidden: usize) -> String {
    format!("缺键 {missing} · 占位符 {mismatch} · 禁用变体 {forbidden}")
}
