use unbound_daw_core::midi_fx::{MidiFxKind, MidiFxSlotId};
use unbound_ui::math::Vec2;

pub const fn midi_fx_key(name: &str) -> u64 {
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

pub const fn indexed_key(base: &str, idx: u64) -> u64 {
    midi_fx_key(base) ^ idx.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub const KEY_MIDI_FX_ROOT: u64 = midi_fx_key("daw_midi_fx_root");
pub const KEY_MIDI_FX_HEADER: u64 = midi_fx_key("daw_midi_fx_header");
pub const KEY_MIDI_FX_GLOBAL_BYPASS_BTN: u64 = midi_fx_key("daw_midi_fx_global_bypass_btn");
pub const KEY_MIDI_FX_PRINT_BTN: u64 = midi_fx_key("daw_midi_fx_print_btn");
pub const KEY_MIDI_FX_CLEAR_BTN: u64 = midi_fx_key("daw_midi_fx_clear_btn");
pub const KEY_MIDI_FX_ADD_ARP_BTN: u64 = midi_fx_key("daw_midi_fx_add_arp_btn");
pub const KEY_MIDI_FX_ADD_CHORD_BTN: u64 = midi_fx_key("daw_midi_fx_add_chord_btn");
pub const KEY_MIDI_FX_ADD_SCALE_BTN: u64 = midi_fx_key("daw_midi_fx_add_scale_btn");
pub const KEY_MIDI_FX_ADD_REPEAT_BTN: u64 = midi_fx_key("daw_midi_fx_add_repeat_btn");
pub const KEY_MIDI_FX_ADD_VELOCITY_BTN: u64 = midi_fx_key("daw_midi_fx_add_velocity_btn");
pub const KEY_MIDI_FX_SIGNAL_CANVAS: u64 = midi_fx_key("daw_midi_fx_signal_canvas");
pub const KEY_MIDI_FX_CHAIN_LIST: u64 = midi_fx_key("daw_midi_fx_chain_list");
pub const KEY_MIDI_FX_STATUS_BAR: u64 = midi_fx_key("daw_midi_fx_status_bar");

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MidiFxRackAction {
    ToggleRackBypass,
    PrintToMidiClip,
    ClearRack,
    AddEffect(MidiFxKind),
    RemoveSlot(MidiFxSlotId),
    MoveSlotUp(MidiFxSlotId),
    MoveSlotDown(MidiFxSlotId),
    ToggleSlotBypass(MidiFxSlotId),
    ToggleSlotCollapsed(MidiFxSlotId),
    SelectSlot(MidiFxSlotId),
    CycleArpMode(MidiFxSlotId),
    StepArpOctaves { slot_id: MidiFxSlotId, delta: i8 },
    CycleArpRate(MidiFxSlotId),
    StepArpGate { slot_id: MidiFxSlotId, delta: f64 },
    ToggleArpHold(MidiFxSlotId),
    StepArpSwing { slot_id: MidiFxSlotId, delta: f64 },
    CycleChordPreset(MidiFxSlotId),
    StepChordInversion { slot_id: MidiFxSlotId, delta: i8 },
    StepChordStrum { slot_id: MidiFxSlotId, delta: i32 },
    CycleChordStrumDir(MidiFxSlotId),
    StepChordDecay { slot_id: MidiFxSlotId, delta: f64 },
    CycleScaleRoot(MidiFxSlotId),
    CycleScaleType(MidiFxSlotId),
    CycleScaleSnapMode(MidiFxSlotId),
    CycleRepeatRate(MidiFxSlotId),
    ToggleRepeatTriplet(MidiFxSlotId),
    StepRepeatGate { slot_id: MidiFxSlotId, delta: f64 },
    StepRepeatSlope { slot_id: MidiFxSlotId, delta: f64 },
    StepRepeatMax { slot_id: MidiFxSlotId, delta: i8 },
    CycleVelocityMode(MidiFxSlotId),
    StepVelocityCurve { slot_id: MidiFxSlotId, delta: f64 },
    StepVelocityFixed { slot_id: MidiFxSlotId, delta: i8 },
    StepVelocityOutMin { slot_id: MidiFxSlotId, delta: i8 },
    StepVelocityOutMax { slot_id: MidiFxSlotId, delta: i8 },
    StepVelocityRandom { slot_id: MidiFxSlotId, delta: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiFxRackViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub signal_canvas_size: Vec2,
}

impl MidiFxRackViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(480.0);
        let h = height_logical.max(360.0);
        let compact = w < 960.0 || h < 640.0;
        let canvas_w = (w - 32.0).clamp(320.0, 1200.0);
        let canvas_h = if compact { 44.0 } else { 54.0 };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            signal_canvas_size: Vec2::new(canvas_w, canvas_h),
        }
    }
}
