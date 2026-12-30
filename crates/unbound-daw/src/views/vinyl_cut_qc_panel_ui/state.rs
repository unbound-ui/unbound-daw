pub const CUT_QC_PANEL_MAX_PRIMITIVES: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct CutQcChecklistRow {
    pub code: String,
    pub label_zh: String,
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VinylCutQcPanelState {
    pub riaa_curve_offsets_db: [f32; 8],
    pub peak_velocity_norm: f32,
    pub peak_acceleration_norm: f32,
    pub sub_bass_correlation: f32,
    pub ready_for_lacquer_cut: bool,
    pub checklist_rows: Vec<CutQcChecklistRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutQcViewError {
    EmptyCanvas,
    PrimitiveBudgetExceeded { used: usize, limit: usize },
}

impl VinylCutQcPanelState {
    #[must_use]
    pub fn default_demo() -> Self {
        Self {
            riaa_curve_offsets_db: [-0.2, -0.1, 0.0, 0.1, 0.0, 0.2, -0.3, -0.4],
            peak_velocity_norm: 0.62,
            peak_acceleration_norm: 0.54,
            sub_bass_correlation: 0.94,
            ready_for_lacquer_cut: true,
            checklist_rows: vec![
                CutQcChecklistRow {
                    code: String::from("QC-01"),
                    label_zh: String::from("RIAA 逆曲线频响偏差在 ±0.5dB 以内"),
                    level: 0,
                },
                CutQcChecklistRow {
                    code: String::from("QC-02"),
                    label_zh: String::from("160Hz 以下低频相位保持高度单声道一致"),
                    level: 0,
                },
                CutQcChecklistRow {
                    code: String::from("QC-03"),
                    label_zh: String::from("峰值刻纹加速度未触发高频过冲保护"),
                    level: 0,
                },
            ],
        }
    }

    #[must_use]
    pub fn sanitize_unit_norm(value: f32) -> f32 {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn sanitize_correlation(value: f32) -> f32 {
        if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn sanitize_offset_db(value: f32) -> f32 {
        if value.is_finite() {
            value.clamp(-3.0, 3.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn has_critical_blocker(&self) -> bool {
        !self.ready_for_lacquer_cut
            || self.checklist_rows.iter().any(|row| row.level >= 2)
            || Self::sanitize_unit_norm(self.peak_velocity_norm) >= 0.92
            || Self::sanitize_unit_norm(self.peak_acceleration_norm) >= 0.92
            || Self::sanitize_correlation(self.sub_bass_correlation) < 0.2
    }

    #[must_use]
    pub fn has_warning(&self) -> bool {
        self.checklist_rows.iter().any(|row| row.level == 1)
            || Self::sanitize_unit_norm(self.peak_velocity_norm) >= 0.75
            || Self::sanitize_unit_norm(self.peak_acceleration_norm) >= 0.75
            || Self::sanitize_correlation(self.sub_bass_correlation) < 0.65
    }
}
