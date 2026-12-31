pub const AIRCRAFT_NOISE_CERT_MAX_DRAW_COMMANDS: usize = 950;
pub const W4_AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS: usize = 1150;
pub const AEROACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAX_VISIBLE_CERT_ROWS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertLedgerFilter {
    All,
    LateralOnly,
    FlyoverOnly,
    ApproachOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CertLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl CertLedgerViewport {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AircraftCertRowVm {
    pub run_id: u64,
    pub aircraft_reg_code: String,
    pub point_label_zh: String,
    pub measured_epnl: f32,
    pub limit_epnl: f32,
    pub margin_epndb: f32,
    pub verdict_label_zh: String,
    pub audit_label_zh: String,
    pub exceeded: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AircraftNoiseCertViewState {
    pub project_code: String,
    pub chapter_label_zh: String,
    pub filter: CertLedgerFilter,
    pub selected_run_id: Option<u64>,
    pub cumulative_margin_epndb: f32,
    pub required_margin_epndb: f32,
    pub overall_compliant: bool,
    pub checksum_hex: String,
    pub rows: Vec<AircraftCertRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CertLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl AircraftCertRowVm {
    pub fn matches_filter(&self, filter: CertLedgerFilter) -> bool {
        match filter {
            CertLedgerFilter::All => true,
            CertLedgerFilter::LateralOnly => self.point_label_zh.contains("边线"),
            CertLedgerFilter::FlyoverOnly => self.point_label_zh.contains("飞越"),
            CertLedgerFilter::ApproachOnly => self.point_label_zh.contains("进近"),
        }
    }
}

impl AircraftNoiseCertViewState {
    pub fn filtered_rows(&self) -> Vec<&AircraftCertRowVm> {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter))
            .collect()
    }

    pub fn exceeded_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter) && row.exceeded)
            .count()
    }

    pub fn sample_demo_state() -> Self {
        Self {
            project_code: String::from("C919-CERT-2026-01"),
            chapter_label_zh: String::from("国际民航附件十六第14章"),
            filter: CertLedgerFilter::All,
            selected_run_id: Some(102),
            cumulative_margin_epndb: 21.45,
            required_margin_epndb: 17.0,
            overall_compliant: true,
            checksum_hex: String::from("0x9e3779b97f4a7c15"),
            rows: vec![
                AircraftCertRowVm {
                    run_id: 101,
                    aircraft_reg_code: String::from("B-001A"),
                    point_label_zh: String::from("边线全推力"),
                    measured_epnl: 88.20,
                    limit_epnl: 96.60,
                    margin_epndb: 8.40,
                    verdict_label_zh: String::from("适航达标"),
                    audit_label_zh: String::from("已签认"),
                    exceeded: false,
                },
                AircraftCertRowVm {
                    run_id: 102,
                    aircraft_reg_code: String::from("B-001A"),
                    point_label_zh: String::from("起飞飞越"),
                    measured_epnl: 84.35,
                    limit_epnl: 91.50,
                    margin_epndb: 7.15,
                    verdict_label_zh: String::from("适航达标"),
                    audit_label_zh: String::from("待复核"),
                    exceeded: false,
                },
                AircraftCertRowVm {
                    run_id: 103,
                    aircraft_reg_code: String::from("B-001A"),
                    point_label_zh: String::from("进近着陆"),
                    measured_epnl: 92.80,
                    limit_epnl: 98.70,
                    margin_epndb: 5.90,
                    verdict_label_zh: String::from("适航达标"),
                    audit_label_zh: String::from("已签认"),
                    exceeded: false,
                },
                AircraftCertRowVm {
                    run_id: 104,
                    aircraft_reg_code: String::from("B-001C"),
                    point_label_zh: String::from("边线全推力"),
                    measured_epnl: 97.10,
                    limit_epnl: 96.60,
                    margin_epndb: -0.50,
                    verdict_label_zh: String::from("噪声超限"),
                    audit_label_zh: String::from("退回复测"),
                    exceeded: true,
                },
                AircraftCertRowVm {
                    run_id: 105,
                    aircraft_reg_code: String::from("B-001C"),
                    point_label_zh: String::from("起飞飞越"),
                    measured_epnl: 86.40,
                    limit_epnl: 91.50,
                    margin_epndb: 5.10,
                    verdict_label_zh: String::from("适航达标"),
                    audit_label_zh: String::from("待复核"),
                    exceeded: false,
                },
                AircraftCertRowVm {
                    run_id: 106,
                    aircraft_reg_code: String::from("B-001C"),
                    point_label_zh: String::from("进近着陆"),
                    measured_epnl: 94.15,
                    limit_epnl: 98.70,
                    margin_epndb: 4.55,
                    verdict_label_zh: String::from("适航达标"),
                    audit_label_zh: String::from("已签认"),
                    exceeded: false,
                },
            ],
        }
    }
}
