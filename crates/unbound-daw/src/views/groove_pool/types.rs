use unbound_daw_core::groove_pool::GrooveId;

use crate::views::groove_pool::copy::{
    COPY_TAB_AUDIO_SLICING, COPY_TAB_GROOVE_POOL, COPY_TAB_MIDI_FX, COPY_TAB_STEP_SEQ,
};

pub const fn groove_key(name: &str) -> u64 {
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

pub const fn groove_indexed_key(base: &str, idx: u64) -> u64 {
    groove_key(base) ^ idx.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub const KEY_BOTTOM_DRAWER_STEP_SEQ_BTN: u64 = groove_key("daw_drawer_m6_step_seq_btn");
pub const KEY_BOTTOM_DRAWER_MIDI_FX_BTN: u64 = groove_key("daw_drawer_m6_midi_fx_btn");
pub const KEY_BOTTOM_DRAWER_GROOVE_POOL_BTN: u64 = groove_key("daw_drawer_m6_groove_pool_btn");
pub const KEY_BOTTOM_DRAWER_AUDIO_SLICING_BTN: u64 = groove_key("daw_drawer_m6_audio_slicing_btn");
pub const KEY_WORKSPACE_VIEW_MODE_TOGGLE_BTN: u64 = groove_key("daw_m6_view_mode_toggle_btn");

pub const KEY_GROOVE_POOL_ROOT: u64 = groove_key("daw_groove_pool_root");
pub const KEY_GROOVE_POOL_CANVAS: u64 = groove_key("daw_groove_pool_canvas");
pub const KEY_GROOVE_POOL_BIND_BTN: u64 = groove_key("daw_groove_pool_bind_btn");
pub const KEY_GROOVE_POOL_UNBIND_BTN: u64 = groove_key("daw_groove_pool_unbind_btn");
pub const KEY_GROOVE_POOL_COMMIT_BTN: u64 = groove_key("daw_groove_pool_commit_btn");
pub const KEY_GROOVE_POOL_TIMING_DEC_BTN: u64 = groove_key("daw_groove_pool_timing_dec_btn");
pub const KEY_GROOVE_POOL_TIMING_INC_BTN: u64 = groove_key("daw_groove_pool_timing_inc_btn");
pub const KEY_GROOVE_POOL_VEL_DEC_BTN: u64 = groove_key("daw_groove_pool_vel_dec_btn");
pub const KEY_GROOVE_POOL_VEL_INC_BTN: u64 = groove_key("daw_groove_pool_vel_inc_btn");
pub const KEY_GROOVE_POOL_DUR_DEC_BTN: u64 = groove_key("daw_groove_pool_dur_dec_btn");
pub const KEY_GROOVE_POOL_DUR_INC_BTN: u64 = groove_key("daw_groove_pool_dur_inc_btn");
pub const KEY_GROOVE_POOL_HUMANIZE_BTN: u64 = groove_key("daw_groove_pool_humanize_btn");

pub const KEY_AUDIO_SLICING_ROOT: u64 = groove_key("daw_audio_slicing_root");
pub const KEY_AUDIO_SLICING_CANVAS: u64 = groove_key("daw_audio_slicing_canvas");
pub const KEY_AUDIO_SLICING_MODE_BTN: u64 = groove_key("daw_audio_slicing_mode_btn");
pub const KEY_AUDIO_SLICING_SENS_DEC_BTN: u64 = groove_key("daw_audio_slicing_sens_dec_btn");
pub const KEY_AUDIO_SLICING_SENS_INC_BTN: u64 = groove_key("daw_audio_slicing_sens_inc_btn");
pub const KEY_AUDIO_SLICING_DIV_DEC_BTN: u64 = groove_key("daw_audio_slicing_div_dec_btn");
pub const KEY_AUDIO_SLICING_DIV_INC_BTN: u64 = groove_key("daw_audio_slicing_div_inc_btn");
pub const KEY_AUDIO_SLICING_ZERO_CROSS_BTN: u64 = groove_key("daw_audio_slicing_zero_cross_btn");
pub const KEY_AUDIO_SLICING_AUTO_BTN: u64 = groove_key("daw_audio_slicing_auto_btn");
pub const KEY_AUDIO_SLICING_CLEAR_BTN: u64 = groove_key("daw_audio_slicing_clear_btn");
pub const KEY_AUDIO_SLICING_TO_DRUM_PAD_BTN: u64 = groove_key("daw_audio_slicing_to_drum_pad_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum M6DrawerTab {
    StepSequencer,
    MidiFxRack,
    GroovePool,
    AudioSlicing,
}

impl M6DrawerTab {
    pub const ALL: [Self; 4] = [
        Self::StepSequencer,
        Self::MidiFxRack,
        Self::GroovePool,
        Self::AudioSlicing,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::StepSequencer => COPY_TAB_STEP_SEQ,
            Self::MidiFxRack => COPY_TAB_MIDI_FX,
            Self::GroovePool => COPY_TAB_GROOVE_POOL,
            Self::AudioSlicing => COPY_TAB_AUDIO_SLICING,
        }
    }

    pub const fn accessible_name(self) -> &'static str {
        match self {
            Self::StepSequencer => "打开步进音序器面板",
            Self::MidiFxRack => "打开 MIDI 效果链面板",
            Self::GroovePool => "打开律动池面板",
            Self::AudioSlicing => "打开切片编辑面板",
        }
    }

    pub const fn button_key(self) -> u64 {
        match self {
            Self::StepSequencer => KEY_BOTTOM_DRAWER_STEP_SEQ_BTN,
            Self::MidiFxRack => KEY_BOTTOM_DRAWER_MIDI_FX_BTN,
            Self::GroovePool => KEY_BOTTOM_DRAWER_GROOVE_POOL_BTN,
            Self::AudioSlicing => KEY_BOTTOM_DRAWER_AUDIO_SLICING_BTN,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GroovePoolAction {
    SelectTemplate(GrooveId),
    BindToSelectedClip(GrooveId),
    UnbindSelectedClip,
    StepTimingAmount(f64),
    StepVelocityAmount(f64),
    StepDurationAmount(f64),
    ToggleHumanize,
    CommitToSelectedClip,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioSlicingAction {
    CycleMode,
    StepSensitivity(f64),
    StepEqualDivisions(i32),
    ToggleZeroCrossingSnap,
    AutoSliceSelectedClip,
    ClearSelectedClipSlices,
    SliceToDrumPad,
}
