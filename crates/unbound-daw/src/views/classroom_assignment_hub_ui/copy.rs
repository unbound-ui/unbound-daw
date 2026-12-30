#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiCopyCatalog {
    pub panel_title: &'static str,
    pub filter_all: &'static str,
    pub filter_active: &'static str,
    pub filter_needs_revision: &'static str,
    pub filter_graded: &'static str,
    pub rubric_heading: &'static str,
    pub submission_history_heading: &'static str,
    pub final_score_label: &'static str,
    pub late_penalty_label: &'static str,
    pub empty_assignments_hint: &'static str,
    pub role_instructor: &'static str,
    pub role_student: &'static str,
}

pub const UI_COPY_CATALOG: UiCopyCatalog = UiCopyCatalog {
    panel_title: "音乐教室作业中心",
    filter_all: "全部作业",
    filter_active: "进行中",
    filter_needs_revision: "待修订",
    filter_graded: "已评分",
    rubric_heading: "评分细则",
    submission_history_heading: "提交历史",
    final_score_label: "最终得分",
    late_penalty_label: "迟交扣分",
    empty_assignments_hint: "当前筛选条件下暂无作业记录",
    role_instructor: "教师视角",
    role_student: "学生视角",
};

impl UiCopyCatalog {
    #[must_use]
    pub const fn all_entries(&self) -> [&'static str; 12] {
        [
            self.panel_title,
            self.filter_all,
            self.filter_active,
            self.filter_needs_revision,
            self.filter_graded,
            self.rubric_heading,
            self.submission_history_heading,
            self.final_score_label,
            self.late_penalty_label,
            self.empty_assignments_hint,
            self.role_instructor,
            self.role_student,
        ]
    }
}
