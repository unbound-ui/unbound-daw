use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::podcast_chapter_publish_ui::copy::{
    COPY_BTN_ADD_CHAPTER, COPY_BTN_DELETE, COPY_BTN_EXPORT_BLOCKED, COPY_BTN_EXPORT_PACKAGE,
    COPY_BTN_MOVE_DOWN, COPY_BTN_MOVE_UP, COPY_CHAPTER_EMPTY, COPY_CHAPTER_TOC_OFF,
    COPY_CHAPTER_TOC_ON, COPY_EXPORT_PENDING_HINT, COPY_EXPORT_READY_HINT, COPY_METER_LABELS,
    COPY_PANEL_TITLE, COPY_SECTION_CHAPTERS, COPY_SECTION_COMPLIANCE, COPY_SECTION_VOICE_MACRO,
    compliance_status_zh, format_chapter_count_zh, format_chapter_range,
    format_compliance_detail_zh, format_cover_tag_zh, format_meter_attenuation_zh, macro_desc_zh,
    macro_label_zh, platform_label_zh,
};
use crate::views::podcast_chapter_publish_ui::state::{
    ComplianceStatus, PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES, PodcastChapterPublishState,
    PodcastPublishLayout, PodcastPublishRenderReport, PublishPlatformChoice, VoiceMacroChoice,
};
use crate::views::podcast_chapter_publish_ui::theme_bridge::PodcastPublishThemeColors;
use crate::views::studio_theme::ssot::DawThemeId;

fn inset_rect(rect: Rect, dx: f32, dy: f32) -> Rect {
    Rect::new(
        rect.origin.x + dx,
        rect.origin.y + dy,
        (rect.size.x - dx * 2.0).max(1.0),
        (rect.size.y - dy * 2.0).max(1.0),
    )
}

pub fn render_podcast_chapter_publish(
    state: &PodcastChapterPublishState,
    bounds: Rect,
    theme: DawThemeId,
    commands: &mut Vec<Draw2dCommand>,
) -> PodcastPublishRenderReport {
    let start_len = commands.len();
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());
    let colors = PodcastPublishThemeColors::for_theme(theme);

    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [8.0; 4],
        fill: PodcastPublishThemeColors::draw2d(colors.canvas_bg),
        stroke: PodcastPublishThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_header_bar(commands, state, &layout, &colors);

    let chap_start = commands.len();
    push_chapters_section(commands, state, &layout, &colors);
    let chapter_section_primitives = commands.len().saturating_sub(chap_start);

    let macro_start = commands.len();
    push_voice_macro_section(commands, state, &layout, &colors);
    let voice_macro_section_primitives = commands.len().saturating_sub(macro_start);

    let comp_start = commands.len();
    push_compliance_section(commands, state, &layout, &colors);
    let compliance_section_primitives = commands.len().saturating_sub(comp_start);

    let max_end = start_len.saturating_add(PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES);
    if commands.len() > max_end {
        commands.truncate(max_end);
    }

    let total_primitives = commands.len().saturating_sub(start_len);
    PodcastPublishRenderReport {
        chapter_section_primitives,
        voice_macro_section_primitives,
        compliance_section_primitives,
        total_primitives,
        visible_chapter_count: layout.chapter_rows.len(),
        visible_compliance_count: layout.compliance_row_rects.len(),
        within_budget: total_primitives <= PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES,
    }
}

fn push_header_bar(
    commands: &mut Vec<Draw2dCommand>,
    state: &PodcastChapterPublishState,
    layout: &PodcastPublishLayout,
    colors: &PodcastPublishThemeColors,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [6.0; 4],
        fill: PodcastPublishThemeColors::draw2d(colors.panel_bg),
        stroke: PodcastPublishThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        inset_rect(layout.title_rect, 4.0, 4.0),
        COPY_PANEL_TITLE,
        13.0,
        PodcastPublishThemeColors::draw2d(colors.text_primary),
    ));

    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.count_badge_rect,
        radii: [4.0; 4],
        fill: PodcastPublishThemeColors::draw2d(colors.card_bg),
        stroke: PodcastPublishThemeColors::draw2d(colors.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        inset_rect(layout.count_badge_rect, 4.0, 3.0),
        format_chapter_count_zh(state.chapters.len()),
        10.5,
        PodcastPublishThemeColors::draw2d(colors.text_secondary),
    ));

    let add_text_color = colors.best_readable_text_on(colors.accent_primary);
    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.add_chapter_rect,
        radii: [5.0; 4],
        fill: PodcastPublishThemeColors::draw2d(colors.accent_primary),
        stroke: PodcastPublishThemeColors::draw2d(colors.accent_hover),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        inset_rect(layout.add_chapter_rect, 6.0, 3.0),
        COPY_BTN_ADD_CHAPTER,
        11.0,
        PodcastPublishThemeColors::draw2d(add_text_color),
    ));
}

fn push_chapters_section(
    commands: &mut Vec<Draw2dCommand>,
    state: &PodcastChapterPublishState,
    layout: &PodcastPublishLayout,
    colors: &PodcastPublishThemeColors,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.chapters_panel_rect,
        radii: [6.0; 4],
        fill: PodcastPublishThemeColors::draw2d(colors.panel_bg),
        stroke: PodcastPublishThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        inset_rect(layout.chapters_header_rect, 2.0, 2.0),
        COPY_SECTION_CHAPTERS,
        12.0,
        PodcastPublishThemeColors::draw2d(colors.text_primary),
    ));

    if layout.chapter_rows.is_empty() {
        let empty_rect = Rect::new(
            layout.chapters_header_rect.origin.x,
            layout.chapters_header_rect.origin.y + layout.chapters_header_rect.size.y + 12.0,
            layout.chapters_header_rect.size.x,
            28.0,
        );
        commands.push(Draw2dCommand::text(
            empty_rect,
            COPY_CHAPTER_EMPTY,
            11.0,
            PodcastPublishThemeColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (idx, (row_rects, chapter)) in layout
        .chapter_rows
        .iter()
        .zip(state.chapters.iter())
        .enumerate()
    {
        let is_selected = state.selected_chapter_id.as_deref() == Some(chapter.id.as_str());
        let row_fill = if is_selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let row_stroke = if is_selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        commands.push(Draw2dCommand::RoundedRect {
            rect: row_rects.row_rect,
            radii: [4.0; 4],
            fill: PodcastPublishThemeColors::draw2d(row_fill),
            stroke: PodcastPublishThemeColors::draw2d(row_stroke),
            stroke_width: if is_selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let cover_fill = if chapter.cover_index.is_some() {
            colors.accent_soft
        } else {
            colors.overlay_bg
        };
        commands.push(Draw2dCommand::RoundedRect {
            rect: row_rects.cover_rect,
            radii: [3.0; 4],
            fill: PodcastPublishThemeColors::draw2d(cover_fill),
            stroke: PodcastPublishThemeColors::draw2d(colors.control_border),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        let cover_text_color = colors.best_readable_text_on(cover_fill);
        commands.push(Draw2dCommand::text(
            inset_rect(row_rects.cover_rect, 2.0, 1.0),
            format_cover_tag_zh(chapter.cover_index),
            9.0,
            PodcastPublishThemeColors::draw2d(cover_text_color),
        ));

        let toc_tag = if chapter.show_in_toc {
            COPY_CHAPTER_TOC_ON
        } else {
            COPY_CHAPTER_TOC_OFF
        };
        let title_label = format!("{}. {} · {}", idx + 1, chapter.title, toc_tag);
        commands.push(Draw2dCommand::text(
            inset_rect(row_rects.title_rect, 2.0, 1.0),
            title_label,
            10.5,
            PodcastPublishThemeColors::draw2d(colors.text_primary),
        ));

        commands.push(Draw2dCommand::text(
            inset_rect(row_rects.time_rect, 2.0, 1.0),
            format_chapter_range(chapter.start_ms, chapter.end_ms),
            9.5,
            PodcastPublishThemeColors::draw2d(colors.text_secondary),
        ));

        push_small_button(
            commands,
            row_rects.move_up_rect,
            COPY_BTN_MOVE_UP,
            colors.overlay_bg,
            colors.control_border,
            colors.text_primary,
        );
        push_small_button(
            commands,
            row_rects.move_down_rect,
            COPY_BTN_MOVE_DOWN,
            colors.overlay_bg,
            colors.control_border,
            colors.text_primary,
        );
        push_small_button(
            commands,
            row_rects.delete_rect,
            COPY_BTN_DELETE,
            colors.overlay_bg,
            colors.status_danger,
            colors.status_danger,
        );
    }
}

fn push_small_button(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: crate::views::studio_theme::palette::Rgba8,
    stroke: crate::views::studio_theme::palette::Rgba8,
    text_color: crate::views::studio_theme::palette::Rgba8,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [3.0; 4],
        fill: PodcastPublishThemeColors::draw2d(fill),
        stroke: PodcastPublishThemeColors::draw2d(stroke),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        inset_rect(rect, 2.0, 1.0),
        label,
        9.0,
        PodcastPublishThemeColors::draw2d(text_color),
    ));
}

fn push_voice_macro_section(
    commands: &mut Vec<Draw2dCommand>,
    state: &PodcastChapterPublishState,
    layout: &PodcastPublishLayout,
    colors: &PodcastPublishThemeColors,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.macro_panel_rect,
        radii: [6.0; 4],
        fill: PodcastPublishThemeColors::draw2d(colors.panel_bg),
        stroke: PodcastPublishThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        inset_rect(layout.macro_header_rect, 2.0, 2.0),
        COPY_SECTION_VOICE_MACRO,
        12.0,
        PodcastPublishThemeColors::draw2d(colors.text_primary),
    ));

    for (idx, preset) in VoiceMacroChoice::ALL.iter().enumerate() {
        let btn_rect = layout.macro_button_rects[idx];
        let active = state.active_macro == *preset;
        let fill = if active {
            colors.macro_accents[idx]
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let label_color = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        let desc_color = if active {
            label_color
        } else {
            colors.text_secondary
        };

        commands.push(Draw2dCommand::RoundedRect {
            rect: btn_rect,
            radii: [5.0; 4],
            fill: PodcastPublishThemeColors::draw2d(fill),
            stroke: PodcastPublishThemeColors::draw2d(stroke),
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let title_r = Rect::new(
            btn_rect.origin.x + 6.0,
            btn_rect.origin.y + 4.0,
            (btn_rect.size.x - 12.0).max(20.0),
            16.0,
        );
        let desc_r = Rect::new(
            btn_rect.origin.x + 6.0,
            btn_rect.origin.y + 22.0,
            (btn_rect.size.x - 12.0).max(20.0),
            16.0,
        );
        commands.push(Draw2dCommand::text(
            title_r,
            macro_label_zh(*preset),
            11.0,
            PodcastPublishThemeColors::draw2d(label_color),
        ));
        commands.push(Draw2dCommand::text(
            desc_r,
            macro_desc_zh(*preset),
            9.0,
            PodcastPublishThemeColors::draw2d(desc_color),
        ));
    }

    let meter_values = state.voice_meter.values();
    for idx in 0..meter_values.len() {
        let row = layout.meter_row_rects[idx];
        let label_w = 64.0;
        let value_w = 66.0;
        let track_x = row.origin.x + label_w + 4.0;
        let track_w = (row.size.x - label_w - value_w - 10.0).max(40.0);
        let track_h = (row.size.y * 0.56).clamp(6.0, 12.0);
        let track_y = row.origin.y + (row.size.y - track_h) * 0.5;

        let db = meter_values[idx];
        let norm = if db.is_finite() {
            ((-db).clamp(0.0, 24.0) / 24.0) as f32
        } else {
            0.0
        };
        let fill_w = (track_w * norm).max(2.0);

        commands.push(Draw2dCommand::text(
            Rect::new(row.origin.x, row.origin.y, label_w, row.size.y),
            COPY_METER_LABELS[idx],
            10.0,
            PodcastPublishThemeColors::draw2d(colors.text_secondary),
        ));

        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, track_w, track_h),
            radii: [3.0; 4],
            fill: PodcastPublishThemeColors::draw2d(colors.meter_track_bg),
            stroke: PodcastPublishThemeColors::draw2d(colors.divider),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, fill_w, track_h),
            radii: [3.0; 4],
            fill: PodcastPublishThemeColors::draw2d(colors.meter_accents[idx]),
            stroke: PodcastPublishThemeColors::draw2d(colors.meter_accents[idx]),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        commands.push(Draw2dCommand::text(
            Rect::new(track_x + track_w + 6.0, row.origin.y, value_w, row.size.y),
            format_meter_attenuation_zh(db),
            9.5,
            PodcastPublishThemeColors::draw2d(colors.text_primary),
        ));
    }
}

fn push_compliance_section(
    commands: &mut Vec<Draw2dCommand>,
    state: &PodcastChapterPublishState,
    layout: &PodcastPublishLayout,
    colors: &PodcastPublishThemeColors,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.compliance_panel_rect,
        radii: [6.0; 4],
        fill: PodcastPublishThemeColors::draw2d(colors.panel_bg),
        stroke: PodcastPublishThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        inset_rect(layout.compliance_header_rect, 2.0, 2.0),
        COPY_SECTION_COMPLIANCE,
        12.0,
        PodcastPublishThemeColors::draw2d(colors.text_primary),
    ));

    for (idx, platform) in PublishPlatformChoice::ALL.iter().enumerate() {
        let rect = layout.platform_button_rects[idx];
        let active = state.selected_platform == *platform;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_secondary
        };

        commands.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: PodcastPublishThemeColors::draw2d(fill),
            stroke: PodcastPublishThemeColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            inset_rect(rect, 3.0, 3.0),
            platform_label_zh(*platform),
            9.5,
            PodcastPublishThemeColors::draw2d(text_color),
        ));
    }

    for (row_rect, item) in layout
        .compliance_row_rects
        .iter()
        .zip(state.compliance_items.iter())
    {
        let status_color = match item.status {
            ComplianceStatus::Pass => colors.status_success,
            ComplianceStatus::Warning => colors.status_warning,
            ComplianceStatus::Fail => colors.status_danger,
        };
        let status_text_color = colors.best_readable_text_on(status_color);

        commands.push(Draw2dCommand::RoundedRect {
            rect: *row_rect,
            radii: [4.0; 4],
            fill: PodcastPublishThemeColors::draw2d(colors.card_bg),
            stroke: PodcastPublishThemeColors::draw2d(colors.divider),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        let badge_w = 38.0;
        let badge_rect = Rect::new(
            row_rect.origin.x + 4.0,
            row_rect.origin.y + 3.0,
            badge_w,
            (row_rect.size.y - 6.0).max(10.0),
        );
        commands.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [3.0; 4],
            fill: PodcastPublishThemeColors::draw2d(status_color),
            stroke: PodcastPublishThemeColors::draw2d(status_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            inset_rect(badge_rect, 3.0, 1.0),
            compliance_status_zh(item.status),
            9.0,
            PodcastPublishThemeColors::draw2d(status_text_color),
        ));

        let label_x = badge_rect.origin.x + badge_w + 6.0;
        let detail_w = ((row_rect.size.x - badge_w - 16.0) * 0.52).max(60.0);
        let label_w = (row_rect.origin.x + row_rect.size.x - label_x - detail_w - 6.0).max(48.0);

        commands.push(Draw2dCommand::text(
            Rect::new(
                label_x,
                row_rect.origin.y + 2.0,
                label_w,
                row_rect.size.y - 4.0,
            ),
            item.label.as_str(),
            10.0,
            PodcastPublishThemeColors::draw2d(colors.text_primary),
        ));

        commands.push(Draw2dCommand::text(
            Rect::new(
                label_x + label_w + 4.0,
                row_rect.origin.y + 2.0,
                detail_w,
                row_rect.size.y - 4.0,
            ),
            format_compliance_detail_zh(&item.measured_text, &item.target_text),
            9.5,
            PodcastPublishThemeColors::draw2d(colors.text_secondary),
        ));
    }

    let hint_text = if state.export_ready {
        COPY_EXPORT_READY_HINT
    } else {
        COPY_EXPORT_PENDING_HINT
    };
    let hint_color = if state.export_ready {
        colors.status_success
    } else {
        colors.status_warning
    };
    commands.push(Draw2dCommand::text(
        layout.export_hint_rect,
        hint_text,
        10.0,
        PodcastPublishThemeColors::draw2d(hint_color),
    ));

    let btn_fill = if state.export_ready {
        colors.accent_primary
    } else {
        colors.overlay_bg
    };
    let btn_stroke = if state.export_ready {
        colors.accent_hover
    } else {
        colors.control_border
    };
    let btn_text = if state.export_ready {
        COPY_BTN_EXPORT_PACKAGE
    } else {
        COPY_BTN_EXPORT_BLOCKED
    };
    let btn_text_color = if state.export_ready {
        colors.best_readable_text_on(btn_fill)
    } else {
        colors.text_disabled
    };

    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.export_button_rect,
        radii: [5.0; 4],
        fill: PodcastPublishThemeColors::draw2d(btn_fill),
        stroke: PodcastPublishThemeColors::draw2d(btn_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        inset_rect(layout.export_button_rect, 8.0, 5.0),
        btn_text,
        11.0,
        PodcastPublishThemeColors::draw2d(btn_text_color),
    ));
}
