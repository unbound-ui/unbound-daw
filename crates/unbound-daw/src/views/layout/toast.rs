use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, TextStyle, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::acoustic::ExportAcousticSummary;
use unbound_ui::theme::Token;

use crate::views::layout::{
    DEFAULT_TOAST_MAX_CHARS, MIN_TOAST_MAX_CHARS, TOAST_CHAR_WIDTH_ESTIMATE_PX,
};

pub const COLLAB_NARROW_WIDTH_PX: f32 = 1100.0;
pub const TOAST_MIN_WIDTH_STANDARD_PX: f32 = 260.0;
pub const TOAST_MIN_WIDTH_NARROW_PX: f32 = 220.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastNotice {
    pub message: String,
    pub detail: Option<String>,
    pub is_error: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollabToastLayoutBudget {
    pub collab_max_px: f32,
    pub toast_max_px: f32,
    pub compact_collab_badges: bool,
    pub toast_max_chars: usize,
}

pub fn compute_collab_and_toast_budgets(
    viewport_width: f32,
    has_toast: bool,
    has_diff_overlay: bool,
    has_automix_badge: bool,
) -> CollabToastLayoutBudget {
    let vw = if viewport_width.is_finite() && viewport_width > 0.0 {
        viewport_width
    } else {
        1280.0
    };
    let usable = (vw - 24.0).max(480.0);
    let is_narrow = vw < COLLAB_NARROW_WIDTH_PX;
    let compact_collab_badges =
        is_narrow || (has_toast && has_diff_overlay && has_automix_badge && vw < 1360.0);

    if !has_toast {
        return CollabToastLayoutBudget {
            collab_max_px: usable,
            toast_max_px: 0.0,
            compact_collab_badges,
            toast_max_chars: 0,
        };
    }

    let max_collab_ratio = if is_narrow { 0.52 } else { 0.58 };
    let min_toast = if is_narrow {
        TOAST_MIN_WIDTH_NARROW_PX
    } else {
        TOAST_MIN_WIDTH_STANDARD_PX
    };
    let collab_cap = (vw * max_collab_ratio).min((usable - min_toast - 8.0).max(220.0));
    let toast_max_px = (usable - collab_cap - 8.0).max(min_toast);
    let toast_max_chars = compute_toast_max_chars(toast_max_px);

    CollabToastLayoutBudget {
        collab_max_px: collab_cap,
        toast_max_px,
        compact_collab_badges,
        toast_max_chars,
    }
}

pub fn format_export_acoustic_badge(bytes: u64, summary: &ExportAcousticSummary) -> String {
    let kb = bytes / 1024;
    let loudness = summary.format_compact_loudness();
    if summary.clip_sample_count > 0 || summary.nan_inf_count > 0 {
        format!("{kb} KB · {loudness} · 存在削波")
    } else {
        format!("{kb} KB · {loudness}")
    }
}

pub fn build_export_toast_notice(
    file_name: &str,
    bytes: u64,
    summary: &ExportAcousticSummary,
) -> ToastNotice {
    ToastNotice {
        message: format!("导出完成：{file_name}"),
        detail: Some(format_export_acoustic_badge(bytes, summary)),
        is_error: summary.nan_inf_count > 0,
    }
}

pub fn compute_toast_max_chars(avail_px: f32) -> usize {
    if !avail_px.is_finite() || avail_px <= 0.0 {
        return DEFAULT_TOAST_MAX_CHARS;
    }
    let usable = (avail_px - 20.0).max(120.0);
    let estimated = (usable / TOAST_CHAR_WIDTH_ESTIMATE_PX).floor() as usize;
    estimated.clamp(MIN_TOAST_MAX_CHARS, 72)
}

pub fn elide_middle_preserving_extension(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars || max_chars < 8 {
        return text.to_string();
    }

    if let Some((prefix, rest)) = text.split_once('：') {
        let prefix_len = prefix.chars().count() + 1;
        if prefix_len + 8 < max_chars {
            let inner_budget = max_chars - prefix_len;
            let elided = elide_filename_middle(rest, inner_budget);
            return format!("{prefix}：{elided}");
        }
    }

    elide_filename_middle(text, max_chars)
}

fn elide_filename_middle(name: &str, max_chars: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max_chars || max_chars < 6 {
        return name.to_string();
    }

    let ext_dot = name.rfind('.');
    if let Some(dot_byte) = ext_dot {
        let stem = &name[..dot_byte];
        let ext = &name[dot_byte..];
        let ext_chars: Vec<char> = ext.chars().collect();
        let stem_chars: Vec<char> = stem.chars().collect();
        if !stem_chars.is_empty() && ext_chars.len() <= 8 && ext_chars.len() + 5 < max_chars {
            let budget_for_stem = max_chars - ext_chars.len() - 3;
            let head = (budget_for_stem * 2 / 3).max(1);
            let tail = budget_for_stem.saturating_sub(head);
            let head_str: String = stem_chars.iter().take(head).collect();
            let tail_str: String = if tail > 0 {
                stem_chars
                    .iter()
                    .skip(stem_chars.len().saturating_sub(tail))
                    .collect()
            } else {
                String::new()
            };
            return format!("{head_str}...{tail_str}{ext}");
        }
    }

    let keep = max_chars - 3;
    let head = (keep / 2).max(1);
    let tail = keep.saturating_sub(head);
    let head_str: String = chars.iter().take(head).collect();
    let tail_str: String = chars
        .iter()
        .skip(chars.len().saturating_sub(tail))
        .collect();
    format!("{head_str}...{tail_str}")
}

pub fn build_toast_capsule(notice: &ToastNotice, view: &mut ViewBuilder<'_>) {
    build_toast_capsule_for_width(notice, 520.0, view);
}

pub fn build_toast_capsule_for_width(
    notice: &ToastNotice,
    avail_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let clamped_w = if avail_px.is_finite() && avail_px > 0.0 {
        avail_px.max(TOAST_MIN_WIDTH_NARROW_PX)
    } else {
        520.0
    };
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(clamped_w))
        .padding(Edges::ltrb(6.0, 2.0, 6.0, 2.0))
        .fill(if notice.is_error {
            Token::ERROR_SOFT.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        })
        .gap(4.0);
    let detail_reserve_px = notice
        .detail
        .as_ref()
        .map(|d| (d.chars().count() as f32 * 6.8 + 26.0).min(clamped_w * 0.56))
        .unwrap_or(0.0);
    let max_chars = compute_toast_max_chars((clamped_w - detail_reserve_px).max(140.0));
    let display_msg = elide_middle_preserving_extension(&notice.message, max_chars);
    view.container(ui_key!("daw_toast_capsule"), row_desc, |row| {
        let msg_wrap = RawNodeDesc::container().flex_grow(1.0);
        row.container(ui_key!("daw_toast_msg_wrap"), msg_wrap, |mw| {
            mw.text(
                ui_key!("daw_toast_msg"),
                display_msg,
                TextStyle::sized(12.0),
            );
        });
        if let Some(detail) = &notice.detail {
            row.badge(
                ui_key!("daw_toast_detail"),
                BadgeDesc::label(detail.clone()),
            );
        }
    });
}
