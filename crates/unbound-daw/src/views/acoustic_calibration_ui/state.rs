pub const MAX_ROOM_CONSOLE_PRIMITIVES: usize = 1150;
pub const MAX_HEADER_PRIMITIVES: usize = 110;
pub const MAX_POINTS_LIST_PRIMITIVES: usize = 260;
pub const MAX_PHASE_TABLE_PRIMITIVES: usize = 280;
pub const MAX_RESPONSE_CURVE_PRIMITIVES: usize = 360;
pub const MAX_FOOTER_PRIMITIVES: usize = 140;
pub const MAX_CONSOLE_ROWS: usize = 16;
pub const MAX_CONSOLE_CURVE_POINTS: usize = 128;

pub const MIN_CURVE_DB: f32 = -18.0;
pub const MAX_CURVE_DB: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomConsoleTab {
    MeasurementPoints,
    ListenerPhase,
}

impl RoomConsoleTab {
    pub const ALL: [Self; 2] = [Self::MeasurementPoints, Self::ListenerPhase];
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomCalibrationConsoleRow {
    pub id: String,
    pub label: String,
    pub delay_ms: f64,
    pub phase_deg: f64,
    pub weight: f64,
    pub polarity_inverted: bool,
}

impl RoomCalibrationConsoleRow {
    #[must_use]
    pub fn sanitized_delay_ms(&self) -> f64 {
        if self.delay_ms.is_finite() {
            self.delay_ms.clamp(0.0, 50.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn sanitized_phase_deg(&self) -> f64 {
        if self.phase_deg.is_finite() {
            self.phase_deg.clamp(-180.0, 180.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn sanitized_weight(&self) -> f64 {
        if self.weight.is_finite() {
            self.weight.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomCalibrationConsoleState {
    pub active_tab: RoomConsoleTab,
    pub selected_index: usize,
    pub bypass: bool,
    pub target_name: String,
    pub smoothing_label: String,
    pub rows: Vec<RoomCalibrationConsoleRow>,
    pub curve_points_db: Vec<(f32, f32)>,
}

impl Default for RoomCalibrationConsoleState {
    fn default() -> Self {
        Self::default_demo()
    }
}

impl RoomCalibrationConsoleState {
    #[must_use]
    pub fn default_demo() -> Self {
        Self {
            active_tab: RoomConsoleTab::MeasurementPoints,
            selected_index: 0,
            bypass: false,
            target_name: "近场参考曲线".to_string(),
            smoothing_label: "1/6 倍频程".to_string(),
            rows: vec![
                RoomCalibrationConsoleRow {
                    id: "mp_center".to_string(),
                    label: "中央听音位".to_string(),
                    delay_ms: 0.0,
                    phase_deg: 0.0,
                    weight: 1.0,
                    polarity_inverted: false,
                },
                RoomCalibrationConsoleRow {
                    id: "mp_left".to_string(),
                    label: "左侧主监听".to_string(),
                    delay_ms: 1.24,
                    phase_deg: -6.5,
                    weight: 0.72,
                    polarity_inverted: false,
                },
                RoomCalibrationConsoleRow {
                    id: "mp_right".to_string(),
                    label: "右侧主监听".to_string(),
                    delay_ms: 1.38,
                    phase_deg: 4.2,
                    weight: 0.72,
                    polarity_inverted: false,
                },
                RoomCalibrationConsoleRow {
                    id: "mp_sub".to_string(),
                    label: "低音炮通道".to_string(),
                    delay_ms: 3.85,
                    phase_deg: 178.0,
                    weight: 0.54,
                    polarity_inverted: true,
                },
            ],
            curve_points_db: vec![
                (20.0, -4.5),
                (40.0, -2.0),
                (80.0, 1.5),
                (160.0, -3.2),
                (315.0, -1.0),
                (630.0, 0.8),
                (1250.0, -0.6),
                (2500.0, 0.4),
                (5000.0, -1.1),
                (10000.0, -1.8),
                (20000.0, -2.6),
            ],
        }
    }

    #[must_use]
    pub fn visible_rows(&self) -> &[RoomCalibrationConsoleRow] {
        let len = self.rows.len().min(MAX_CONSOLE_ROWS);
        &self.rows[..len]
    }

    #[must_use]
    pub fn visible_curve_points(&self) -> Vec<(f32, f32)> {
        let cap = self.curve_points_db.len().min(MAX_CONSOLE_CURVE_POINTS);
        self.curve_points_db[..cap]
            .iter()
            .filter_map(|&(freq_hz, db)| {
                if freq_hz.is_finite() && db.is_finite() && freq_hz > 0.0 {
                    Some((
                        freq_hz.clamp(20.0, 20_000.0),
                        db.clamp(MIN_CURVE_DB, MAX_CURVE_DB),
                    ))
                } else {
                    None
                }
            })
            .collect()
    }

    #[must_use]
    pub fn clamped_selected_index(&self) -> Option<usize> {
        let rows = self.visible_rows();
        if rows.is_empty() {
            None
        } else {
            Some(self.selected_index.min(rows.len().saturating_sub(1)))
        }
    }

    #[must_use]
    pub fn selected_row(&self) -> Option<&RoomCalibrationConsoleRow> {
        let idx = self.clamped_selected_index()?;
        self.visible_rows().get(idx)
    }

    #[must_use]
    pub fn max_delay_ms(&self) -> f64 {
        self.visible_rows()
            .iter()
            .map(RoomCalibrationConsoleRow::sanitized_delay_ms)
            .fold(0.0, f64::max)
    }

    #[must_use]
    pub fn total_weight(&self) -> f64 {
        self.visible_rows()
            .iter()
            .map(RoomCalibrationConsoleRow::sanitized_weight)
            .sum()
    }

    pub fn apply_intent(&mut self, intent: &RoomCalibrationIntent) {
        match intent {
            RoomCalibrationIntent::SetTab(tab) => {
                self.active_tab = *tab;
            }
            RoomCalibrationIntent::SelectRow(index) => {
                if !self.rows.is_empty() {
                    let max_idx = self.rows.len().min(MAX_CONSOLE_ROWS).saturating_sub(1);
                    self.selected_index = (*index).min(max_idx);
                }
            }
            RoomCalibrationIntent::ToggleBypass => {
                self.bypass = !self.bypass;
            }
            RoomCalibrationIntent::SetBypass(enabled) => {
                self.bypass = *enabled;
            }
            RoomCalibrationIntent::ToggleSelectedPolarity => {
                if let Some(idx) = self.clamped_selected_index()
                    && let Some(row) = self.rows.get_mut(idx)
                {
                    row.polarity_inverted = !row.polarity_inverted;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomCalibrationIntent {
    SetTab(RoomConsoleTab),
    SelectRow(usize),
    ToggleBypass,
    SetBypass(bool),
    ToggleSelectedPolarity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Draw2dPrimitiveCount {
    pub total: usize,
    pub budget: usize,
}

impl Draw2dPrimitiveCount {
    #[must_use]
    pub const fn new(total: usize) -> Self {
        Self {
            total,
            budget: MAX_ROOM_CONSOLE_PRIMITIVES,
        }
    }

    #[must_use]
    pub const fn within_budget(self) -> bool {
        self.total <= self.budget
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionPrimitiveBreakdown {
    pub header: usize,
    pub table: usize,
    pub curve: usize,
    pub footer: usize,
    pub total: usize,
}
