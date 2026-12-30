use crate::interp_compliance_model::types::{
    HandoverScheduleEntry, InterpComplianceError, InterpComplianceModel,
};

pub const SHIFT_WARNING_LEAD_SECS: u32 = 300;

pub fn evaluate_handover_alert(active_shift_secs: u32, shift_limit_secs: u32) -> (u32, bool) {
    let remaining_secs = shift_limit_secs.saturating_sub(active_shift_secs);
    let handover_alert = remaining_secs <= SHIFT_WARNING_LEAD_SECS;
    (remaining_secs, handover_alert)
}

pub fn build_handover_entry(
    model: &InterpComplianceModel,
    booth_id: u8,
    standby_interpreter: impl Into<String>,
) -> Result<HandoverScheduleEntry, InterpComplianceError> {
    let telemetry = model
        .booth_telemetry
        .get(&booth_id)
        .ok_or(InterpComplianceError::BoothTelemetryMissing(booth_id))?;
    let (remaining_secs, handover_alert) =
        evaluate_handover_alert(telemetry.active_shift_secs, model.shift_limit_secs);
    Ok(HandoverScheduleEntry {
        booth_id,
        current_interpreter: telemetry.interpreter_name.clone(),
        standby_interpreter: standby_interpreter.into(),
        remaining_secs,
        handover_alert,
    })
}

pub fn refresh_handover_plan(model: &mut InterpComplianceModel) -> Vec<u8> {
    let mut alerted_booths = Vec::new();
    for (&booth_id, telemetry) in &model.booth_telemetry {
        let (remaining_secs, handover_alert) =
            evaluate_handover_alert(telemetry.active_shift_secs, model.shift_limit_secs);
        let entry = model
            .handover_plan
            .entry(booth_id)
            .or_insert_with(|| HandoverScheduleEntry {
                booth_id,
                current_interpreter: telemetry.interpreter_name.clone(),
                standby_interpreter: String::new(),
                remaining_secs,
                handover_alert,
            });
        entry.current_interpreter = telemetry.interpreter_name.clone();
        entry.remaining_secs = remaining_secs;
        entry.handover_alert = handover_alert;
        if handover_alert {
            alerted_booths.push(booth_id);
        }
    }
    alerted_booths
}
