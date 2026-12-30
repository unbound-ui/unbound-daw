use crate::views::archive_delivery_ui::layout::{ArchiveDeliveryLayout, rect_contains_point};
use crate::views::archive_delivery_ui::state::{
    ArchiveDeliveryUiCommand, ArchiveDeliveryUiSnapshot, DeliveryWizardStep, MAX_VISIBLE_STEM_ROWS,
};

#[must_use]
pub fn hit_test_archive_delivery(
    state: &ArchiveDeliveryUiSnapshot,
    layout: &ArchiveDeliveryLayout,
    x: f32,
    y: f32,
) -> Option<ArchiveDeliveryUiCommand> {
    if !rect_contains_point(layout.root_rect, x, y) {
        return None;
    }

    for (idx, step) in DeliveryWizardStep::ALL.iter().enumerate() {
        if rect_contains_point(layout.step_tab_rects[idx], x, y) {
            return Some(ArchiveDeliveryUiCommand::GoToStep(*step));
        }
    }

    if rect_contains_point(layout.prev_btn_rect, x, y) {
        let prev = state.step.prev();
        return if prev != state.step {
            Some(ArchiveDeliveryUiCommand::GoToStep(prev))
        } else {
            None
        };
    }

    if rect_contains_point(layout.next_btn_rect, x, y) {
        let next = state.step.next();
        return if next != state.step {
            Some(ArchiveDeliveryUiCommand::GoToStep(next))
        } else {
            None
        };
    }

    if rect_contains_point(layout.reset_btn_rect, x, y) {
        return Some(ArchiveDeliveryUiCommand::ResetWizard);
    }

    if rect_contains_point(layout.verify_btn_rect, x, y) {
        return Some(ArchiveDeliveryUiCommand::VerifyExistingArchive);
    }

    if rect_contains_point(layout.start_seal_btn_rect, x, y) {
        return if state.can_start_seal() {
            Some(ArchiveDeliveryUiCommand::StartSealAndExport)
        } else {
            None
        };
    }

    match state.step {
        DeliveryWizardStep::SelectStemsAndFormat => {
            for (idx, stem) in state.stems.iter().take(MAX_VISIBLE_STEM_ROWS).enumerate() {
                if rect_contains_point(layout.stem_row_rects[idx], x, y) {
                    return Some(ArchiveDeliveryUiCommand::ToggleStemSelection(
                        stem.stem_id.clone(),
                    ));
                }
            }
            None
        }
        DeliveryWizardStep::ConfigureEncryption => {
            if rect_contains_point(layout.encryption_toggle_rect, x, y) {
                return Some(ArchiveDeliveryUiCommand::ToggleEncryption(
                    !state.encryption_enabled,
                ));
            }
            if rect_contains_point(layout.kdf_toggle_rect, x, y) {
                return Some(ArchiveDeliveryUiCommand::ToggleHighSecurityKdf(
                    !state.high_security_kdf,
                ));
            }
            None
        }
        DeliveryWizardStep::VerifyManifestAndSeal | DeliveryWizardStep::CompletedReceipt => None,
    }
}
