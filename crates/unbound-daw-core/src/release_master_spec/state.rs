use super::model::{
    MasterManifestError, MasterManifestValidationReport, MasterSignOffState, ReleaseMasterManifest,
};

pub fn can_transition_sign_off(from: MasterSignOffState, to: MasterSignOffState) -> bool {
    matches!(
        (from, to),
        (MasterSignOffState::Draft, MasterSignOffState::PendingQc)
            | (
                MasterSignOffState::PendingQc,
                MasterSignOffState::ChangesRequired
            )
            | (
                MasterSignOffState::PendingQc,
                MasterSignOffState::ApprovedForRelease
            )
            | (
                MasterSignOffState::ChangesRequired,
                MasterSignOffState::PendingQc
            )
            | (
                MasterSignOffState::ChangesRequired,
                MasterSignOffState::Draft
            )
            | (
                MasterSignOffState::ApprovedForRelease,
                MasterSignOffState::Superseded
            )
    )
}

pub fn transition_sign_off_state(
    manifest: &mut ReleaseMasterManifest,
    next: MasterSignOffState,
    report: &MasterManifestValidationReport,
) -> Result<(), MasterManifestError> {
    let from = manifest.sign_off_state;
    if !can_transition_sign_off(from, next) {
        return Err(MasterManifestError::InvalidTransition { from, to: next });
    }
    if next == MasterSignOffState::ApprovedForRelease
        && (!report.passed || report.blocker_count > 0)
    {
        return Err(MasterManifestError::SignOffBlockedByErrors(
            report.blocker_count.max(1),
        ));
    }
    manifest.sign_off_state = next;
    Ok(())
}
