use unbound_daw_audio::hardware_prefs::{HardwareBufferFrames, HardwareSampleRate};
use unbound_ui::math::Vec2;

pub const fn hw_prefs_key(name: &str) -> u64 {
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

pub const fn indexed_hw_prefs_key(base: u64, idx: usize) -> u64 {
    base ^ ((idx as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_HW_PREFS_ROOT: u64 = hw_prefs_key("daw_hw_prefs_root");
pub const KEY_HW_PREFS_SCROLL: u64 = hw_prefs_key("daw_hw_prefs_scroll");
pub const KEY_HW_PREFS_HEADER: u64 = hw_prefs_key("daw_hw_prefs_header");
pub const KEY_HW_PREFS_REFRESH_BTN: u64 = hw_prefs_key("daw_hw_prefs_refresh_btn");
pub const KEY_HW_PREFS_SAVE_BTN: u64 = hw_prefs_key("daw_hw_prefs_save_btn");
pub const KEY_HW_PREFS_RESET_BTN: u64 = hw_prefs_key("daw_hw_prefs_reset_btn");
pub const KEY_HW_PREFS_ROLLBACK_BANNER: u64 = hw_prefs_key("daw_hw_prefs_rollback_banner");
pub const KEY_HW_PREFS_AUDIO_CARD: u64 = hw_prefs_key("daw_hw_prefs_audio_card");
pub const KEY_HW_PREFS_OUTPUT_ROW_BASE: u64 = hw_prefs_key("daw_hw_prefs_output_row");
pub const KEY_HW_PREFS_INPUT_ROW_BASE: u64 = hw_prefs_key("daw_hw_prefs_input_row");
pub const KEY_HW_PREFS_INPUT_NONE_BTN: u64 = hw_prefs_key("daw_hw_prefs_input_none_btn");
pub const KEY_HW_PREFS_RATE_BTN_BASE: u64 = hw_prefs_key("daw_hw_prefs_rate_btn");
pub const KEY_HW_PREFS_BUFFER_BTN_BASE: u64 = hw_prefs_key("daw_hw_prefs_buffer_btn");
pub const KEY_HW_PREFS_LATENCY_CANVAS: u64 = hw_prefs_key("daw_hw_prefs_latency_canvas");
pub const KEY_HW_PREFS_MIDI_CARD: u64 = hw_prefs_key("daw_hw_prefs_midi_card");
pub const KEY_HW_PREFS_MIDI_TOGGLE_BASE: u64 = hw_prefs_key("daw_hw_prefs_midi_toggle");
pub const KEY_HW_PREFS_TONE_CARD: u64 = hw_prefs_key("daw_hw_prefs_tone_card");
pub const KEY_HW_PREFS_TONE_TRIGGER_BTN: u64 = hw_prefs_key("daw_hw_prefs_tone_trigger_btn");
pub const KEY_HW_PREFS_TONE_METER_CANVAS: u64 = hw_prefs_key("daw_hw_prefs_tone_meter_canvas");
pub const KEY_HW_PREFS_STATUS_LINE: u64 = hw_prefs_key("daw_hw_prefs_status_line");
pub const KEY_HW_PREFS_A11Y_BAR: u64 = hw_prefs_key("daw_hw_prefs_a11y_bar");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwarePrefsNavKey {
    Tab,
    ShiftTab,
    Enter,
    Space,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HardwarePrefsViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub narrow: bool,
    pub latency_bar_size: Vec2,
    pub tone_meter_size: Vec2,
}

impl HardwarePrefsViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(640.0);
        let h = height_logical.max(480.0);
        let narrow = w <= 1_080.0;
        let bar_w = (w - if narrow { 48.0 } else { 72.0 }).clamp(220.0, 960.0);
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            narrow,
            latency_bar_size: Vec2::new(bar_w, if narrow { 18.0 } else { 22.0 }),
            tone_meter_size: Vec2::new(bar_w, if narrow { 16.0 } else { 20.0 }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HardwarePrefsViewAction {
    RefreshDevices,
    SelectOutputDevice(String),
    SelectInputDevice(Option<String>),
    SelectSampleRate(HardwareSampleRate),
    SelectBufferFrames(HardwareBufferFrames),
    ToggleMidiPort(String),
    TriggerCalibrationTone,
    SavePreferences,
    ResetPreferences,
    FocusWidget(u64),
    NavigateFocus(HardwarePrefsNavKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwarePrefsViewEvent {
    RefreshDevicesRequested,
    OutputDeviceSelected(String),
    InputDeviceSelected(Option<String>),
    SampleRateSelected(u32),
    BufferFramesSelected(u32),
    MidiPortToggled { port_id: String, enabled: bool },
    CalibrationToneTriggered,
    SaveRequested,
    ResetRequested,
}
