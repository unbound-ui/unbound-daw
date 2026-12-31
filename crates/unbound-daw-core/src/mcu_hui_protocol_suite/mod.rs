pub mod encode;
pub mod heartbeat;
pub mod types;

pub use encode::{
    decode_mcu_pitch_bend_fader, encode_hui_fader_message, encode_mcu_scribble_sysex,
    encode_timecode_digits, encode_vpot_led_byte, format_scribble_cell_ascii,
};
pub use heartbeat::step_heartbeat;
pub use types::{
    BankDisplaySnapshot, ConnectionHeartbeatState, MCU_HUI_PROTOCOL_SCHEMA_VERSION,
    MCU_SCRIBBLE_CELL_WIDTH, MCU_SCRIBBLE_STRIP_COLS, McuHuiError, STRIPS_PER_BANK,
    SevenSegmentTimecode, StripDisplayCell, SurfaceFramePacket, SurfaceProtocolKind,
    TransportLedFrame, VPotLedMode, VPotRingState,
};

#[cfg(test)]
mod tests;
