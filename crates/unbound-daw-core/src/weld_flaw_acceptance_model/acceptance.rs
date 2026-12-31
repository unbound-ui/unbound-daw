use crate::weld_flaw_acceptance_model::dac_eval::{
    interpolate_dac_reference_percent, relative_db_to_dac,
};
use crate::weld_flaw_acceptance_model::types::{
    AcceptanceCodeStandard, AcceptanceVerdict, FlawEvaluationOutcome, FlawIndicationKind,
    WeldAcceptanceError, WeldFlawAcceptanceModel, WeldFlawIndication,
};

struct StandardThresholds {
    recording_db: f64,
    evaluation_db: f64,
    max_allowable_length_mm: f64,
}

fn thresholds_for_standard(
    standard: AcceptanceCodeStandard,
    weld_thickness_mm: f64,
) -> StandardThresholds {
    match standard {
        AcceptanceCodeStandard::Iso19285Level2 => StandardThresholds {
            recording_db: -10.0,
            evaluation_db: -4.0,
            max_allowable_length_mm: (0.5 * weld_thickness_mm).max(4.0),
        },
        AcceptanceCodeStandard::Iso19285Level3 => StandardThresholds {
            recording_db: -6.0,
            evaluation_db: 0.0,
            max_allowable_length_mm: (0.75 * weld_thickness_mm).max(6.0),
        },
        AcceptanceCodeStandard::AsmeSecVArt4 => {
            let max_len = if weld_thickness_mm < 19.0 {
                6.0
            } else if weld_thickness_mm <= 57.0 {
                weld_thickness_mm / 3.0
            } else {
                19.0
            };
            StandardThresholds {
                recording_db: -6.0,
                evaluation_db: 0.0,
                max_allowable_length_mm: max_len,
            }
        }
    }
}

fn is_planar_flaw(kind: FlawIndicationKind) -> bool {
    matches!(
        kind,
        FlawIndicationKind::PlanarCrack
            | FlawIndicationKind::LackOfFusion
            | FlawIndicationKind::IncompletePenetration
    )
}

fn evaluate_single_indication(
    standard: AcceptanceCodeStandard,
    weld_thickness_mm: f64,
    dac_reference_percent: f64,
    indication: &WeldFlawIndication,
) -> Result<FlawEvaluationOutcome, WeldAcceptanceError> {
    let rel_db = relative_db_to_dac(indication.measured_amplitude_percent, dac_reference_percent)?;
    let thresholds = thresholds_for_standard(standard, weld_thickness_mm);

    let (verdict, summary_zh) = if indication.kind == FlawIndicationKind::GeometricEcho {
        (
            AcceptanceVerdict::Acceptable,
            String::from("几何结构反射回波，判定合格"),
        )
    } else if is_planar_flaw(indication.kind) {
        if rel_db >= thresholds.recording_db {
            (
                AcceptanceVerdict::RejectedRepairRequired,
                String::from("平面类缺陷波幅达到记录门限，零容忍判超标返修"),
            )
        } else {
            (
                AcceptanceVerdict::Acceptable,
                String::from("平面类指示波幅低于记录门限，判定合格"),
            )
        }
    } else if rel_db >= thresholds.evaluation_db
        && (indication.length_mm > thresholds.max_allowable_length_mm
            || rel_db >= thresholds.evaluation_db + 6.0)
    {
        (
            AcceptanceVerdict::RejectedRepairRequired,
            String::from("体积型缺陷波幅或当量长度超过验收限值，判超标返修"),
        )
    } else if rel_db >= thresholds.recording_db {
        (
            AcceptanceVerdict::RecordableOnly,
            String::from("缺陷波幅达到记录门限且未超返修限值，仅作记录"),
        )
    } else {
        (
            AcceptanceVerdict::Acceptable,
            String::from("缺陷波幅低于记录门限，判定合格"),
        )
    };

    Ok(FlawEvaluationOutcome {
        indication_id: indication.indication_id,
        dac_reference_percent,
        relative_db_to_dac: rel_db,
        max_allowable_length_mm: thresholds.max_allowable_length_mm,
        verdict,
        summary_zh,
    })
}

pub fn evaluate_weld_acceptance(
    model: &WeldFlawAcceptanceModel,
) -> Result<Vec<FlawEvaluationOutcome>, WeldAcceptanceError> {
    model.validate()?;
    let mut outcomes = Vec::with_capacity(model.indications.len());
    for indication in model.indications.values() {
        let dac_reference_percent =
            interpolate_dac_reference_percent(&model.dac_curve, indication.sound_path_mm)?;
        let outcome = evaluate_single_indication(
            model.standard,
            model.weld_thickness_mm,
            dac_reference_percent,
            indication,
        )?;
        outcomes.push(outcome);
    }
    Ok(outcomes)
}
