pub const W4_MAX_DRAW2D_COMMANDS: usize = 1150;
pub const W5_MAX_DRAW2D_COMMANDS: usize = 950;
pub const COMBINED_MAX_DRAW2D_COMMANDS: usize = 2100;
pub const MAX_VISIBLE_LEDGER_ROWS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IcingSeverityVm {
    Clear,
    LightRime,
    ModerateGlaze,
    SevereShutdown,
}

impl IcingSeverityVm {
    pub const fn copy_key(self) -> &'static str {
        match self {
            Self::Clear => "verdict_clear",
            Self::LightRime => "verdict_light_rime",
            Self::ModerateGlaze => "verdict_moderate_glaze",
            Self::SevereShutdown => "verdict_severe_shutdown",
        }
    }

    pub const fn is_alert(self) -> bool {
        !matches!(self, Self::Clear)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErosionStageVm {
    Nominal,
    EarlyPitting,
    ModerateDelamination,
    CriticalRepair,
}

impl ErosionStageVm {
    pub const fn copy_key(self) -> &'static str {
        match self {
            Self::Nominal => "erosion_nominal",
            Self::EarlyPitting => "erosion_early",
            Self::ModerateDelamination => "erosion_moderate",
            Self::CriticalRepair => "erosion_critical",
        }
    }

    pub const fn is_alert(self) -> bool {
        !matches!(self, Self::Nominal)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IcingLedgerFilter {
    All,
    GateLockedOnly,
    IcingAlertOnly,
    ErosionAlertOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindbladeLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl WindbladeLedgerViewport {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerCurveBinVm {
    pub wind_speed_bin_ms: u8,
    pub reference_power_kw: f32,
    pub actual_power_kw: f32,
}

impl PowerCurveBinVm {
    pub fn deficit_ratio(self) -> f32 {
        if !self.reference_power_kw.is_finite()
            || self.reference_power_kw <= 1.0
            || !self.actual_power_kw.is_finite()
        {
            return 0.0;
        }
        ((self.reference_power_kw - self.actual_power_kw) / self.reference_power_kw).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindbladeLedgerRowVm {
    pub entry_id: u64,
    pub timestamp_label: String,
    pub wind_speed_ms: f32,
    pub ambient_temp_c: f32,
    pub power_deficit_pct: f32,
    pub acoustic_icing_index: f32,
    pub acoustic_erosion_index: f32,
    pub icing_severity: IcingSeverityVm,
    pub erosion_stage: ErosionStageVm,
    pub ice_throw_gate_locked: bool,
}

impl WindbladeLedgerRowVm {
    pub fn matches_filter(&self, filter: IcingLedgerFilter) -> bool {
        match filter {
            IcingLedgerFilter::All => true,
            IcingLedgerFilter::GateLockedOnly => self.ice_throw_gate_locked,
            IcingLedgerFilter::IcingAlertOnly => self.icing_severity.is_alert(),
            IcingLedgerFilter::ErosionAlertOnly => self.erosion_stage.is_alert(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindbladeIcingLedgerViewState {
    pub farm_name_zh: String,
    pub turbine_id: String,
    pub filter: IcingLedgerFilter,
    pub selected_entry_id: Option<u64>,
    pub active_gate_locked: bool,
    pub avg_power_deficit_pct: f32,
    pub peak_icing_index: f32,
    pub checksum_hex: String,
    pub checksum_valid: bool,
    pub power_curve_bins: Vec<PowerCurveBinVm>,
    pub rows: Vec<WindbladeLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindbladeLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
    pub gate_locked_visual_active: bool,
}

impl WindbladeIcingLedgerViewState {
    pub fn filtered_rows(&self) -> Vec<&WindbladeLedgerRowVm> {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter))
            .collect()
    }

    pub fn locked_row_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter) && row.ice_throw_gate_locked)
            .count()
    }

    pub fn icing_counts(&self) -> [usize; 4] {
        let mut counts = [0usize; 4];
        for row in &self.rows {
            let idx = match row.icing_severity {
                IcingSeverityVm::Clear => 0,
                IcingSeverityVm::LightRime => 1,
                IcingSeverityVm::ModerateGlaze => 2,
                IcingSeverityVm::SevereShutdown => 3,
            };
            counts[idx] = counts[idx].saturating_add(1);
        }
        counts
    }

    pub fn erosion_counts(&self) -> [usize; 4] {
        let mut counts = [0usize; 4];
        for row in &self.rows {
            let idx = match row.erosion_stage {
                ErosionStageVm::Nominal => 0,
                ErosionStageVm::EarlyPitting => 1,
                ErosionStageVm::ModerateDelamination => 2,
                ErosionStageVm::CriticalRepair => 3,
            };
            counts[idx] = counts[idx].saturating_add(1);
        }
        counts
    }

    pub fn sample_demo_state() -> Self {
        Self {
            farm_name_zh: String::from("张北高寒风电场"),
            turbine_id: String::from("风机一零四号"),
            filter: IcingLedgerFilter::All,
            selected_entry_id: Some(1004),
            active_gate_locked: true,
            avg_power_deficit_pct: 24.6,
            peak_icing_index: 0.86,
            checksum_hex: String::from("0x7a4e91c0b3d258f1"),
            checksum_valid: true,
            power_curve_bins: vec![
                PowerCurveBinVm {
                    wind_speed_bin_ms: 3,
                    reference_power_kw: 120.0,
                    actual_power_kw: 112.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 4,
                    reference_power_kw: 340.0,
                    actual_power_kw: 305.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 5,
                    reference_power_kw: 720.0,
                    actual_power_kw: 610.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 6,
                    reference_power_kw: 1240.0,
                    actual_power_kw: 980.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 7,
                    reference_power_kw: 1880.0,
                    actual_power_kw: 1410.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 8,
                    reference_power_kw: 2620.0,
                    actual_power_kw: 1890.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 9,
                    reference_power_kw: 3410.0,
                    actual_power_kw: 2320.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 10,
                    reference_power_kw: 4180.0,
                    actual_power_kw: 2680.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 11,
                    reference_power_kw: 4760.0,
                    actual_power_kw: 2910.0,
                },
                PowerCurveBinVm {
                    wind_speed_bin_ms: 12,
                    reference_power_kw: 5000.0,
                    actual_power_kw: 2950.0,
                },
            ],
            rows: vec![
                WindbladeLedgerRowVm {
                    entry_id: 1001,
                    timestamp_label: String::from("08:10"),
                    wind_speed_ms: 6.4,
                    ambient_temp_c: 4.2,
                    power_deficit_pct: 2.1,
                    acoustic_icing_index: 0.12,
                    acoustic_erosion_index: 0.18,
                    icing_severity: IcingSeverityVm::Clear,
                    erosion_stage: ErosionStageVm::Nominal,
                    ice_throw_gate_locked: false,
                },
                WindbladeLedgerRowVm {
                    entry_id: 1002,
                    timestamp_label: String::from("09:40"),
                    wind_speed_ms: 8.1,
                    ambient_temp_c: 2.8,
                    power_deficit_pct: 11.4,
                    acoustic_icing_index: 0.41,
                    acoustic_erosion_index: 0.31,
                    icing_severity: IcingSeverityVm::LightRime,
                    erosion_stage: ErosionStageVm::EarlyPitting,
                    ice_throw_gate_locked: false,
                },
                WindbladeLedgerRowVm {
                    entry_id: 1003,
                    timestamp_label: String::from("11:15"),
                    wind_speed_ms: 12.6,
                    ambient_temp_c: 1.4,
                    power_deficit_pct: 23.8,
                    acoustic_icing_index: 0.64,
                    acoustic_erosion_index: 0.56,
                    icing_severity: IcingSeverityVm::ModerateGlaze,
                    erosion_stage: ErosionStageVm::ModerateDelamination,
                    ice_throw_gate_locked: true,
                },
                WindbladeLedgerRowVm {
                    entry_id: 1004,
                    timestamp_label: String::from("12:30"),
                    wind_speed_ms: 13.8,
                    ambient_temp_c: -2.6,
                    power_deficit_pct: 41.2,
                    acoustic_icing_index: 0.86,
                    acoustic_erosion_index: 0.79,
                    icing_severity: IcingSeverityVm::SevereShutdown,
                    erosion_stage: ErosionStageVm::CriticalRepair,
                    ice_throw_gate_locked: true,
                },
                WindbladeLedgerRowVm {
                    entry_id: 1005,
                    timestamp_label: String::from("13:45"),
                    wind_speed_ms: 11.2,
                    ambient_temp_c: 1.9,
                    power_deficit_pct: 19.5,
                    acoustic_icing_index: 0.58,
                    acoustic_erosion_index: 0.48,
                    icing_severity: IcingSeverityVm::ModerateGlaze,
                    erosion_stage: ErosionStageVm::EarlyPitting,
                    ice_throw_gate_locked: false,
                },
                WindbladeLedgerRowVm {
                    entry_id: 1006,
                    timestamp_label: String::from("14:20"),
                    wind_speed_ms: 9.7,
                    ambient_temp_c: -1.1,
                    power_deficit_pct: 37.9,
                    acoustic_icing_index: 0.81,
                    acoustic_erosion_index: 0.62,
                    icing_severity: IcingSeverityVm::SevereShutdown,
                    erosion_stage: ErosionStageVm::ModerateDelamination,
                    ice_throw_gate_locked: true,
                },
            ],
        }
    }
}
