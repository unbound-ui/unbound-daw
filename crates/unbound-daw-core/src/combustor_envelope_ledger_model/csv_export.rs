use crate::combustor_envelope_ledger_model::envelope::evaluate_operating_point;
use crate::combustor_envelope_ledger_model::types::{
    CombustorEnvelopeError, CombustorEnvelopeLedgerModel, EnvelopeProtectionGrade,
};

pub fn export_combustor_envelope_csv(
    model: &CombustorEnvelopeLedgerModel,
) -> Result<String, CombustorEnvelopeError> {
    let mut out = String::from(
        "记录编号,运行工况,负荷百分比,当量比,值班燃料比,主频_赫兹,脉动压力_千帕,瑞利指数,保护等级\n",
    );
    for rec in model.records.values() {
        let eval = evaluate_operating_point(rec, &model.thresholds)?;
        let grade_zh = match eval.grade {
            EnvelopeProtectionGrade::NominalSafeEnvelope => "稳态安全",
            EnvelopeProtectionGrade::PrecursorWatch => "前兆关注",
            EnvelopeProtectionGrade::LoadRunbackTuning => "减负荷调优",
            EnvelopeProtectionGrade::EmergencyTripProtection => "紧急跳机",
        };
        out.push_str(&format!(
            "{},{},{:.1},{:.3},{:.1},{:.1},{:.2},{:.3},{}\n",
            rec.record_id,
            rec.operating_condition_zh,
            rec.load_pct,
            rec.equivalence_ratio,
            rec.pilot_fuel_split_pct,
            rec.dominant_freq_hz,
            rec.dynamic_pressure_kpa_rms,
            rec.normalized_rayleigh_index,
            grade_zh
        ));
    }
    Ok(out)
}
