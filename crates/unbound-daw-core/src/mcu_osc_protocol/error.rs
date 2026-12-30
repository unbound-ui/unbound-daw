use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum McuProtocolError {
    #[error("empty MCU message")]
    EmptyMessage,
    #[error("truncated MCU message: expected at least {expected} bytes, got {actual}")]
    TruncatedMessage { expected: usize, actual: usize },
    #[error("unexpected trailing bytes in MCU message: expected {expected}, got {actual}")]
    TrailingBytes { expected: usize, actual: usize },
    #[error("unsupported MCU status byte: 0x{0:02X}")]
    UnsupportedStatusByte(u8),
    #[error("invalid MIDI data byte 0x{0:02X} (must be <= 0x7F)")]
    InvalidMidiDataByte(u8),
    #[error("invalid MCU channel index {channel} (max {max})")]
    InvalidChannel { channel: u8, max: u8 },
    #[error("invalid 14-bit fader value {0} (must be <= 16383)")]
    InvalidFaderValue(u16),
    #[error("non-finite float value in MCU conversion")]
    NonFiniteFloat,
    #[error("invalid V-Pot delta {0} (must be in -63..=63 and non-zero)")]
    InvalidVPotDelta(i8),
    #[error("invalid V-Pot LED ring position {0} (must be <= 11)")]
    InvalidVPotLedPosition(u8),
    #[error("invalid V-Pot LED mode bits: {0}")]
    InvalidVPotLedMode(u8),
    #[error("invalid MCU SysEx header or terminator")]
    InvalidSysExFrame,
    #[error("invalid MCU LCD offset {offset} with length {len} (exceeds 112 cells)")]
    InvalidLcdBounds { offset: u8, len: usize },
    #[error("invalid MCU LCD row index {0} (must be 0 or 1)")]
    InvalidLcdRow(u8),
    #[error("unsupported MCU note number: 0x{0:02X}")]
    UnsupportedNoteNumber(u8),
    #[error("unsupported MCU controller number: 0x{0:02X}")]
    UnsupportedController(u8),
    #[error("invalid MCU LED velocity byte: 0x{0:02X}")]
    InvalidLedVelocity(u8),
    #[error("invalid MCU timecode digit index {0} (must be 0..=9)")]
    InvalidTimecodeDigitIndex(u8),
    #[error("unsupported MCU timecode character: {0:?}")]
    UnsupportedTimecodeChar(char),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OscProtocolError {
    #[error("empty OSC packet")]
    EmptyPacket,
    #[error("OSC packet exceeds maximum allowed size {max} bytes (got {actual})")]
    PacketTooLarge { max: usize, actual: usize },
    #[error("OSC packet length {0} is not 4-byte aligned")]
    UnalignedPacket(usize),
    #[error(
        "truncated OSC buffer at offset {offset}: needed {needed} bytes, remaining {remaining}"
    )]
    TruncatedBuffer {
        offset: usize,
        needed: usize,
        remaining: usize,
    },
    #[error("unterminated OSC string at offset {0}")]
    UnterminatedString(usize),
    #[error("non-zero padding byte 0x{byte:02X} at offset {offset}")]
    NonZeroPadding { offset: usize, byte: u8 },
    #[error("invalid UTF-8 in OSC string at offset {0}")]
    InvalidUtf8(usize),
    #[error("interior NUL byte in OSC string")]
    InteriorNulByte,
    #[error("invalid OSC address pattern: {0}")]
    InvalidAddress(String),
    #[error("invalid OSC type tag string (must start with ',')")]
    InvalidTypeTagPrefix,
    #[error("unsupported OSC type tag '{0}'")]
    UnsupportedTypeTag(char),
    #[error("negative or overflowing OSC blob/element size {0}")]
    InvalidSignedLength(i32),
    #[error("arithmetic overflow while computing OSC bounds")]
    ArithmeticOverflow,
    #[error("unexpected trailing bytes in OSC message: {0} bytes left")]
    TrailingBytes(usize),
    #[error("invalid OSC bundle header")]
    InvalidBundleHeader,
    #[error("OSC bundle nesting depth exceeded maximum {0}")]
    BundleDepthExceeded(usize),
    #[error("OSC bundle element count exceeded maximum {0}")]
    BundleElementCountExceeded(usize),
    #[error("OSC bundle element size {0} is not a positive multiple of 4")]
    InvalidBundleElementSize(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OscPatternError {
    #[error("empty OSC pattern")]
    EmptyPattern,
    #[error("OSC pattern exceeds maximum length {max} (got {actual})")]
    PatternTooLong { max: usize, actual: usize },
    #[error("OSC pattern must start with '/'")]
    MissingLeadingSlash,
    #[error("OSC pattern contains NUL byte")]
    InteriorNulByte,
    #[error("unclosed character class '[' at byte index {0}")]
    UnclosedCharClass(usize),
    #[error("empty character class '[]' at byte index {0}")]
    EmptyCharClass(usize),
    #[error("invalid character range '{start}-{end}'")]
    InvalidCharRange { start: char, end: char },
    #[error("unclosed brace group '{{' at byte index {0}")]
    UnclosedBraceGroup(usize),
    #[error("unmatched closing brace '}}' at byte index {0}")]
    UnmatchedClosingBrace(usize),
    #[error("brace nesting depth exceeded maximum {0}")]
    BraceNestingExceeded(usize),
    #[error("OSC pattern exceeds complexity budget (states > {0})")]
    PatternTooComplex(usize),
}
