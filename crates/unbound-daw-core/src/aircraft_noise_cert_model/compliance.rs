use super::types::{
    AircraftCertError, AircraftCertEvaluationReport, AircraftNoiseCertModel, CertComplianceVerdict,
    CertMeasurementPoint, IcaoNoiseChapter, PointComplianceSummary,
};
use std::collections::BTreeMap;

const REQUIRED_POINTS: [CertMeasurementPoint; 3] = [
    CertMeasurementPoint::LateralFullPower,
    CertMeasurementPoint::FlyoverTakeoff,
    CertMeasurementPoint::ApproachLanding,
];

fn chapter_requirements(chapter: IcaoNoiseChapter) -> (f64, f64, &'static str) {
    match chapter {
        IcaoNoiseChapter::Chapter3 => (0.0, 0.0, "第三章"),
        IcaoNoiseChapter::Chapter4 => (10.0, 0.0, "第四章"),
        IcaoNoiseChapter::Chapter14 => (17.0, 1.0, "第十四章"),
    }
}

fn classify_point_verdict(margin_epndb: f64, min_single_margin: f64) -> CertComplianceVerdict {
    if margin_epndb < min_single_margin {
        CertComplianceVerdict::FailedLimitExceeded
    } else if margin_epndb < min_single_margin + 1.0 {
        CertComplianceVerdict::PassMarginal
    } else {
        CertComplianceVerdict::PassWithMargin
    }
}

pub fn evaluate_aircraft_noise_compliance(
    model: &AircraftNoiseCertModel,
) -> Result<AircraftCertEvaluationReport, AircraftCertError> {
    model.validate()?;

    let (required_cumulative, min_single_margin, chapter_zh) = chapter_requirements(model.chapter);
    let mut point_summaries = BTreeMap::new();
    let mut cumulative_margin = 0.0;
    let mut any_failed = false;
    let mut any_marginal = false;

    for point in REQUIRED_POINTS {
        let mut sum_measured = 0.0;
        let mut sum_limit = 0.0;
        let mut count: usize = 0;

        for run in model.runs.values() {
            if run.point == point {
                sum_measured += run.measured_epnl_epndb;
                sum_limit += run.limit_epnl_epndb;
                count += 1;
            }
        }

        if count == 0 {
            return Err(AircraftCertError::IncompleteMeasurementPoints);
        }

        let count_f64 = count as f64;
        let mean_epnl_epndb = sum_measured / count_f64;
        let limit_epnl_epndb = sum_limit / count_f64;
        let margin_epndb = limit_epnl_epndb - mean_epnl_epndb;
        let verdict = classify_point_verdict(margin_epndb, min_single_margin);

        if verdict == CertComplianceVerdict::FailedLimitExceeded {
            any_failed = true;
        } else if verdict == CertComplianceVerdict::PassMarginal {
            any_marginal = true;
        }

        cumulative_margin += margin_epndb;
        point_summaries.insert(
            point,
            PointComplianceSummary {
                point,
                mean_epnl_epndb,
                limit_epnl_epndb,
                margin_epndb,
                sample_count: count,
                verdict,
            },
        );
    }

    let overall_verdict = if any_failed || cumulative_margin < required_cumulative {
        CertComplianceVerdict::FailedLimitExceeded
    } else if any_marginal || cumulative_margin < required_cumulative + 3.0 {
        CertComplianceVerdict::PassMarginal
    } else {
        CertComplianceVerdict::PassWithMargin
    };

    let verdict_zh = match overall_verdict {
        CertComplianceVerdict::PassWithMargin => "裕度充足通过",
        CertComplianceVerdict::PassMarginal => "临界通过",
        CertComplianceVerdict::FailedLimitExceeded => "未达标需复测",
    };

    let summary_zh = format!(
        "按国际民航组织附件十六{chapter_zh}标准审定：三测点累计裕度 {:.2} 有效感觉噪声分贝，要求不低于 {:.2}，总体结论为{}。",
        cumulative_margin, required_cumulative, verdict_zh
    );

    Ok(AircraftCertEvaluationReport {
        chapter: model.chapter,
        point_summaries,
        cumulative_margin_epndb: cumulative_margin,
        required_cumulative_margin_epndb: required_cumulative,
        overall_verdict,
        summary_zh,
    })
}
