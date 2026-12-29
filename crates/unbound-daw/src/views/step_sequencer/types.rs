pub const MAX_STEP_COUNT: usize = 64;
pub const MIN_STEP_COUNT: u8 = 1;
pub const MAX_STEP_COUNT_U8: u8 = 64;
pub const STEP_PAGE_SIZE: usize = 16;
pub const BEAT_GROUP_SIZE: usize = 4;

pub const DEFAULT_STEP_VELOCITY: u8 = 100;
pub const MIN_STEP_VELOCITY: u8 = 1;
pub const MAX_STEP_VELOCITY: u8 = 127;

pub const DEFAULT_STEP_PROBABILITY: f32 = 1.0;
pub const MIN_STEP_PROBABILITY: f32 = 0.0;
pub const MAX_STEP_PROBABILITY: f32 = 1.0;

pub const DEFAULT_MICRO_TIMING_TICKS: i16 = 0;
pub const MIN_MICRO_TIMING_TICKS: i16 = -120;
pub const MAX_MICRO_TIMING_TICKS: i16 = 120;

pub const DEFAULT_RATCHET_COUNT: u8 = 1;
pub const MIN_RATCHET_COUNT: u8 = 1;
pub const MAX_RATCHET_COUNT: u8 = 8;

pub const DEFAULT_PITCH_OFFSET: i8 = 0;
pub const MIN_PITCH_OFFSET: i8 = -24;
pub const MAX_PITCH_OFFSET: i8 = 24;

pub const STEP_SEQ_COMPACT_WIDTH_PX: f32 = 760.0;

const fn step_seq_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_STEP_SEQ_ROOT: u64 = step_seq_key("daw_step_seq_root");
pub const KEY_STEP_SEQ_TOOLBAR: u64 = step_seq_key("daw_step_seq_toolbar");
pub const KEY_STEP_SEQ_QUICK_FILL_BAR: u64 = step_seq_key("daw_step_seq_quick_fill_bar");
pub const KEY_STEP_SEQ_EUCLIDEAN_PANEL: u64 = step_seq_key("daw_step_seq_euclidean_panel");
pub const KEY_STEP_SEQ_LANES_LIST: u64 = step_seq_key("daw_step_seq_lanes_list");
pub const KEY_STEP_SEQ_GRID_CANVAS: u64 = step_seq_key("daw_step_seq_grid_canvas");
pub const KEY_STEP_SEQ_SUBLANE_PANEL: u64 = step_seq_key("daw_step_seq_sublane_panel");
pub const KEY_STEP_SEQ_SUBLANE_CANVAS: u64 = step_seq_key("daw_step_seq_sublane_canvas");
pub const KEY_STEP_SEQ_STATUS_ROW: u64 = step_seq_key("daw_step_seq_status_row");

pub const KEY_STEP_SEQ_RES_16_BTN: u64 = step_seq_key("daw_step_seq_res_16_btn");
pub const KEY_STEP_SEQ_RES_32_BTN: u64 = step_seq_key("daw_step_seq_res_32_btn");
pub const KEY_STEP_SEQ_RES_64_BTN: u64 = step_seq_key("daw_step_seq_res_64_btn");

pub const KEY_STEP_SEQ_SUBLANE_TOGGLE_BTN: u64 = step_seq_key("daw_step_seq_sublane_toggle_btn");
pub const KEY_STEP_SEQ_EUCLIDEAN_TOGGLE_BTN: u64 =
    step_seq_key("daw_step_seq_euclidean_toggle_btn");
pub const KEY_STEP_SEQ_CONVERT_MIDI_BTN: u64 = step_seq_key("daw_step_seq_convert_midi_btn");

pub const KEY_STEP_SEQ_FILL_EVERY2_BTN: u64 = step_seq_key("daw_step_seq_fill_every2_btn");
pub const KEY_STEP_SEQ_FILL_FOUR_FLOOR_BTN: u64 = step_seq_key("daw_step_seq_fill_four_floor_btn");
pub const KEY_STEP_SEQ_FILL_BACKBEAT_BTN: u64 = step_seq_key("daw_step_seq_fill_backbeat_btn");
pub const KEY_STEP_SEQ_FILL_CLEAR_BTN: u64 = step_seq_key("daw_step_seq_fill_clear_btn");
pub const KEY_STEP_SEQ_FILL_INVERT_BTN: u64 = step_seq_key("daw_step_seq_fill_invert_btn");
pub const KEY_STEP_SEQ_SHIFT_LEFT_BTN: u64 = step_seq_key("daw_step_seq_shift_left_btn");
pub const KEY_STEP_SEQ_SHIFT_RIGHT_BTN: u64 = step_seq_key("daw_step_seq_shift_right_btn");

pub const KEY_STEP_SEQ_EUC_STEPS_DEC_BTN: u64 = step_seq_key("daw_step_seq_euc_steps_dec_btn");
pub const KEY_STEP_SEQ_EUC_STEPS_INC_BTN: u64 = step_seq_key("daw_step_seq_euc_steps_inc_btn");
pub const KEY_STEP_SEQ_EUC_PULSES_DEC_BTN: u64 = step_seq_key("daw_step_seq_euc_pulses_dec_btn");
pub const KEY_STEP_SEQ_EUC_PULSES_INC_BTN: u64 = step_seq_key("daw_step_seq_euc_pulses_inc_btn");
pub const KEY_STEP_SEQ_EUC_ROT_DEC_BTN: u64 = step_seq_key("daw_step_seq_euc_rot_dec_btn");
pub const KEY_STEP_SEQ_EUC_ROT_INC_BTN: u64 = step_seq_key("daw_step_seq_euc_rot_inc_btn");
pub const KEY_STEP_SEQ_EUC_APPLY_BTN: u64 = step_seq_key("daw_step_seq_euc_apply_btn");

pub const KEY_STEP_SEQ_SUBLANE_VEL_BTN: u64 = step_seq_key("daw_step_seq_sublane_vel_btn");
pub const KEY_STEP_SEQ_SUBLANE_PROB_BTN: u64 = step_seq_key("daw_step_seq_sublane_prob_btn");
pub const KEY_STEP_SEQ_SUBLANE_MICRO_BTN: u64 = step_seq_key("daw_step_seq_sublane_micro_btn");
pub const KEY_STEP_SEQ_SUBLANE_RATCHET_BTN: u64 = step_seq_key("daw_step_seq_sublane_ratchet_btn");
pub const KEY_STEP_SEQ_SUBLANE_PITCH_BTN: u64 = step_seq_key("daw_step_seq_sublane_pitch_btn");
pub const KEY_STEP_SEQ_SUBLANE_RESET_BTN: u64 = step_seq_key("daw_step_seq_sublane_reset_btn");

pub const fn step_seq_page_key(page: usize) -> u64 {
    step_seq_key("daw_step_seq_page_btn")
        ^ ((page as u64).wrapping_add(1).wrapping_mul(0x9E37_79B9))
}

pub const fn step_seq_lane_row_key(lane_index: usize) -> u64 {
    step_seq_key("daw_step_seq_lane_row")
        ^ ((lane_index as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9E37_79B9))
}

pub const fn step_seq_lane_select_key(lane_index: usize) -> u64 {
    step_seq_key("daw_step_seq_lane_select")
        ^ ((lane_index as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9E37_79B9))
}

pub const fn step_seq_lane_mute_key(lane_index: usize) -> u64 {
    step_seq_key("daw_step_seq_lane_mute")
        ^ ((lane_index as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9E37_79B9))
}

pub const fn step_seq_lane_solo_key(lane_index: usize) -> u64 {
    step_seq_key("daw_step_seq_lane_solo")
        ^ ((lane_index as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9E37_79B9))
}

pub const fn step_seq_lane_len_dec_key(lane_index: usize) -> u64 {
    step_seq_key("daw_step_seq_lane_len_dec")
        ^ ((lane_index as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9E37_79B9))
}

pub const fn step_seq_lane_len_inc_key(lane_index: usize) -> u64 {
    step_seq_key("daw_step_seq_lane_len_inc")
        ^ ((lane_index as u64)
            .wrapping_add(1)
            .wrapping_mul(0x9E37_79B9))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StepSequencerResolution {
    #[default]
    Steps16,
    Steps32,
    Steps64,
}

impl StepSequencerResolution {
    pub const fn step_count(self) -> usize {
        match self {
            Self::Steps16 => 16,
            Self::Steps32 => 32,
            Self::Steps64 => 64,
        }
    }

    pub const fn page_count(self) -> usize {
        match self {
            Self::Steps16 => 1,
            Self::Steps32 => 2,
            Self::Steps64 => 4,
        }
    }

    pub const fn all() -> [Self; 3] {
        [Self::Steps16, Self::Steps32, Self::Steps64]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StepSublaneKind {
    #[default]
    Velocity,
    Probability,
    MicroTiming,
    Ratchet,
    PitchOffset,
}

impl StepSublaneKind {
    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::MicroTiming | Self::PitchOffset)
    }

    pub const fn all() -> [Self; 5] {
        [
            Self::Velocity,
            Self::Probability,
            Self::MicroTiming,
            Self::Ratchet,
            Self::PitchOffset,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickFillPreset {
    Every2Steps,
    FourOnFloor,
    BackbeatSnare,
    Clear,
    Invert,
    ShiftLeft,
    ShiftRight,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepCellView {
    pub active: bool,
    pub velocity: u8,
    pub probability: f32,
    pub micro_timing_ticks: i16,
    pub ratchet_count: u8,
    pub pitch_offset: i8,
}

impl StepCellView {
    pub const fn inactive() -> Self {
        Self {
            active: false,
            velocity: DEFAULT_STEP_VELOCITY,
            probability: DEFAULT_STEP_PROBABILITY,
            micro_timing_ticks: DEFAULT_MICRO_TIMING_TICKS,
            ratchet_count: DEFAULT_RATCHET_COUNT,
            pitch_offset: DEFAULT_PITCH_OFFSET,
        }
    }

    pub const fn active_default() -> Self {
        Self {
            active: true,
            velocity: DEFAULT_STEP_VELOCITY,
            probability: DEFAULT_STEP_PROBABILITY,
            micro_timing_ticks: DEFAULT_MICRO_TIMING_TICKS,
            ratchet_count: DEFAULT_RATCHET_COUNT,
            pitch_offset: DEFAULT_PITCH_OFFSET,
        }
    }

    pub fn reset_sublane_param(&mut self, sublane: StepSublaneKind) {
        match sublane {
            StepSublaneKind::Velocity => self.velocity = DEFAULT_STEP_VELOCITY,
            StepSublaneKind::Probability => self.probability = DEFAULT_STEP_PROBABILITY,
            StepSublaneKind::MicroTiming => self.micro_timing_ticks = DEFAULT_MICRO_TIMING_TICKS,
            StepSublaneKind::Ratchet => self.ratchet_count = DEFAULT_RATCHET_COUNT,
            StepSublaneKind::PitchOffset => self.pitch_offset = DEFAULT_PITCH_OFFSET,
        }
    }
}

impl Default for StepCellView {
    fn default() -> Self {
        Self::inactive()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepLaneView {
    pub lane_id: u64,
    pub name: String,
    pub target_pitch: u8,
    pub step_count: u8,
    pub mute: bool,
    pub solo: bool,
    pub steps: [StepCellView; MAX_STEP_COUNT],
}

impl StepLaneView {
    pub fn new(lane_id: u64, name: impl Into<String>, target_pitch: u8, step_count: u8) -> Self {
        Self {
            lane_id,
            name: name.into(),
            target_pitch: target_pitch.min(127),
            step_count: step_count.clamp(MIN_STEP_COUNT, MAX_STEP_COUNT_U8),
            mute: false,
            solo: false,
            steps: [StepCellView::inactive(); MAX_STEP_COUNT],
        }
    }

    pub const fn step_at(&self, step_index: usize) -> Option<&StepCellView> {
        let limit = self.step_count as usize;
        if step_index < limit && step_index < MAX_STEP_COUNT {
            Some(&self.steps[step_index])
        } else {
            None
        }
    }

    pub fn active_step_count(&self) -> usize {
        let limit = (self.step_count as usize).min(MAX_STEP_COUNT);
        self.steps[..limit].iter().filter(|c| c.active).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepSelection {
    pub lane_index: usize,
    pub step_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EuclideanGeneratorState {
    pub expanded: bool,
    pub steps: usize,
    pub pulses: usize,
    pub rotation: usize,
    pub preview_active: bool,
    pub preview_len: usize,
    pub preview_buffer: [bool; MAX_STEP_COUNT],
}

impl Default for EuclideanGeneratorState {
    fn default() -> Self {
        Self {
            expanded: false,
            steps: 16,
            pulses: 5,
            rotation: 0,
            preview_active: false,
            preview_len: 16,
            preview_buffer: [false; MAX_STEP_COUNT],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepSequencerUiAction {
    ToggleStep {
        lane_index: usize,
        step_index: usize,
    },
    SetStepParam {
        lane_index: usize,
        step_index: usize,
        sublane: StepSublaneKind,
        normalized_value: f32,
    },
    ResetStepParam {
        lane_index: usize,
        step_index: usize,
        sublane: StepSublaneKind,
    },
    SetLaneStepCount {
        lane_index: usize,
        step_count: u8,
    },
    AdjustLaneStepCount {
        lane_index: usize,
        delta: i8,
    },
    ToggleLaneMute {
        lane_index: usize,
    },
    ToggleLaneSolo {
        lane_index: usize,
    },
    SelectLane {
        lane_index: usize,
    },
    SelectStep {
        lane_index: usize,
        step_index: usize,
    },
    SetResolution(StepSequencerResolution),
    SetPage(usize),
    ToggleSublanePanel,
    SelectSublane(StepSublaneKind),
    ApplyQuickFill {
        lane_index: usize,
        preset: QuickFillPreset,
    },
    ToggleEuclideanPanel,
    SetEuclideanParams {
        steps: usize,
        pulses: usize,
        rotation: usize,
    },
    AdjustEuclideanSteps(i8),
    AdjustEuclideanPulses(i8),
    AdjustEuclideanRotation(i8),
    ApplyEuclideanToLane {
        lane_index: usize,
    },
    ConvertToMidiClip,
    SetPlayheadStep(Option<usize>),
}
