use thiserror::Error;

use super::rtpc::RtpcId;
use super::segment::{SegmentId, VerticalLayerId};
use super::state_machine::{StateGroupId, StateValueId, SwitchGroupId, SwitchValueId};
use super::stinger::StingerId;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AdaptiveMusicError {
    #[error("unsupported adaptive music schema version: {version}")]
    UnsupportedSchemaVersion { version: u32 },

    #[error("adaptive music document title must not be empty")]
    EmptyDocumentTitle,

    #[error("initial segment id {segment_id:?} does not exist in segments map")]
    MissingInitialSegment { segment_id: SegmentId },

    #[error("segment map key {key:?} does not match segment id {field:?}")]
    SegmentKeyMismatch { key: SegmentId, field: SegmentId },

    #[error("segment {segment_id:?} name must not be empty")]
    EmptySegmentName { segment_id: SegmentId },

    #[error("segment {segment_id:?} bpm_milli {bpm_milli} out of valid range")]
    InvalidSegmentBpm {
        segment_id: SegmentId,
        bpm_milli: u32,
    },

    #[error("segment {segment_id:?} time signature {numerator}/{denominator} is invalid")]
    InvalidTimeSignature {
        segment_id: SegmentId,
        numerator: u8,
        denominator: u8,
    },

    #[error(
        "segment {segment_id:?} cue window invalid: entry={entry_cue_tick}, exit={exit_cue_tick}, total={total_length_ticks}"
    )]
    InvalidSegmentCueWindow {
        segment_id: SegmentId,
        entry_cue_tick: u64,
        exit_cue_tick: u64,
        total_length_ticks: u64,
    },

    #[error("segment {segment_id:?} has {count} custom cues exceeding limit {max}")]
    CustomCueLimitExceeded {
        segment_id: SegmentId,
        count: usize,
        max: usize,
    },

    #[error("segment {segment_id:?} has duplicate custom cue tag {cue_tag_id}")]
    DuplicateCustomCueTag {
        segment_id: SegmentId,
        cue_tag_id: u32,
    },

    #[error("segment {segment_id:?} custom cue {cue_tag_id} label must not be empty")]
    EmptyCustomCueLabel {
        segment_id: SegmentId,
        cue_tag_id: u32,
    },

    #[error(
        "segment {segment_id:?} custom cue {cue_tag_id} tick {tick} exceeds total_length_ticks {total_length_ticks}"
    )]
    CustomCueOutOfBounds {
        segment_id: SegmentId,
        cue_tag_id: u32,
        tick: u64,
        total_length_ticks: u64,
    },

    #[error("segment {segment_id:?} has {count} vertical layers exceeding limit {max}")]
    VerticalLayerLimitExceeded {
        segment_id: SegmentId,
        count: usize,
        max: usize,
    },

    #[error("segment {segment_id:?} has duplicate vertical layer id {layer_id:?}")]
    DuplicateVerticalLayerId {
        segment_id: SegmentId,
        layer_id: VerticalLayerId,
    },

    #[error("segment {segment_id:?} vertical layer {layer_id:?} name must not be empty")]
    EmptyVerticalLayerName {
        segment_id: SegmentId,
        layer_id: VerticalLayerId,
    },

    #[error(
        "segment {segment_id:?} vertical layer {layer_id:?} references unknown rtpc {rtpc_id:?}"
    )]
    UnknownRtpcReference {
        segment_id: SegmentId,
        layer_id: VerticalLayerId,
        rtpc_id: RtpcId,
    },

    #[error("rtpc parameter count {count} exceeds limit {max}")]
    RtpcParamLimitExceeded { count: usize, max: usize },

    #[error("rtpc map key {key:?} does not match rtpc id {field:?}")]
    RtpcKeyMismatch { key: RtpcId, field: RtpcId },

    #[error("rtpc {rtpc_id:?} name must not be empty")]
    EmptyRtpcName { rtpc_id: RtpcId },

    #[error("rtpc {rtpc_id:?} range [{min_value}, {max_value}] is invalid")]
    InvalidRtpcRange {
        rtpc_id: RtpcId,
        min_value: f64,
        max_value: f64,
    },

    #[error("rtpc {rtpc_id:?} default_value {default_value} outside [{min_value}, {max_value}]")]
    RtpcDefaultOutOfRange {
        rtpc_id: RtpcId,
        default_value: f64,
        min_value: f64,
        max_value: f64,
    },

    #[error("rtpc {rtpc_id:?} curve binding must have at least one control point")]
    EmptyRtpcCurve { rtpc_id: RtpcId },

    #[error("rtpc {rtpc_id:?} curve point at index {index} is invalid")]
    InvalidRtpcCurvePoint { rtpc_id: RtpcId, index: usize },

    #[error("rtpc {rtpc_id:?} curve points must have strictly increasing x_norm at index {index}")]
    NonMonotonicRtpcCurve { rtpc_id: RtpcId, index: usize },

    #[error("rtpc binding id {binding_id:?} does not match parameter spec id {spec_id:?}")]
    RtpcBindingSpecMismatch { binding_id: RtpcId, spec_id: RtpcId },

    #[error("state group {group_id:?} must contain at least one state value")]
    EmptyStateGroup { group_id: StateGroupId },

    #[error("state group {group_id:?} value {value_id:?} name must not be empty")]
    EmptyStateValueName {
        group_id: StateGroupId,
        value_id: StateValueId,
    },

    #[error("switch group {group_id:?} must contain at least one switch value")]
    EmptySwitchGroup { group_id: SwitchGroupId },

    #[error("switch group {group_id:?} value {value_id:?} name must not be empty")]
    EmptySwitchValueName {
        group_id: SwitchGroupId,
        value_id: SwitchValueId,
    },

    #[error("route {route_index} references unknown state ({group_id:?}, {value_id:?})")]
    UnknownRouteState {
        route_index: usize,
        group_id: StateGroupId,
        value_id: StateValueId,
    },

    #[error("route {route_index} references unknown switch ({group_id:?}, {value_id:?})")]
    UnknownRouteSwitch {
        route_index: usize,
        group_id: SwitchGroupId,
        value_id: SwitchValueId,
    },

    #[error("route {route_index} references unknown target segment {segment_id:?}")]
    UnknownRouteTargetSegment {
        route_index: usize,
        segment_id: SegmentId,
    },

    #[error("duplicate transition rule id {rule_id}")]
    DuplicateTransitionRuleId { rule_id: u32 },

    #[error("transition rule {rule_id} references unknown segment {segment_id:?}")]
    UnknownTransitionSegment { rule_id: u32, segment_id: SegmentId },

    #[error("invalid sync policy grid_ticks {grid_ticks} in {context}")]
    InvalidSyncPolicyGrid {
        context: &'static str,
        grid_ticks: u64,
    },

    #[error(
        "transition rule {rule_id} references unknown destination jump cue {cue_tag_id} on segment {segment_id:?}"
    )]
    UnknownDestinationJumpCue {
        rule_id: u32,
        segment_id: SegmentId,
        cue_tag_id: u32,
    },

    #[error("stinger map key {key:?} does not match stinger id {field:?}")]
    StingerKeyMismatch { key: StingerId, field: StingerId },

    #[error("stinger {stinger_id:?} name must not be empty")]
    EmptyStingerName { stinger_id: StingerId },

    #[error("stinger {stinger_id:?} trigger name must not be empty")]
    EmptyStingerTriggerName { stinger_id: StingerId },

    #[error("stinger {stinger_id:?} references unknown segment {segment_id:?}")]
    UnknownStingerSegment {
        stinger_id: StingerId,
        segment_id: SegmentId,
    },

    #[error("field {field} must be finite")]
    NonFiniteValue { field: &'static str },

    #[error("field {field} value {value} is outside valid range [{min}, {max}]")]
    ValueOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },

    #[error(
        "adaptive music document checksum mismatch: expected {expected:#018x}, actual {actual:#018x}"
    )]
    ChecksumMismatch { expected: u64, actual: u64 },

    #[error("adaptive music serialization failed: {reason}")]
    SerializationFailed { reason: String },
}
