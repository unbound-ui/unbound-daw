pub mod cc_smoother;
pub mod crossfade_router;
pub mod engine;
pub mod event_ring;

#[cfg(test)]
mod tests;

pub use cc_smoother::{
    CcSampleTriple, CcSmootherConfig, ChannelCcState, DEFAULT_CC1_NORM, DEFAULT_CC11_NORM,
    DEFAULT_CC21_NORM, DEFAULT_SMOOTH_TAU_MS, DENORMAL_FLUSH_F32, MAX_SAMPLE_RATE_HZ,
    MAX_SMOOTH_TAU_MS, MIN_SAMPLE_RATE_HZ, MIN_SMOOTH_TAU_MS, MultiChannelCcBank,
    flush_denormal_f32, midi_cc_to_norm, sanitize_unit_f32, sanitize_unit_f64,
};
pub use crossfade_router::{
    ChannelBlockControlEnvelope, CrossfadeLaw, DynamicLayerConfig, LayerCrossfadeGains,
    MAX_DYNAMIC_LAYERS, compute_layer_crossfade_gains,
};
pub use engine::{
    BlockProcessOutput, BlockProcessTelemetry, ExpressionMapRtConfig, ExpressionMapRtEngine,
    ExpressionMapRtError, OfflineChannelEnvelope, OfflineExpressionRenderOutput,
};
pub use event_ring::{
    CC_EXPRESSION, CC_MODULATION, CC_VIBRATO, DEFAULT_EVENT_RING_CAPACITY, DispatchedBlockEvent,
    FixedMidiEventRing, FixedRemoteTriggerQueue, MAX_BLOCK_EMITTED_EVENTS,
    MAX_REMOTE_TRIGGERS_PER_BLOCK, MIDI_CHANNEL_COUNT, RemoteKeyswitchPad, RingPushOutcome,
    RtMidiEventKind, RtMidiEventPriority, ScheduledRtMidiEvent, clamp_midi_channel,
    clamp_midi_data, sort_dispatched_events_in_place,
};
