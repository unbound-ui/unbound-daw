use super::bond_eval::evaluate_cement_interval;
use super::types::{CementBondCblVdlModel, CementBondError, CementBondGrade};

pub fn export_cement_acceptance_csv(
    model: &CementBondCblVdlModel,
) -> Result<String, CementBondError> {
    let mut out = String::from(
        "井段编号,层位名称,顶深_米,底深_米,首波幅值_毫伏,衰减率_分贝每米,胶结指数,地层波清晰度,固井评级\n",
    );
    for rec in model.intervals.values() {
        let eval = evaluate_cement_interval(rec, &model.calibration)?;
        let grade_zh = match eval.grade {
            CementBondGrade::ExcellentIsolation => "优质封隔",
            CementBondGrade::GoodAcceptable => "合格封隔",
            CementBondGrade::ModerateMicroannulus => "微环隙预警",
            CementBondGrade::PoorChannelingReject => "窜槽不合格",
        };
        out.push_str(&format!(
            "{},{},{:.2},{:.2},{:.2},{:.2},{:.3},{:.2},{}\n",
            rec.interval_id,
            rec.zone_label_zh,
            rec.top_depth_m,
            rec.bottom_depth_m,
            rec.mean_cbl_amplitude_mv,
            eval.attenuation_db_m,
            eval.bond_index,
            rec.vdl_formation_arrival_ratio,
            grade_zh
        ));
    }
    Ok(out)
}
