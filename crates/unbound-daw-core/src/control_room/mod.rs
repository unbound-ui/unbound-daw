pub mod serialization;
pub mod state_machine;
pub mod topology;
pub mod types;

#[cfg(test)]
mod tests;

pub use serialization::{
    ControlRoomEnvelopeV1, decode_control_room_json, decode_control_room_json_lenient,
    decode_control_room_value, encode_control_room_json, encode_control_room_value,
    load_project_control_room, store_project_control_room,
};
pub use state_machine::{ControlRoomAction, MonitorControllerState};
pub use topology::{ControlRoomTopology, EffectiveMonitorOutput};
pub use types::{
    BandSoloMode, CONTROL_ROOM_EXTENSION_KEY, CONTROL_ROOM_SCHEMA_VERSION, CUE_BUS_COUNT,
    CUE_TARGET_MASK_ALL, ChannelCheckMode, ChannelMapping, ControlRoomError, CrossfeedPreset,
    CueBusConfig, CueBusId, CueSendRoute, CueSendTap, DEFAULT_CLICK_LEVEL_DB,
    DEFAULT_CROSSFEED_AMOUNT, DEFAULT_CROSSFEED_ITD_US, DEFAULT_CROSSFEED_SHADOW_HZ,
    DEFAULT_CUE_LEVEL_DB, DEFAULT_CUE_SEND_DB, DEFAULT_DIM_AMOUNT_DB, DEFAULT_MASTER_LEVEL_DB,
    DEFAULT_TALKBACK_DEBOUNCE_MS, DEFAULT_TALKBACK_DIM_DB, HeadphoneSuiteConfig, KScaleMode,
    LR4_HIGH_MID_AIR_HZ, LR4_LOW_MID_HIGH_MID_HZ, LR4_SUB_LOW_MID_HZ, MAX_CLICK_LEVEL_DB,
    MAX_CROSSFEED_AMOUNT, MAX_CROSSFEED_ITD_US, MAX_CROSSFEED_SHADOW_HZ, MAX_CUE_LEVEL_DB,
    MAX_CUE_PAN, MAX_CUE_SEND_DB, MAX_DIM_AMOUNT_DB, MAX_MASTER_LEVEL_DB, MAX_OUTPUT_CHANNEL_INDEX,
    MAX_OUTPUT_PAIR_INDEX, MAX_SLOT_DELAY_MS, MAX_SLOT_TRIM_DB, MAX_TALKBACK_DEBOUNCE_MS,
    MAX_TALKBACK_DIM_DB, MIN_CLICK_LEVEL_DB, MIN_CROSSFEED_AMOUNT, MIN_CROSSFEED_ITD_US,
    MIN_CROSSFEED_SHADOW_HZ, MIN_CUE_LEVEL_DB, MIN_CUE_PAN, MIN_CUE_SEND_DB, MIN_DIM_AMOUNT_DB,
    MIN_MASTER_LEVEL_DB, MIN_SLOT_DELAY_MS, MIN_SLOT_TRIM_DB, MIN_TALKBACK_DIM_DB,
    MONITOR_SLOT_COUNT, MonitorChannelLayout, MonitorSlotConfig, MonitorSlotId, SpeakerSimProfile,
    TalkbackConfig, TalkbackMode, TalkbackState,
};
