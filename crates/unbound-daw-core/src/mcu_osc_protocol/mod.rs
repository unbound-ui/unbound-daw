pub mod error;
pub mod mcu;
pub mod osc;
pub mod osc_pattern;

#[cfg(test)]
mod tests;

pub use error::{McuProtocolError, OscPatternError, OscProtocolError};
pub use mcu::{
    MCU_CHANNEL_COUNT, MCU_FADER_MAX_14BIT, MCU_LCD_CHANNEL_WIDTH, MCU_LCD_COLUMNS, MCU_LCD_ROWS,
    MCU_LCD_TOTAL_CELLS, MCU_MASTER_CHANNEL_INDEX, MCU_SYSEX_END, MCU_SYSEX_LCD_HEADER,
    MCU_TIMECODE_DIGITS, MCU_VPOT_LED_MAX_POSITION, MCU_VPOT_MAX_DELTA, McuButton, McuButtonEvent,
    McuChannelButtonKind, McuFaderMessage, McuFaderTarget, McuLcdDisplay, McuLcdWrite,
    McuLedMessage, McuLedState, McuMessage, McuTimecodeCell, McuTimecodeDigit, McuTimecodeDisplay,
    McuTransportButton, McuVPotDelta, McuVPotLedMode, McuVPotLedRing, decode_mcu_message,
    decode_mcu_stream, encode_mcu_message, fader_14bit_to_normalized_f32,
    fader_14bit_to_normalized_f64, normalized_f32_to_fader_14bit, normalized_f64_to_fader_14bit,
    sanitize_lcd_ascii,
};
pub use osc::{
    DEFAULT_MAX_OSC_BUNDLE_DEPTH, DEFAULT_MAX_OSC_BUNDLE_ELEMENTS, DEFAULT_MAX_OSC_PACKET_BYTES,
    HARD_MAX_OSC_BUNDLE_DEPTH, OSC_BUNDLE_HEADER, OscArg, OscBundle, OscCodecConfig, OscMessage,
    OscPacket, OscTimetag, decode_osc_packet, decode_osc_packet_with_config, encode_osc_packet,
    encode_osc_packet_with_config,
};
pub use osc_pattern::{
    MAX_OSC_BRACE_NESTING, MAX_OSC_NFA_STATES, MAX_OSC_PATTERN_LEN, OscAddressMatcher,
    osc_address_matches,
};
