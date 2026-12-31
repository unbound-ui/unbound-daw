use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::archive_delivery_ui::copy::{
    COPY_BTN_NEXT_STEP, COPY_BTN_PREV_STEP, COPY_BTN_RESET_WIZARD, COPY_BTN_START_SEAL,
    COPY_BTN_VERIFY_ARCHIVE, COPY_COL_CHECK, COPY_COL_DIGEST, COPY_COL_LOUDNESS, COPY_COL_NAME,
    COPY_COL_ROLE, COPY_CRYPTO_GATE_BLOCKED, COPY_CRYPTO_GATE_OK, COPY_EMPTY_STEMS,
    COPY_LABEL_CLIENT_CODE, COPY_LABEL_ENCRYPTION_ENABLE, COPY_LABEL_ENCRYPTION_OFF,
    COPY_LABEL_ENCRYPTION_ON, COPY_LABEL_ENCRYPTION_STATUS, COPY_LABEL_KDF_HIGH,
    COPY_LABEL_KDF_MODE, COPY_LABEL_KDF_STANDARD, COPY_LABEL_MERKLE_EMPTY, COPY_LABEL_MERKLE_ROOT,
    COPY_LABEL_NO_STEM_BLOCKED, COPY_LABEL_PASSPHRASE_STRENGTH, COPY_LABEL_PROGRESS,
    COPY_LABEL_PROJECT, COPY_LABEL_RECEIPT_DONE, COPY_LABEL_RECEIPT_ERROR,
    COPY_LABEL_SELECTED_COUNT, COPY_LABEL_STATUS, COPY_LABEL_VERIFY_TIP, COPY_SECTION_CRYPTO,
    COPY_SECTION_CRYPTO_HINT, COPY_SECTION_MANIFEST, COPY_SECTION_MANIFEST_HINT,
    COPY_SECTION_RECEIPT, COPY_SECTION_RECEIPT_HINT, COPY_SECTION_STEMS, COPY_SECTION_STEMS_HINT,
    COPY_WIZARD_SUBTITLE, COPY_WIZARD_TITLE, format_progress_percent, format_selected_count,
    format_stem_loudness_pair, passphrase_strength_label, wizard_step_label,
};
use crate::views::archive_delivery_ui::layout::ArchiveDeliveryLayout;
use crate::views::archive_delivery_ui::state::{
    ArchiveDeliveryColors, ArchiveDeliveryUiSnapshot, DeliveryWizardStep, MAX_VISIBLE_STEM_ROWS,
    PassphraseStrengthLevel,
};
use crate::views::studio_theme::palette::Rgba8;

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: ArchiveDeliveryColors::draw2d(fill),
        stroke: ArchiveDeliveryColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - 14.0) * 0.5,
            (rect.size.x - 16.0).max(20.0),
            14.0,
        ),
        label,
        9.5,
        ArchiveDeliveryColors::draw2d(text_color),
    ));
}

fn push_panel_frame(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    colors: &ArchiveDeliveryColors,
    radius: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.panel_bg),
        stroke: ArchiveDeliveryColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
}

pub fn render_archive_delivery_frame(
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.canvas_bg),
        stroke: ArchiveDeliveryColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, layout, colors);
    push_stepper(&mut cmds, state, layout, colors);

    push_panel_frame(&mut cmds, layout.body_rect, colors, 8.0);
    match state.step {
        DeliveryWizardStep::SelectStemsAndFormat => {
            push_step_stems(&mut cmds, state, layout, colors)
        }
        DeliveryWizardStep::ConfigureEncryption => {
            push_step_encryption(&mut cmds, state, layout, colors)
        }
        DeliveryWizardStep::VerifyManifestAndSeal => {
            push_step_manifest(&mut cmds, state, layout, colors)
        }
        DeliveryWizardStep::CompletedReceipt => push_step_receipt(&mut cmds, state, layout, colors),
    }

    push_footer(&mut cmds, state, layout, colors);
    cmds
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) {
    let rect = layout.header_rect;
    push_panel_frame(cmds, rect, colors, 8.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 320.0, 18.0),
        COPY_WIZARD_TITLE,
        13.0,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 29.0,
            (rect.size.x - 240.0).max(200.0),
            16.0,
        ),
        COPY_WIZARD_SUBTITLE,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 186.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 14.0,
        rect.origin.y + 13.0,
        badge_w,
        28.0,
    );
    let badge_color = if state.has_error {
        colors.status_error
    } else if state.can_start_seal() {
        colors.status_success
    } else {
        colors.status_warning
    };
    let count_text = format_selected_count(state.selected_stem_count(), state.stems.len());
    let badge_label = format!("{COPY_LABEL_SELECTED_COUNT}：{count_text}");
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.lcd_bg),
        stroke: ArchiveDeliveryColors::draw2d(badge_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 7.0,
            badge_rect.size.x - 20.0,
            14.0,
        ),
        &badge_label,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.lcd_digits),
    ));
}

fn push_stepper(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) {
    push_panel_frame(cmds, layout.stepper_rect, colors, 8.0);
    let current_idx = state.step.index();
    for (idx, step) in DeliveryWizardStep::ALL.iter().enumerate() {
        let rect = layout.step_tab_rects[idx];
        let active = idx == current_idx;
        let completed = idx < current_idx;
        let fill = if active {
            colors.accent_primary
        } else if completed {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if active || completed {
            colors.selection_border
        } else {
            colors.control_border
        };
        let text_color = if active {
            colors.text_on_accent
        } else if completed {
            colors.text_primary
        } else {
            colors.text_secondary
        };
        let label = format!("{}. {}", idx + 1, wizard_step_label(*step));
        push_button(cmds, rect, &label, fill, stroke, text_color);
    }
}

fn push_step_stems(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) {
    let body = layout.body_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(body.origin.x + 14.0, body.origin.y + 8.0, 220.0, 18.0),
        COPY_SECTION_STEMS,
        12.0,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            body.origin.x + 210.0,
            body.origin.y + 9.0,
            (body.size.x - 224.0).max(200.0),
            16.0,
        ),
        COPY_SECTION_STEMS_HINT,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));

    let list_x = layout.stem_list_rect.origin.x;
    let list_w = layout.stem_list_rect.size.x;
    let col_check_w = 40.0;
    let col_name_w = (list_w * 0.28).max(120.0);
    let col_role_w = 96.0;
    let col_loud_w = 180.0;
    let col_digest_x = list_x + col_check_w + col_name_w + col_role_w + col_loud_w + 18.0;
    let col_digest_w = (list_x + list_w - col_digest_x - 8.0).max(80.0);
    let col_header_y = body.origin.y + 32.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(list_x + 4.0, col_header_y, col_check_w, 14.0),
        COPY_COL_CHECK,
        9.0,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(list_x + col_check_w + 4.0, col_header_y, col_name_w, 14.0),
        COPY_COL_NAME,
        9.0,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            list_x + col_check_w + col_name_w + 8.0,
            col_header_y,
            col_role_w,
            14.0,
        ),
        COPY_COL_ROLE,
        9.0,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            list_x + col_check_w + col_name_w + col_role_w + 14.0,
            col_header_y,
            col_loud_w,
            14.0,
        ),
        COPY_COL_LOUDNESS,
        9.0,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_digest_x, col_header_y, col_digest_w, 14.0),
        COPY_COL_DIGEST,
        9.0,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));

    if state.stems.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.stem_list_rect,
            radii: [6.0; 4],
            fill: ArchiveDeliveryColors::draw2d(colors.card_bg),
            stroke: ArchiveDeliveryColors::draw2d(colors.control_border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.stem_list_rect.origin.x + 16.0,
                layout.stem_list_rect.origin.y + 24.0,
                layout.stem_list_rect.size.x - 32.0,
                16.0,
            ),
            COPY_EMPTY_STEMS,
            10.5,
            ArchiveDeliveryColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (idx, stem) in state.stems.iter().take(MAX_VISIBLE_STEM_ROWS).enumerate() {
        let row_rect = layout.stem_row_rects[idx];
        let row_fill = if stem.selected {
            colors.selection_fill
        } else if idx % 2 == 0 {
            colors.card_bg
        } else {
            colors.panel_bg
        };
        let row_stroke = if stem.selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: ArchiveDeliveryColors::draw2d(row_fill),
            stroke: ArchiveDeliveryColors::draw2d(row_stroke),
            stroke_width: if stem.selected { 1.0 } else { 0.4 },
            opacity: 1.0,
        });

        let check_size = (row_rect.size.y - 8.0).clamp(10.0, 14.0);
        let check_rect = Rect::new(
            row_rect.origin.x + 10.0,
            row_rect.origin.y + (row_rect.size.y - check_size) * 0.5,
            check_size,
            check_size,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: check_rect,
            radii: [3.0; 4],
            fill: ArchiveDeliveryColors::draw2d(if stem.selected {
                colors.accent_primary
            } else {
                colors.meter_track
            }),
            stroke: ArchiveDeliveryColors::draw2d(if stem.selected {
                colors.accent_primary
            } else {
                colors.control_border
            }),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let text_y = row_rect.origin.y + (row_rect.size.y - 13.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(list_x + col_check_w + 4.0, text_y, col_name_w - 6.0, 13.0),
            &stem.display_name,
            9.5,
            ArchiveDeliveryColors::draw2d(colors.text_primary),
        ));

        let badge_h = (row_rect.size.y - 6.0).clamp(12.0, 18.0);
        let badge_y = row_rect.origin.y + (row_rect.size.y - badge_h) * 0.5;
        let role_x = list_x + col_check_w + col_name_w + 8.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(role_x, badge_y, col_role_w - 8.0, badge_h),
            radii: [3.0; 4],
            fill: ArchiveDeliveryColors::draw2d(colors.lcd_bg),
            stroke: ArchiveDeliveryColors::draw2d(colors.lcd_border),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                role_x + 6.0,
                badge_y + (badge_h - 12.0) * 0.5,
                col_role_w - 20.0,
                12.0,
            ),
            &stem.role_label_zh,
            8.5,
            ArchiveDeliveryColors::draw2d(colors.text_secondary),
        ));

        let loud_text = format_stem_loudness_pair(stem.integrated_lufs, stem.true_peak_dbtp);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                list_x + col_check_w + col_name_w + col_role_w + 14.0,
                text_y,
                col_loud_w - 6.0,
                13.0,
            ),
            &loud_text,
            9.0,
            ArchiveDeliveryColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(col_digest_x, text_y, col_digest_w, 13.0),
            &stem.sha256_short_hex,
            9.0,
            ArchiveDeliveryColors::draw2d(colors.lcd_digits),
        ));
    }
}

fn push_step_encryption(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) {
    let body = layout.body_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(body.origin.x + 18.0, body.origin.y + 14.0, 280.0, 18.0),
        COPY_SECTION_CRYPTO,
        12.5,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            body.origin.x + 18.0,
            body.origin.y + 36.0,
            (body.size.x - 36.0).max(240.0),
            16.0,
        ),
        COPY_SECTION_CRYPTO_HINT,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));

    let enc_rect = layout.encryption_toggle_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: enc_rect,
        radii: [6.0; 4],
        fill: ArchiveDeliveryColors::draw2d(if state.encryption_enabled {
            colors.selection_fill
        } else {
            colors.card_bg
        }),
        stroke: ArchiveDeliveryColors::draw2d(if state.encryption_enabled {
            colors.selection_border
        } else {
            colors.control_border
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            enc_rect.origin.x + 14.0,
            enc_rect.origin.y + 15.0,
            220.0,
            16.0,
        ),
        COPY_LABEL_ENCRYPTION_ENABLE,
        11.0,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    push_button(
        cmds,
        Rect::new(
            enc_rect.origin.x + enc_rect.size.x - 168.0,
            enc_rect.origin.y + 10.0,
            154.0,
            26.0,
        ),
        if state.encryption_enabled {
            COPY_LABEL_ENCRYPTION_ON
        } else {
            COPY_LABEL_ENCRYPTION_OFF
        },
        if state.encryption_enabled {
            colors.accent_primary
        } else {
            colors.meter_track
        },
        if state.encryption_enabled {
            colors.accent_primary
        } else {
            colors.control_border
        },
        if state.encryption_enabled {
            colors.text_on_accent
        } else {
            colors.text_secondary
        },
    );

    let kdf_rect = layout.kdf_toggle_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: kdf_rect,
        radii: [6.0; 4],
        fill: ArchiveDeliveryColors::draw2d(if state.high_security_kdf {
            colors.selection_fill
        } else {
            colors.card_bg
        }),
        stroke: ArchiveDeliveryColors::draw2d(if state.high_security_kdf {
            colors.selection_border
        } else {
            colors.control_border
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            kdf_rect.origin.x + 14.0,
            kdf_rect.origin.y + 15.0,
            220.0,
            16.0,
        ),
        COPY_LABEL_KDF_MODE,
        11.0,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            kdf_rect.origin.x + kdf_rect.size.x - 240.0,
            kdf_rect.origin.y + 15.0,
            226.0,
            16.0,
        ),
        if state.high_security_kdf {
            COPY_LABEL_KDF_HIGH
        } else {
            COPY_LABEL_KDF_STANDARD
        },
        9.5,
        ArchiveDeliveryColors::draw2d(colors.lcd_digits),
    ));

    let strength_y = kdf_rect.origin.y + kdf_rect.size.y + 20.0;
    let strength_card = Rect::new(kdf_rect.origin.x, strength_y, kdf_rect.size.x, 94.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: strength_card,
        radii: [6.0; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.card_bg),
        stroke: ArchiveDeliveryColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            strength_card.origin.x + 14.0,
            strength_card.origin.y + 12.0,
            220.0,
            16.0,
        ),
        COPY_LABEL_PASSPHRASE_STRENGTH,
        10.5,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));

    let strength_color = match state.passphrase_strength {
        PassphraseStrengthLevel::TooShort => colors.status_error,
        PassphraseStrengthLevel::Fair => colors.status_warning,
        PassphraseStrengthLevel::Strong => colors.accent_primary,
        PassphraseStrengthLevel::CommercialGrade => colors.status_success,
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            strength_card.origin.x + strength_card.size.x - 260.0,
            strength_card.origin.y + 12.0,
            246.0,
            16.0,
        ),
        passphrase_strength_label(state.passphrase_strength),
        10.0,
        ArchiveDeliveryColors::draw2d(strength_color),
    ));

    let bar_w = (strength_card.size.x - 28.0).max(200.0);
    let bar_rect = Rect::new(
        strength_card.origin.x + 14.0,
        strength_card.origin.y + 38.0,
        bar_w,
        12.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [6.0; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.meter_track),
        stroke: ArchiveDeliveryColors::draw2d(colors.control_border),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    let fill_w = (bar_w * state.passphrase_strength.score_fraction()).max(12.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_rect.origin.x, bar_rect.origin.y, fill_w, 12.0),
        radii: [6.0; 4],
        fill: ArchiveDeliveryColors::draw2d(strength_color),
        stroke: ArchiveDeliveryColors::draw2d(strength_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let gate_blocked =
        state.encryption_enabled && state.passphrase_strength == PassphraseStrengthLevel::TooShort;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            strength_card.origin.x + 14.0,
            strength_card.origin.y + 62.0,
            bar_w,
            16.0,
        ),
        if gate_blocked {
            COPY_CRYPTO_GATE_BLOCKED
        } else {
            COPY_CRYPTO_GATE_OK
        },
        9.5,
        ArchiveDeliveryColors::draw2d(if gate_blocked {
            colors.status_error
        } else {
            colors.status_success
        }),
    ));
}

fn push_step_manifest(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) {
    let body = layout.body_rect;
    let x = body.origin.x + 18.0;
    let w = (body.size.x - 36.0).max(360.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(x, body.origin.y + 14.0, 280.0, 18.0),
        COPY_SECTION_MANIFEST,
        12.5,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x, body.origin.y + 36.0, w, 16.0),
        COPY_SECTION_MANIFEST_HINT,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));

    let merkle_text = if state.merkle_root_hex.trim().is_empty() {
        COPY_LABEL_MERKLE_EMPTY
    } else {
        state.merkle_root_hex.as_str()
    };
    let rows = [
        (COPY_LABEL_PROJECT, state.project_title.as_str()),
        (COPY_LABEL_CLIENT_CODE, state.client_code.as_str()),
        (
            COPY_LABEL_ENCRYPTION_STATUS,
            if state.encryption_enabled {
                COPY_LABEL_ENCRYPTION_ON
            } else {
                COPY_LABEL_ENCRYPTION_OFF
            },
        ),
        (COPY_LABEL_MERKLE_ROOT, merkle_text),
    ];

    let mut cy = body.origin.y + 66.0;
    for (label, value) in rows {
        let card = Rect::new(x, cy, w, 40.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: ArchiveDeliveryColors::draw2d(colors.lcd_bg),
            stroke: ArchiveDeliveryColors::draw2d(colors.lcd_border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(card.origin.x + 12.0, card.origin.y + 12.0, 160.0, 16.0),
            label,
            10.0,
            ArchiveDeliveryColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(card.origin.x + 180.0, card.origin.y + 12.0, w - 196.0, 16.0),
            value,
            10.0,
            ArchiveDeliveryColors::draw2d(colors.lcd_digits),
        ));
        cy += 48.0;
    }

    let tip = if state.selected_stem_count() == 0 {
        COPY_LABEL_NO_STEM_BLOCKED
    } else if state.encryption_enabled
        && state.passphrase_strength == PassphraseStrengthLevel::TooShort
    {
        COPY_CRYPTO_GATE_BLOCKED
    } else {
        COPY_LABEL_VERIFY_TIP
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(x, cy + 6.0, w, 16.0),
        tip,
        9.5,
        ArchiveDeliveryColors::draw2d(if state.can_start_seal() {
            colors.text_secondary
        } else {
            colors.status_error
        }),
    ));
}

fn push_step_receipt(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) {
    let body = layout.body_rect;
    let x = body.origin.x + 18.0;
    let w = (body.size.x - 36.0).max(360.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(x, body.origin.y + 14.0, 260.0, 18.0),
        COPY_SECTION_RECEIPT,
        12.5,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x, body.origin.y + 36.0, w, 16.0),
        COPY_SECTION_RECEIPT_HINT,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));

    let banner_color = if state.has_error {
        colors.status_error
    } else {
        colors.status_success
    };
    let banner = Rect::new(x, body.origin.y + 68.0, w, 58.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: banner,
        radii: [8.0; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.card_bg),
        stroke: ArchiveDeliveryColors::draw2d(banner_color),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(banner.origin.x + 26.0, banner.origin.y + 29.0),
        radius: 10.0,
        fill: ArchiveDeliveryColors::draw2d(banner_color),
        stroke: ArchiveDeliveryColors::draw2d(banner_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            banner.origin.x + 48.0,
            banner.origin.y + 12.0,
            w - 64.0,
            18.0,
        ),
        if state.has_error {
            COPY_LABEL_RECEIPT_ERROR
        } else {
            COPY_LABEL_RECEIPT_DONE
        },
        12.0,
        ArchiveDeliveryColors::draw2d(banner_color),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            banner.origin.x + 48.0,
            banner.origin.y + 33.0,
            w - 64.0,
            16.0,
        ),
        &state.status_message_zh,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));

    let summary_card = Rect::new(x, body.origin.y + 142.0, w, 92.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_card,
        radii: [6.0; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.lcd_bg),
        stroke: ArchiveDeliveryColors::draw2d(colors.lcd_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let count_line = format!(
        "{COPY_LABEL_SELECTED_COUNT}：{}",
        format_selected_count(state.selected_stem_count(), state.stems.len())
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_card.origin.x + 14.0,
            summary_card.origin.y + 14.0,
            w - 28.0,
            16.0,
        ),
        &count_line,
        10.0,
        ArchiveDeliveryColors::draw2d(colors.text_primary),
    ));
    let root_line = format!(
        "{COPY_LABEL_MERKLE_ROOT}：{}",
        if state.merkle_root_hex.trim().is_empty() {
            COPY_LABEL_MERKLE_EMPTY
        } else {
            state.merkle_root_hex.as_str()
        }
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_card.origin.x + 14.0,
            summary_card.origin.y + 38.0,
            w - 28.0,
            16.0,
        ),
        &root_line,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.lcd_digits),
    ));
    let progress_line = format!(
        "{COPY_LABEL_PROGRESS}：{}",
        format_progress_percent(state.sanitized_progress())
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_card.origin.x + 14.0,
            summary_card.origin.y + 62.0,
            w - 28.0,
            16.0,
        ),
        &progress_line,
        9.5,
        ArchiveDeliveryColors::draw2d(colors.text_secondary),
    ));
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    colors: &ArchiveDeliveryColors,
) {
    push_panel_frame(cmds, layout.footer_rect, colors, 8.0);

    let bar = layout.progress_bar_rect;
    let progress = state.sanitized_progress();
    let progress_color = if state.has_error {
        colors.status_error
    } else if progress >= 0.999 {
        colors.status_success
    } else {
        colors.accent_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [4.0; 4],
        fill: ArchiveDeliveryColors::draw2d(colors.meter_track),
        stroke: ArchiveDeliveryColors::draw2d(colors.control_border),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    if progress > 0.005 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar.origin.x,
                bar.origin.y,
                (bar.size.x * progress).max(6.0),
                bar.size.y,
            ),
            radii: [4.0; 4],
            fill: ArchiveDeliveryColors::draw2d(progress_color),
            stroke: ArchiveDeliveryColors::draw2d(progress_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    push_button(
        cmds,
        layout.prev_btn_rect,
        COPY_BTN_PREV_STEP,
        colors.card_bg,
        colors.control_border,
        if state.step.index() == 0 {
            colors.text_disabled
        } else {
            colors.text_primary
        },
    );
    push_button(
        cmds,
        layout.next_btn_rect,
        COPY_BTN_NEXT_STEP,
        colors.card_bg,
        colors.control_border,
        if state.step.index() == 3 {
            colors.text_disabled
        } else {
            colors.text_primary
        },
    );

    let status_x = layout.next_btn_rect.origin.x + layout.next_btn_rect.size.x + 12.0;
    let status_w = (layout.reset_btn_rect.origin.x - status_x - 10.0).max(60.0);
    let status_line = format!(
        "{COPY_LABEL_STATUS}：{} ({})",
        state.status_message_zh,
        format_progress_percent(progress)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status_x,
            layout.prev_btn_rect.origin.y + 7.0,
            status_w,
            14.0,
        ),
        &status_line,
        9.0,
        ArchiveDeliveryColors::draw2d(if state.has_error {
            colors.status_error
        } else {
            colors.text_secondary
        }),
    ));

    push_button(
        cmds,
        layout.reset_btn_rect,
        COPY_BTN_RESET_WIZARD,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
    );
    push_button(
        cmds,
        layout.verify_btn_rect,
        COPY_BTN_VERIFY_ARCHIVE,
        colors.accent_soft,
        colors.selection_border,
        colors.text_primary,
    );

    let can_seal = state.can_start_seal();
    push_button(
        cmds,
        layout.start_seal_btn_rect,
        COPY_BTN_START_SEAL,
        if can_seal {
            colors.accent_primary
        } else {
            colors.meter_track
        },
        if can_seal {
            colors.accent_primary
        } else {
            colors.control_border
        },
        if can_seal {
            colors.text_on_accent
        } else {
            colors.text_disabled
        },
    );
}
