use std::fmt::Write;

use crate::session_merge_review::error::SessionMergeReviewError;
use crate::session_merge_review::types::{
    ReviewCategory, ReviewFilterQuery, ReviewStatus, SessionReviewDocument,
};

fn category_label_zh(category: ReviewCategory) -> &'static str {
    match category {
        ReviewCategory::Arrangement => "编曲",
        ReviewCategory::MixBalance => "混音平衡",
        ReviewCategory::ToneEq => "音色均衡",
        ReviewCategory::Vocal => "人声",
        ReviewCategory::Mastering => "母带",
        ReviewCategory::ClientNote => "客户意见",
    }
}

fn status_label_zh(status: ReviewStatus) -> &'static str {
    match status {
        ReviewStatus::Open => "待处理",
        ReviewStatus::InProgress => "处理中",
        ReviewStatus::Resolved => "已解决",
    }
}

fn format_timecode(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    let rem_ms = ms % 1000;
    format!("{mins:02}:{secs:02}.{rem_ms:03}")
}

impl SessionReviewDocument {
    pub fn export_checklist_json(&self) -> Result<String, SessionMergeReviewError> {
        serde_json::to_string_pretty(self)
            .map_err(|e| SessionMergeReviewError::Serialization(e.to_string()))
    }

    pub fn export_checklist_markdown_zh(&self, project_title: &str) -> String {
        let summary = self.progress_summary();
        let pct = f64::from(summary.completion_percent_milli) / 1000.0;
        let mut out = String::new();
        let _ = writeln!(out, "# 工程审阅批注清单：{project_title}");
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "- 总计：{} 条（待处理 {} / 处理中 {} / 已解决 {}，完成率 {:.1}%）",
            summary.total_count,
            summary.open_count,
            summary.in_progress_count,
            summary.resolved_count,
            pct
        );
        let _ = writeln!(out);
        let _ = writeln!(out, "| 小节/拍 | 时间码 | 分类 | 状态 | 作者 | 审阅意见 |");
        let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");

        let sorted = self.filter_annotations(&ReviewFilterQuery::default());
        for ann in sorted {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} |",
                ann.bar_beat_label,
                format_timecode(ann.timecode_ms),
                category_label_zh(ann.category),
                status_label_zh(ann.status),
                ann.author_name,
                ann.body_text
            );
        }
        out
    }
}
