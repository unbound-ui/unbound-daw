pub mod copy;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::{
    UI_COPY_CATALOG, assertion_status_label_zh, domain_label_zh, format_coverage_pct_zh,
    format_issue_summary_zh, format_score_badge_zh, format_step_progress_zh, issue_label_zh,
    locale_label_zh, tab_label_zh,
};
pub use layout::{
    CourseI18nStudioLayout, compute_course_i18n_studio_layout, hit_test_course_i18n_studio_layout,
};
pub use render::{
    CourseI18nRenderStats, build_course_i18n_studio_commands,
    build_course_i18n_studio_commands_with_stats, hit_test_course_i18n_studio,
};
pub use state::{
    AssertionStatus, COURSE_I18N_STUDIO_MAX_PRIMITIVES, CourseAssertion, CourseI18nStudioAction,
    CourseI18nStudioState, CourseLesson, EDUHUB_COMBINED_BUDGET_LIMIT, LocaleTag, MAX_VISIBLE_ROWS,
    StudioTab, TEMPLATE_HUB_BUDGET_REFERENCE_PRIMITIVES, TermDomain, TermEntry, TermIssueKind,
    build_factory_lessons, build_factory_terms,
};
pub use theme_bridge::CourseI18nStudioColors;
