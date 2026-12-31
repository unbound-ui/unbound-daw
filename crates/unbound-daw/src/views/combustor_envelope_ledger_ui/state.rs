pub const COMBUSTOR_ENVELOPE_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const THERMOACOUST_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeLedgerFilter {
    AllRecords,
    WatchAndAbove,
    RunbackAndAbove,
    TripOnly,
}

impl EnvelopeLedgerFilter {
    pub fn matches_row(self, row: &EnvelopeLedgerRowVm) -> bool {
        match self {
            Self::AllRecords => true,
            Self::WatchAndAbove => row.severity_rank >= 1 || row.requires_emergency_trip,
            Self::RunbackAndAbove => row.severity_rank >= 2 || row.requires_emergency_trip,
            Self::TripOnly => row.severity_rank >= 3 || row.requires_emergency_trip,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl EnvelopeLedgerViewport {
    pub fn sanitized(self) -> Self {
        let width = if self.width.is_finite() {
            self.width.clamp(640.0, 4_096.0)
        } else {
            1_280.0
        };
        let height = if self.height.is_finite() {
            self.height.clamp(420.0, 2_160.0)
        } else {
            760.0
        };
        Self { width, height }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeLedgerRowVm {
    pub record_id: u64,
    pub condition_label_zh: String,
    pub load_pct: f32,
    pub equivalence_ratio: f32,
    pub pressure_kpa_rms: f32,
    pub rayleigh_index: f32,
    pub grade_label_zh: String,
    pub severity_rank: u8,
    pub requires_emergency_trip: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombustorEnvelopeLedgerViewState {
    pub campaign_code: String,
    pub standard_label_zh: String,
    pub filter: EnvelopeLedgerFilter,
    pub selected_record_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<EnvelopeLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvelopeLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

pub fn sample_envelope_ledger_state() -> CombustorEnvelopeLedgerViewState {
    CombustorEnvelopeLedgerViewState {
        campaign_code: String::from("一号重型燃机热声试车批次"),
        standard_label_zh: String::from("燃气轮机燃烧动态监测与包线保护规范"),
        filter: EnvelopeLedgerFilter::AllRecords,
        selected_record_id: Some(1004),
        checksum_hex: String::from("7C4E91A2B50F38D6"),
        rows: vec![
            EnvelopeLedgerRowVm {
                record_id: 1001,
                condition_label_zh: String::from("满负荷基准稳态预混工况"),
                load_pct: 98.5,
                equivalence_ratio: 0.620,
                pressure_kpa_rms: 1.85,
                rayleigh_index: -0.24,
                grade_label_zh: String::from("稳态安全"),
                severity_rank: 0,
                requires_emergency_trip: false,
            },
            EnvelopeLedgerRowVm {
                record_id: 1002,
                condition_label_zh: String::from("高负荷贫燃切换过渡工况"),
                load_pct: 87.2,
                equivalence_ratio: 0.565,
                pressure_kpa_rms: 4.10,
                rayleigh_index: 0.34,
                grade_label_zh: String::from("前兆关注"),
                severity_rank: 1,
                requires_emergency_trip: false,
            },
            EnvelopeLedgerRowVm {
                record_id: 1003,
                condition_label_zh: String::from("低氮氧化合物值班燃料偏低工况"),
                load_pct: 79.0,
                equivalence_ratio: 0.515,
                pressure_kpa_rms: 7.45,
                rayleigh_index: 0.62,
                grade_label_zh: String::from("减负荷调优"),
                severity_rank: 2,
                requires_emergency_trip: false,
            },
            EnvelopeLedgerRowVm {
                record_id: 1004,
                condition_label_zh: String::from("一阶纵向嗡鸣极限环越限工况"),
                load_pct: 94.0,
                equivalence_ratio: 0.540,
                pressure_kpa_rms: 11.80,
                rayleigh_index: 0.86,
                grade_label_zh: String::from("紧急跳机"),
                severity_rank: 3,
                requires_emergency_trip: true,
            },
            EnvelopeLedgerRowVm {
                record_id: 1005,
                condition_label_zh: String::from("低频轰鸣热态升负荷巡检工况"),
                load_pct: 64.5,
                equivalence_ratio: 0.590,
                pressure_kpa_rms: 3.40,
                rayleigh_index: 0.21,
                grade_label_zh: String::from("前兆关注"),
                severity_rank: 1,
                requires_emergency_trip: false,
            },
            EnvelopeLedgerRowVm {
                record_id: 1006,
                condition_label_zh: String::from("周向旋转模态燃料分级复核工况"),
                load_pct: 72.8,
                equivalence_ratio: 0.605,
                pressure_kpa_rms: 2.15,
                rayleigh_index: -0.18,
                grade_label_zh: String::from("稳态安全"),
                severity_rank: 0,
                requires_emergency_trip: false,
            },
        ],
    }
}
