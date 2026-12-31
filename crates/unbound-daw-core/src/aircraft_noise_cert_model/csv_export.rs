use super::types::{AircraftCertError, AircraftNoiseCertModel, CertMeasurementPoint};

pub fn export_cert_report_csv(model: &AircraftNoiseCertModel) -> Result<String, AircraftCertError> {
    model.validate()?;
    let mut out = String::from(
        "记录编号,飞机注册号,测点类型,最大起飞重量_吨,持续时间_秒,实测有效感觉噪声级,适航限值,裕度\n",
    );
    for run in model.runs.values() {
        let margin = run.limit_epnl_epndb - run.measured_epnl_epndb;
        let point_zh = match run.point {
            CertMeasurementPoint::LateralFullPower => "边线全推力",
            CertMeasurementPoint::FlyoverTakeoff => "起飞飞越",
            CertMeasurementPoint::ApproachLanding => "进近着陆",
        };
        out.push_str(&format!(
            "{},{},{},{:.1},{:.2},{:.2},{:.2},{:.2}\n",
            run.run_id,
            run.aircraft_reg_code,
            point_zh,
            run.mtow_tonnes,
            run.duration_10db_down_s,
            run.measured_epnl_epndb,
            run.limit_epnl_epndb,
            margin
        ));
    }
    Ok(out)
}
