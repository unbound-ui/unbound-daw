use unbound_ui::widgets::Draw2dCommand;

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET: usize = 950;
pub const MAX_VISIBLE_LEARN_ROWS: usize = 16;

const BASE_CHROME_PRIMITIVES: usize = 52;
const EMPTY_STATE_PRIMITIVES: usize = 4;
const PRIMITIVES_PER_LEARN_ROW: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatBadgeStatus {
    Connected,
    Reconnecting,
    TimedOut,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JogWheelViewState {
    pub wheel_angle_millideg: i32,
    pub shuttle_ring_permille: i16,
    pub speed_ratio_permille: i32,
    pub timecode_text: [u8; 11],
    pub heartbeat: HeartbeatBadgeStatus,
    pub rtt_ms: u32,
}

impl Default for JogWheelViewState {
    fn default() -> Self {
        Self {
            wheel_angle_millideg: 0,
            shuttle_ring_permille: 0,
            speed_ratio_permille: 0,
            timecode_text: *b"00:00:00:00",
            heartbeat: HeartbeatBadgeStatus::Disconnected,
            rtt_ms: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnSlotRow {
    pub slot_index: u16,
    pub target_label_zh: String,
    pub binding_summary: String,
    pub curve_label_zh: &'static str,
    pub takeover_label_zh: &'static str,
    pub has_conflict: bool,
    pub armed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JogShuttleLearnPanelState {
    pub jog: JogWheelViewState,
    pub active_bank_label_zh: String,
    pub rows: Vec<LearnSlotRow>,
    pub learning_active: bool,
}

impl Default for JogShuttleLearnPanelState {
    fn default() -> Self {
        Self {
            jog: JogWheelViewState::default(),
            active_bank_label_zh: "默认分组".to_string(),
            rows: Vec::new(),
            learning_active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JogLearnDrawBudget {
    pub max_primitives: usize,
    pub estimated_primitives: usize,
}

impl JogLearnDrawBudget {
    pub fn is_within_budget(&self) -> bool {
        self.estimated_primitives <= self.max_primitives
    }
}

pub fn estimate_jog_learn_primitives(state: &JogShuttleLearnPanelState) -> JogLearnDrawBudget {
    let visible_rows = state.rows.len().min(MAX_VISIBLE_LEARN_ROWS);
    let body_primitives = if visible_rows == 0 {
        EMPTY_STATE_PRIMITIVES
    } else {
        visible_rows * PRIMITIVES_PER_LEARN_ROW
    };
    let estimated = (BASE_CHROME_PRIMITIVES + body_primitives).min(JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET);
    JogLearnDrawBudget {
        max_primitives: JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET,
        estimated_primitives: estimated,
    }
}

pub fn count_row_conflicts(rows: &[LearnSlotRow]) -> usize {
    rows.iter().filter(|row| row.has_conflict).count()
}
