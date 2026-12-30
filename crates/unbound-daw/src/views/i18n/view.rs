use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, SegmentedDesc,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::i18n::formatters::{
    format_bpm, format_dbtp, format_duration_ms, format_hz, format_latency_summary,
    format_loudness_target, format_lufs, format_ms, format_tempo_signature,
};
use crate::views::i18n::glossary::{AUDIO_GLOSSARY, GlossaryCategory, glossary_for_category};
use crate::views::i18n::keys::MessageKey;
use crate::views::i18n::locale::Locale;
use crate::views::i18n::state::{AcousticPreviewPreset, I18nAction, I18nState};

pub const fn i18n_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_I18N_ROOT: u64 = i18n_key("daw_i18n_root");
pub const KEY_I18N_HEADER: u64 = i18n_key("daw_i18n_header");
pub const KEY_I18N_LOCALE_SEGMENTED: u64 = i18n_key("daw_i18n_locale_segmented");
pub const KEY_I18N_THEME_TOGGLE_BTN: u64 = i18n_key("daw_i18n_theme_toggle_btn");
pub const KEY_I18N_SWITCH_LOCALE_BTN: u64 = i18n_key("daw_i18n_switch_locale_btn");
pub const KEY_I18N_UNITS_CARD: u64 = i18n_key("daw_i18n_units_card");
pub const KEY_I18N_GLOSSARY_CARD: u64 = i18n_key("daw_i18n_glossary_card");
pub const KEY_I18N_FOOTER: u64 = i18n_key("daw_i18n_footer");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct I18nViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact_layout: bool,
    pub units_column_width: f32,
    pub max_glossary_rows: usize,
}

impl I18nViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let clamped_w = width.max(640.0);
        let clamped_h = height.max(480.0);
        let compact_layout = clamped_w < 1120.0 || clamped_h < 760.0;
        let units_column_width = if compact_layout {
            (clamped_w * 0.42).clamp(360.0, 440.0)
        } else {
            (clamped_w * 0.40).clamp(440.0, 520.0)
        };
        let max_glossary_rows = if compact_layout { 9 } else { 12 };
        Self {
            viewport_width: clamped_w,
            viewport_height: clamped_h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            compact_layout,
            units_column_width,
            max_glossary_rows,
        }
    }
}

pub fn build_i18n_panel(
    state: &I18nState,
    metrics: I18nViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let tr = state.translator();
    let pad = if metrics.compact_layout { 12.0 } else { 16.0 };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(10.0);

    view.container(KEY_I18N_ROOT, root_desc, |root| {
        build_header_bar(state, metrics, root);
        root.divider(i18n_key("daw_i18n_div_top"), DividerDesc::rule());

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(12.0);
        root.container(i18n_key("daw_i18n_body"), body_desc, |body| {
            build_acoustic_units_card(state, metrics, body);
            build_glossary_card(state, metrics, body);
        });

        root.divider(i18n_key("daw_i18n_div_bottom"), DividerDesc::rule());
        build_footer_bar(state, root);

        root.declare_semantic(KEY_I18N_ROOT, Role::Group, tr.t(MessageKey::I18nPanelTitle));
    });
}

fn build_header_bar(state: &I18nState, metrics: I18nViewportMetrics, parent: &mut ViewBuilder<'_>) {
    let tr = state.translator();
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(14.0, 10.0, 14.0, 10.0))
        .gap(12.0);

    parent.container(KEY_I18N_HEADER, header_desc, |header| {
        let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(3.0);
        header.container(i18n_key("daw_i18n_title_col"), title_col, |col| {
            col.text(
                i18n_key("daw_i18n_panel_title"),
                tr.t(MessageKey::I18nPanelTitle),
                TextStyle::sized(if metrics.compact_layout { 16.0 } else { 18.0 }),
            );
            col.text(
                i18n_key("daw_i18n_panel_subtitle"),
                tr.t(MessageKey::I18nPanelSubtitle),
                TextStyle::sized(12.0),
            );
        });

        let controls_row = RawNodeDesc::container().row().gap(8.0);
        header.container(i18n_key("daw_i18n_header_controls"), controls_row, |ctrl| {
            ctrl.badge(
                i18n_key("daw_i18n_active_locale_badge"),
                BadgeDesc::label(tr.t(MessageKey::I18nActiveLocaleBadge)),
            );

            let labels = [Locale::ZhCn.native_name(), Locale::EnUs.native_name()];
            let seg = SegmentedDesc::new(Rect::ZERO, &labels).with_selected(state.locale.index());
            ctrl.segmented_action(KEY_I18N_LOCALE_SEGMENTED, seg, I18nAction::SetLocaleByIndex);

            let switch_btn = ButtonDesc::new(Rect::ZERO, tr.t(MessageKey::I18nSwitchLocaleButton))
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(tr.t(MessageKey::I18nSwitchLocaleButton));
            ctrl.button_action(
                KEY_I18N_SWITCH_LOCALE_BTN,
                switch_btn,
                I18nAction::ToggleLocale,
            );

            let theme_name = match state.theme {
                ThemeKind::Dark => tr.t(MessageKey::ThemeDark),
                ThemeKind::Light => tr.t(MessageKey::ThemeLight),
                ThemeKind::HighContrast => tr.t(MessageKey::ThemeHighContrast),
            };
            let theme_btn = ButtonDesc::new(Rect::ZERO, theme_name)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(tr.t(MessageKey::I18nToggleThemeButton));
            ctrl.button_action(
                KEY_I18N_THEME_TOGGLE_BTN,
                theme_btn,
                I18nAction::ToggleTheme,
            );
        });
    });
}

fn build_acoustic_units_card(
    state: &I18nState,
    metrics: I18nViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let tr = state.translator();
    let m = state.active_metrics();

    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.units_column_width))
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(8.0);

    parent.container(KEY_I18N_UNITS_CARD, card_desc, |card| {
        card.text(
            i18n_key("daw_i18n_units_title"),
            tr.t(MessageKey::I18nUnitsSectionTitle),
            TextStyle::sized(14.0),
        );

        let preset_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(i18n_key("daw_i18n_preset_row"), preset_row, |row| {
            for (idx, &preset) in AcousticPreviewPreset::ALL.iter().enumerate() {
                let selected = state.active_preset == preset;
                let label = tr.t(preset.label_key());
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(
                    i18n_key("daw_i18n_preset_btn") ^ (idx as u64 + 1),
                    btn,
                    I18nAction::SelectPreset(preset),
                );
            }
        });

        card.divider(i18n_key("daw_i18n_units_div"), DividerDesc::rule());

        let unit_rows = [
            (
                tr.t(MessageKey::I18nUnitLufsLabel),
                format_lufs(m.lufs),
                "LUFS",
            ),
            (
                tr.t(MessageKey::I18nUnitDbtpLabel),
                format_dbtp(m.dbtp),
                "dBTP",
            ),
            (
                tr.t(MessageKey::I18nUnitHzLabel),
                format!(
                    "{} · {}",
                    format_hz(m.reference_hz),
                    format_hz(m.sample_rate_hz)
                ),
                "Hz / kHz",
            ),
            (
                tr.t(MessageKey::I18nUnitMsLabel),
                format_ms(m.input_ms + m.output_ms),
                "ms",
            ),
            (
                tr.t(MessageKey::I18nUnitBpmLabel),
                format_tempo_signature(m.bpm, m.time_sig_num, m.time_sig_den),
                "BPM",
            ),
            (
                tr.t(MessageKey::I18nUnitDurationLabel),
                format_duration_ms(m.duration_ms),
                "MM:SS.mmm",
            ),
        ];

        for (idx, (label, formatted, unit_tag)) in unit_rows.into_iter().enumerate() {
            let row_bg = if idx % 2 == 0 {
                Token::SURFACE_SUNKEN.raw()
            } else {
                Token::SURFACE.raw()
            };
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(row_bg)
                .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
                .gap(8.0);
            card.container(
                i18n_key("daw_i18n_unit_row") ^ (idx as u64 + 1),
                row_desc,
                |row| {
                    let left = RawNodeDesc::container().column().flex_grow(1.0);
                    row.container(
                        i18n_key("daw_i18n_unit_left") ^ (idx as u64 + 1),
                        left,
                        |l| {
                            l.text(
                                i18n_key("daw_i18n_unit_label") ^ (idx as u64 + 1),
                                label,
                                TextStyle::sized(12.0),
                            );
                        },
                    );
                    row.text(
                        i18n_key("daw_i18n_unit_val") ^ (idx as u64 + 1),
                        formatted,
                        TextStyle::sized(13.0),
                    );
                    row.badge(
                        i18n_key("daw_i18n_unit_tag") ^ (idx as u64 + 1),
                        BadgeDesc::label(unit_tag),
                    );
                },
            );
        }

        card.divider(i18n_key("daw_i18n_summary_div"), DividerDesc::rule());

        let summary_box = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
            .gap(5.0);
        card.container(i18n_key("daw_i18n_summary_box"), summary_box, |box_view| {
            box_view.text(
                i18n_key("daw_i18n_loudness_summary"),
                format_loudness_target(state.locale, m.lufs, m.dbtp),
                TextStyle::sized(12.0),
            );
            box_view.text(
                i18n_key("daw_i18n_latency_summary"),
                format_latency_summary(state.locale, m.input_ms, m.output_ms),
                TextStyle::sized(12.0),
            );
            let track_summary = tr
                .format(MessageKey::I18nTrackCountSummary, &[("count", "16")])
                .unwrap_or_default();
            let bpm_only = format_bpm(m.bpm);
            box_view.text(
                i18n_key("daw_i18n_track_summary"),
                format!("{track_summary} · {bpm_only}"),
                TextStyle::sized(12.0),
            );
        });
    });
}

fn build_glossary_card(
    state: &I18nState,
    metrics: I18nViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let tr = state.translator();
    let entries = glossary_for_category(state.selected_category);

    let card_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(8.0);

    parent.container(KEY_I18N_GLOSSARY_CARD, card_desc, |card| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(i18n_key("daw_i18n_glossary_header"), top_row, |row| {
            row.text(
                i18n_key("daw_i18n_glossary_title"),
                tr.t(MessageKey::I18nGlossarySectionTitle),
                TextStyle::sized(14.0),
            );
            row.badge(
                i18n_key("daw_i18n_glossary_count"),
                BadgeDesc::label(format!("{}/{}", entries.len(), AUDIO_GLOSSARY.len())),
            );
        });

        let filter_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(i18n_key("daw_i18n_filter_row"), filter_row, |row| {
            let all_selected = state.selected_category.is_none();
            let all_label = tr.t(MessageKey::I18nCategoryAll);
            let all_btn = ButtonDesc::new(Rect::ZERO, all_label)
                .with_variant(if all_selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(all_label);
            row.button_action(
                i18n_key("daw_i18n_cat_all_btn"),
                all_btn,
                I18nAction::SelectCategory(None),
            );

            for (idx, &cat) in GlossaryCategory::ALL.iter().enumerate() {
                let selected = state.selected_category == Some(cat);
                let label = tr.t(cat.label_key());
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(
                    i18n_key("daw_i18n_cat_btn") ^ (idx as u64 + 1),
                    btn,
                    I18nAction::SelectCategory(Some(cat)),
                );
            }
        });

        let col_hdr = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::ACCENT_SOFT.raw())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(8.0);
        card.container(i18n_key("daw_i18n_col_header"), col_hdr, |hdr| {
            hdr.text(
                i18n_key("daw_i18n_col_primary"),
                tr.t(MessageKey::I18nColumnPrimaryTerm),
                TextStyle::sized(12.0),
            );
            hdr.text(
                i18n_key("daw_i18n_col_counterpart"),
                tr.t(MessageKey::I18nColumnCounterpartTerm),
                TextStyle::sized(12.0),
            );
            hdr.text(
                i18n_key("daw_i18n_col_category"),
                tr.t(MessageKey::I18nColumnCategory),
                TextStyle::sized(12.0),
            );
        });

        for (idx, entry) in entries.iter().take(metrics.max_glossary_rows).enumerate() {
            let bg = if idx % 2 == 0 {
                Token::SURFACE_SUNKEN.raw()
            } else {
                Token::SURFACE.raw()
            };
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(bg)
                .padding(Edges::ltrb(10.0, 4.0, 10.0, 4.0))
                .gap(8.0);
            card.container(
                i18n_key("daw_i18n_glossary_row") ^ (idx as u64 + 1),
                row_desc,
                |row| {
                    let primary_box = RawNodeDesc::container().column().flex_grow(1.0);
                    row.container(
                        i18n_key("daw_i18n_term_primary_box") ^ (idx as u64 + 1),
                        primary_box,
                        |p| {
                            p.text(
                                i18n_key("daw_i18n_term_primary") ^ (idx as u64 + 1),
                                entry.term_for(state.locale),
                                TextStyle::sized(12.0),
                            );
                        },
                    );
                    let counterpart_box = RawNodeDesc::container().column().flex_grow(1.0);
                    row.container(
                        i18n_key("daw_i18n_term_counter_box") ^ (idx as u64 + 1),
                        counterpart_box,
                        |c| {
                            c.text(
                                i18n_key("daw_i18n_term_counter") ^ (idx as u64 + 1),
                                entry.counterpart_for(state.locale),
                                TextStyle::sized(12.0),
                            );
                        },
                    );
                    row.badge(
                        i18n_key("daw_i18n_term_cat") ^ (idx as u64 + 1),
                        BadgeDesc::label(tr.t(entry.category.label_key())),
                    );
                    row.badge(
                        i18n_key("daw_i18n_term_std") ^ (idx as u64 + 1),
                        BadgeDesc::label(entry.unit_or_standard),
                    );
                },
            );
        }
    });
}

fn build_footer_bar(state: &I18nState, parent: &mut ViewBuilder<'_>) {
    let tr = state.translator();
    let keys_count = MessageKey::ALL.len().to_string();
    let terms_count = AUDIO_GLOSSARY.len().to_string();
    let coverage = tr
        .format(
            MessageKey::I18nCoverageSummary,
            &[("keys", &keys_count), ("terms", &terms_count)],
        )
        .unwrap_or_default();

    let footer_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
        .gap(10.0);

    parent.container(KEY_I18N_FOOTER, footer_desc, |footer| {
        footer.badge(
            i18n_key("daw_i18n_coverage_badge"),
            BadgeDesc::label(coverage),
        );
        footer.text(
            i18n_key("daw_i18n_instant_notice"),
            tr.t(MessageKey::I18nSwitchInstantNotice),
            TextStyle::sized(12.0),
        );
        footer.badge(
            i18n_key("daw_i18n_status_badge"),
            BadgeDesc::label(state.status_message.clone()),
        );
    });
}
