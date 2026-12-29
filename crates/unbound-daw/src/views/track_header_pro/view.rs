use std::collections::BTreeMap;

use thiserror::Error;
use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Track;
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::bridge::EngineSnapshot;
use crate::views::meters::{StereoMeterHoldState, TrackMeterReading, WorkspaceTelemetry};
use crate::views::track_header_pro::badges::{
    TrackBadgeKind, TrackStatusFlags, build_track_badge_group,
};
use crate::views::track_header_pro::copy::{
    COPY_GAIN_RESET, COPY_GAIN_STEP_DOWN, COPY_GAIN_STEP_UP, COPY_METER_A11Y_LABEL,
    COPY_METER_CLIP_RESET, COPY_PANEL_A11Y_LABEL, COPY_STATUS_BADGE_UPDATED,
    COPY_STATUS_CLIP_CLEARED, COPY_STATUS_COLOR_UPDATED, COPY_STATUS_GAIN_UPDATED,
    COPY_STATUS_HEIGHT_UPDATED, COPY_STATUS_INSTRUMENT_UPDATED, COPY_STATUS_POPOVER_CLOSED,
    COPY_STATUS_READY, COPY_STATUS_RECORDING_ACTIVE, COPY_STATUS_RECORDING_ARMED,
    COPY_STATUS_RECORDING_IDLE, COPY_ZOOM_GROUP_LABEL, format_color_swatch_a11y,
    format_frozen_strip_label, format_gain_db_compact, format_height_tier_a11y,
    format_instrument_a11y, format_pan_compact, format_track_count_heading,
};
use crate::views::track_header_pro::height_tier::{
    TrackHeaderViewportMetrics, TrackHeightTier, TrackHeightZoomState,
};
use crate::views::track_header_pro::mini_meter::{MiniMeterInput, build_mini_meter_commands};
use crate::views::track_header_pro::palette_icons::{
    InstrumentCategory, InstrumentPopoverState, PalettePopoverState, TRACK_COLOR_STRIP_WIDTH_PX,
    build_color_palette_popover, build_color_strip_commands, build_instrument_picker_popover,
    normalize_color_index, track_pro_swatch,
};
use crate::views::tracks::is_dark_theme;

pub const MIN_TRACK_GAIN_DB: f64 = -60.0;
pub const MAX_TRACK_GAIN_DB: f64 = 12.0;
pub const GAIN_MICRO_STEP_DB: f64 = 1.0;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TrackHeaderProError {
    #[error("未找到指定音轨")]
    TrackNotFound(TrackId),
    #[error("增益步进参数无效")]
    InvalidGainDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PopoverNavKey {
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Confirm,
    Escape,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrackHeaderProAction {
    SelectTrack {
        track_id: TrackId,
    },
    OpenColorPalette {
        track_id: TrackId,
    },
    ClosePopovers,
    SelectTrackColor {
        track_id: TrackId,
        color_index: u8,
    },
    PaletteKeyNav(PopoverNavKey),
    OpenInstrumentPicker {
        track_id: TrackId,
    },
    SelectInstrument {
        track_id: TrackId,
        category: InstrumentCategory,
    },
    InstrumentKeyNav(PopoverNavKey),
    SetGlobalHeightTier(TrackHeightTier),
    CycleTrackHeightTier {
        track_id: TrackId,
    },
    SetTrackHeightOverride {
        track_id: TrackId,
        tier: Option<TrackHeightTier>,
    },
    ToggleMute {
        track_id: TrackId,
    },
    ToggleSolo {
        track_id: TrackId,
    },
    ToggleRecordArm {
        track_id: TrackId,
    },
    ToggleFreeze {
        track_id: TrackId,
    },
    ToggleInputMonitor {
        track_id: TrackId,
    },
    StepTrackGainDb {
        track_id: TrackId,
        delta_db: f64,
    },
    ResetTrackGainDb {
        track_id: TrackId,
    },
    ResetTrackMeterClip {
        track_id: TrackId,
    },
    SyncTelemetry {
        track_id: TrackId,
        reading: TrackMeterReading,
        dt_secs: f32,
    },
    SyncEngineSnapshot {
        snapshot: Box<EngineSnapshot>,
        dt_secs: f32,
    },
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrackHeaderProEvent {
    TrackSelected {
        track_id: TrackId,
    },
    TrackColorChanged {
        track_id: TrackId,
        color_index: u8,
    },
    TrackInstrumentChanged {
        track_id: TrackId,
        category: InstrumentCategory,
    },
    GlobalHeightTierChanged {
        tier: TrackHeightTier,
    },
    TrackHeightTierChanged {
        track_id: TrackId,
        tier: TrackHeightTier,
    },
    TrackMuteToggled {
        track_id: TrackId,
        mute: bool,
    },
    TrackSoloToggled {
        track_id: TrackId,
        solo: bool,
    },
    TrackRecordArmToggled {
        track_id: TrackId,
        armed: bool,
    },
    TrackFreezeToggled {
        track_id: TrackId,
        frozen: bool,
    },
    TrackInputMonitorToggled {
        track_id: TrackId,
        monitoring: bool,
    },
    TrackGainChanged {
        track_id: TrackId,
        gain_db: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackHeaderProItem {
    pub track_id: TrackId,
    pub name: String,
    pub color_index: u8,
    pub instrument: InstrumentCategory,
    pub flags: TrackStatusFlags,
    pub gain_db: f64,
    pub pan: f64,
    pub meter: MiniMeterInput,
    pub audio_record_active: bool,
    pub frozen_duration_secs: Option<f32>,
}

impl TrackHeaderProItem {
    pub fn from_track(
        track: &Track,
        telemetry: Option<&WorkspaceTelemetry>,
        hold: Option<StereoMeterHoldState>,
        audio_record_active: bool,
        input_monitor: bool,
    ) -> Self {
        let reading =
            telemetry
                .map(|t| t.track_meter(track.id.get()))
                .unwrap_or(TrackMeterReading {
                    track_id: track.id.get(),
                    ..TrackMeterReading::default()
                });
        let frozen = track.freeze_state.is_frozen();
        let frozen_duration_secs = track.freeze_state.meta().map(|meta| {
            if meta.sample_rate == 0 {
                0.0
            } else {
                meta.frame_count as f32 / meta.sample_rate as f32
            }
        });
        Self {
            track_id: track.id,
            name: track.name.as_str().to_string(),
            color_index: normalize_color_index(track.color_index),
            instrument: InstrumentCategory::infer_from_track_name(track.name.as_str()),
            flags: TrackStatusFlags {
                mute: track.mute,
                solo: track.solo,
                record_arm: track.record_arm.armed,
                frozen,
                input_monitor,
            },
            gain_db: track.gain_db.get(),
            pan: track.pan.get(),
            meter: MiniMeterInput::from_telemetry(reading, track.mute, hold),
            audio_record_active,
            frozen_duration_secs,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackHeaderProState {
    pub theme: ThemeKind,
    pub tracks: Vec<TrackHeaderProItem>,
    pub selected_track_id: Option<TrackId>,
    pub zoom: TrackHeightZoomState,
    pub color_popover: Option<PalettePopoverState>,
    pub instrument_popover: Option<InstrumentPopoverState>,
    pub meter_holds: BTreeMap<TrackId, StereoMeterHoldState>,
    pub status_message: String,
    pub emitted_events: Vec<TrackHeaderProEvent>,
    pub revision: u64,
}

impl Default for TrackHeaderProState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark, default_demo_tracks())
    }
}

pub fn default_demo_tracks() -> Vec<TrackHeaderProItem> {
    vec![
        TrackHeaderProItem {
            track_id: TrackId::new(1),
            name: "主合成器铺底".to_string(),
            color_index: 0,
            instrument: InstrumentCategory::Synth,
            flags: TrackStatusFlags {
                mute: false,
                solo: false,
                record_arm: true,
                frozen: false,
                input_monitor: true,
            },
            gain_db: -2.4,
            pan: 0.0,
            meter: MiniMeterInput {
                left_peak_linear: 0.42,
                right_peak_linear: 0.39,
                clipped: false,
                muted: false,
                hold: None,
            },
            audio_record_active: false,
            frozen_duration_secs: None,
        },
        TrackHeaderProItem {
            track_id: TrackId::new(2),
            name: "流行鼓组".to_string(),
            color_index: 7,
            instrument: InstrumentCategory::Drums,
            flags: TrackStatusFlags {
                mute: false,
                solo: false,
                record_arm: false,
                frozen: false,
                input_monitor: false,
            },
            gain_db: 0.0,
            pan: 0.0,
            meter: MiniMeterInput {
                left_peak_linear: 0.78,
                right_peak_linear: 0.74,
                clipped: false,
                muted: false,
                hold: None,
            },
            audio_record_active: false,
            frozen_duration_secs: None,
        },
        TrackHeaderProItem {
            track_id: TrackId::new(3),
            name: "深沉贝斯".to_string(),
            color_index: 3,
            instrument: InstrumentCategory::Bass,
            flags: TrackStatusFlags {
                mute: false,
                solo: false,
                record_arm: false,
                frozen: true,
                input_monitor: false,
            },
            gain_db: -3.5,
            pan: -0.12,
            meter: MiniMeterInput {
                left_peak_linear: 0.31,
                right_peak_linear: 0.31,
                clipped: false,
                muted: false,
                hold: None,
            },
            audio_record_active: false,
            frozen_duration_secs: Some(16.0),
        },
        TrackHeaderProItem {
            track_id: TrackId::new(4),
            name: "主唱人声采样".to_string(),
            color_index: 10,
            instrument: InstrumentCategory::VocalSample,
            flags: TrackStatusFlags {
                mute: true,
                solo: false,
                record_arm: false,
                frozen: false,
                input_monitor: false,
            },
            gain_db: -1.2,
            pan: 0.08,
            meter: MiniMeterInput {
                left_peak_linear: 0.52,
                right_peak_linear: 0.48,
                clipped: false,
                muted: true,
                hold: None,
            },
            audio_record_active: false,
            frozen_duration_secs: None,
        },
    ]
}

impl TrackHeaderProState {
    pub fn new(theme: ThemeKind, tracks: Vec<TrackHeaderProItem>) -> Self {
        let selected_track_id = tracks.first().map(|t| t.track_id);
        Self {
            theme,
            tracks,
            selected_track_id,
            zoom: TrackHeightZoomState::default(),
            color_popover: None,
            instrument_popover: None,
            meter_holds: BTreeMap::new(),
            status_message: COPY_STATUS_READY.to_string(),
            emitted_events: Vec::new(),
            revision: 0,
        }
    }

    pub fn from_tracks(
        theme: ThemeKind,
        tracks: &[&Track],
        selected_track_id: Option<TrackId>,
        telemetry: Option<&WorkspaceTelemetry>,
    ) -> Self {
        let items: Vec<TrackHeaderProItem> = tracks
            .iter()
            .map(|track| TrackHeaderProItem::from_track(track, telemetry, None, false, false))
            .collect();
        let selected = selected_track_id.or_else(|| items.first().map(|t| t.track_id));
        Self {
            theme,
            tracks: items,
            selected_track_id: selected,
            zoom: TrackHeightZoomState::default(),
            color_popover: None,
            instrument_popover: None,
            meter_holds: BTreeMap::new(),
            status_message: COPY_STATUS_READY.to_string(),
            emitted_events: Vec::new(),
            revision: 0,
        }
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackHeaderProItem> {
        self.tracks.iter().find(|t| t.track_id == track_id)
    }

    fn track_mut(
        &mut self,
        track_id: TrackId,
    ) -> Result<&mut TrackHeaderProItem, TrackHeaderProError> {
        self.tracks
            .iter_mut()
            .find(|t| t.track_id == track_id)
            .ok_or(TrackHeaderProError::TrackNotFound(track_id))
    }

    pub fn drain_events(&mut self) -> Vec<TrackHeaderProEvent> {
        std::mem::take(&mut self.emitted_events)
    }

    pub fn apply_action(
        &mut self,
        action: TrackHeaderProAction,
    ) -> Result<bool, TrackHeaderProError> {
        let changed = match action {
            TrackHeaderProAction::SelectTrack { track_id } => {
                if self.track(track_id).is_none() {
                    return Err(TrackHeaderProError::TrackNotFound(track_id));
                }
                let diff = self.selected_track_id != Some(track_id);
                self.selected_track_id = Some(track_id);
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackSelected { track_id });
                diff
            }
            TrackHeaderProAction::OpenColorPalette { track_id } => {
                let current_color = self
                    .track(track_id)
                    .ok_or(TrackHeaderProError::TrackNotFound(track_id))?
                    .color_index;
                self.instrument_popover = None;
                let toggling_same = self
                    .color_popover
                    .is_some_and(|pop| pop.track_id == track_id);
                if toggling_same {
                    self.color_popover = None;
                    self.status_message = COPY_STATUS_POPOVER_CLOSED.to_string();
                } else {
                    self.color_popover = Some(PalettePopoverState::new(track_id, current_color));
                }
                true
            }
            TrackHeaderProAction::ClosePopovers => {
                let had_open = self.color_popover.is_some() || self.instrument_popover.is_some();
                self.color_popover = None;
                self.instrument_popover = None;
                if had_open {
                    self.status_message = COPY_STATUS_POPOVER_CLOSED.to_string();
                }
                had_open
            }
            TrackHeaderProAction::SelectTrackColor {
                track_id,
                color_index,
            } => {
                let normalized = normalize_color_index(color_index);
                let item = self.track_mut(track_id)?;
                item.color_index = normalized;
                self.color_popover = None;
                self.status_message = COPY_STATUS_COLOR_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackColorChanged {
                        track_id,
                        color_index: normalized,
                    });
                true
            }
            TrackHeaderProAction::PaletteKeyNav(key) => {
                if matches!(key, PopoverNavKey::Escape) {
                    return self.apply_action(TrackHeaderProAction::ClosePopovers);
                }
                let Some(mut pop) = self.color_popover else {
                    return Ok(false);
                };
                if let Some(chosen) = pop.navigate(key) {
                    return self.apply_action(TrackHeaderProAction::SelectTrackColor {
                        track_id: pop.track_id,
                        color_index: chosen,
                    });
                }
                self.color_popover = Some(pop);
                true
            }
            TrackHeaderProAction::OpenInstrumentPicker { track_id } => {
                let current_inst = self
                    .track(track_id)
                    .ok_or(TrackHeaderProError::TrackNotFound(track_id))?
                    .instrument;
                self.color_popover = None;
                let toggling_same = self
                    .instrument_popover
                    .is_some_and(|pop| pop.track_id == track_id);
                if toggling_same {
                    self.instrument_popover = None;
                    self.status_message = COPY_STATUS_POPOVER_CLOSED.to_string();
                } else {
                    self.instrument_popover =
                        Some(InstrumentPopoverState::new(track_id, current_inst));
                }
                true
            }
            TrackHeaderProAction::SelectInstrument { track_id, category } => {
                let item = self.track_mut(track_id)?;
                item.instrument = category;
                self.instrument_popover = None;
                self.status_message = COPY_STATUS_INSTRUMENT_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackInstrumentChanged { track_id, category });
                true
            }
            TrackHeaderProAction::InstrumentKeyNav(key) => {
                if matches!(key, PopoverNavKey::Escape) {
                    return self.apply_action(TrackHeaderProAction::ClosePopovers);
                }
                let Some(mut pop) = self.instrument_popover else {
                    return Ok(false);
                };
                if let Some(category) = pop.navigate(key) {
                    return self.apply_action(TrackHeaderProAction::SelectInstrument {
                        track_id: pop.track_id,
                        category,
                    });
                }
                self.instrument_popover = Some(pop);
                true
            }
            TrackHeaderProAction::SetGlobalHeightTier(tier) => {
                let diff = self.zoom.set_global_tier(tier, true);
                if diff {
                    self.status_message = COPY_STATUS_HEIGHT_UPDATED.to_string();
                    self.emitted_events
                        .push(TrackHeaderProEvent::GlobalHeightTierChanged { tier });
                }
                diff
            }
            TrackHeaderProAction::CycleTrackHeightTier { track_id } => {
                if self.track(track_id).is_none() {
                    return Err(TrackHeaderProError::TrackNotFound(track_id));
                }
                let next_tier = self.zoom.cycle_track_override(track_id);
                self.status_message = COPY_STATUS_HEIGHT_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackHeightTierChanged {
                        track_id,
                        tier: next_tier,
                    });
                true
            }
            TrackHeaderProAction::SetTrackHeightOverride { track_id, tier } => {
                if self.track(track_id).is_none() {
                    return Err(TrackHeaderProError::TrackNotFound(track_id));
                }
                let diff = self.zoom.set_track_override(track_id, tier);
                if diff {
                    let effective = self.zoom.effective_tier(track_id);
                    self.status_message = COPY_STATUS_HEIGHT_UPDATED.to_string();
                    self.emitted_events
                        .push(TrackHeaderProEvent::TrackHeightTierChanged {
                            track_id,
                            tier: effective,
                        });
                }
                diff
            }
            TrackHeaderProAction::ToggleMute { track_id } => {
                let item = self.track_mut(track_id)?;
                item.flags.mute = !item.flags.mute;
                item.meter.muted = item.flags.mute;
                let mute = item.flags.mute;
                self.status_message = COPY_STATUS_BADGE_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackMuteToggled { track_id, mute });
                true
            }
            TrackHeaderProAction::ToggleSolo { track_id } => {
                let item = self.track_mut(track_id)?;
                item.flags.solo = !item.flags.solo;
                let solo = item.flags.solo;
                self.status_message = COPY_STATUS_BADGE_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackSoloToggled { track_id, solo });
                true
            }
            TrackHeaderProAction::ToggleRecordArm { track_id } => {
                let item = self.track_mut(track_id)?;
                item.flags.record_arm = !item.flags.record_arm;
                let armed = item.flags.record_arm;
                self.status_message = COPY_STATUS_BADGE_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackRecordArmToggled { track_id, armed });
                true
            }
            TrackHeaderProAction::ToggleFreeze { track_id } => {
                let item = self.track_mut(track_id)?;
                item.flags.frozen = !item.flags.frozen;
                let frozen = item.flags.frozen;
                self.status_message = COPY_STATUS_BADGE_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackFreezeToggled { track_id, frozen });
                true
            }
            TrackHeaderProAction::ToggleInputMonitor { track_id } => {
                let item = self.track_mut(track_id)?;
                item.flags.input_monitor = !item.flags.input_monitor;
                let monitoring = item.flags.input_monitor;
                self.status_message = COPY_STATUS_BADGE_UPDATED.to_string();
                self.emitted_events
                    .push(TrackHeaderProEvent::TrackInputMonitorToggled {
                        track_id,
                        monitoring,
                    });
                true
            }
            TrackHeaderProAction::StepTrackGainDb { track_id, delta_db } => {
                if !delta_db.is_finite() {
                    return Err(TrackHeaderProError::InvalidGainDelta);
                }
                let item = self.track_mut(track_id)?;
                let next = ((item.gain_db + delta_db).clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB)
                    * 10.0)
                    .round()
                    / 10.0;
                let diff = (item.gain_db - next).abs() > 1e-6;
                item.gain_db = next;
                if diff {
                    self.status_message = COPY_STATUS_GAIN_UPDATED.to_string();
                    self.emitted_events
                        .push(TrackHeaderProEvent::TrackGainChanged {
                            track_id,
                            gain_db: next,
                        });
                }
                diff
            }
            TrackHeaderProAction::ResetTrackGainDb { track_id } => {
                let item = self.track_mut(track_id)?;
                let diff = item.gain_db.abs() > 1e-6;
                item.gain_db = 0.0;
                if diff {
                    self.status_message = COPY_STATUS_GAIN_UPDATED.to_string();
                    self.emitted_events
                        .push(TrackHeaderProEvent::TrackGainChanged {
                            track_id,
                            gain_db: 0.0,
                        });
                }
                diff
            }
            TrackHeaderProAction::ResetTrackMeterClip { track_id } => {
                let mut hold_updated = None;
                let mut hold_had_clip = false;
                if let Some(hold) = self.meter_holds.get_mut(&track_id) {
                    hold_had_clip = hold.left.clipped || hold.right.clipped;
                    hold.reset_clip();
                    hold_updated = Some(*hold);
                }
                let item = self.track_mut(track_id)?;
                let changed = item.meter.clipped || hold_had_clip;
                item.meter.clipped = false;
                if let Some(hold_copy) = hold_updated {
                    item.meter.hold = Some(hold_copy);
                }
                if changed {
                    self.status_message = COPY_STATUS_CLIP_CLEARED.to_string();
                }
                changed
            }
            TrackHeaderProAction::SyncTelemetry {
                track_id,
                reading,
                dt_secs,
            } => {
                let hold_entry = self.meter_holds.entry(track_id).or_default();
                hold_entry.update(reading.peak_l, reading.peak_r, dt_secs);
                let hold_copy = *hold_entry;
                let item = self.track_mut(track_id)?;
                let next_meter =
                    MiniMeterInput::from_telemetry(reading, item.flags.mute, Some(hold_copy));
                let diff = item.meter != next_meter;
                item.meter = next_meter;
                diff
            }
            TrackHeaderProAction::SyncEngineSnapshot { snapshot, dt_secs } => {
                let mut any_changed = false;
                let active_id = snapshot.active_track().map(|t| TrackId::new(t.id));
                for summary in &snapshot.tracks {
                    let tid = TrackId::new(summary.id);
                    if let Some(item) = self.tracks.iter_mut().find(|t| t.track_id == tid) {
                        if item.flags.mute != summary.mute {
                            item.flags.mute = summary.mute;
                            any_changed = true;
                        }
                        if item.flags.solo != summary.solo {
                            item.flags.solo = summary.solo;
                            any_changed = true;
                        }
                        if (item.gain_db - summary.gain_db).abs() > 1e-6 {
                            item.gain_db = summary.gain_db;
                            any_changed = true;
                        }
                        if (item.pan - summary.pan).abs() > 1e-6 {
                            item.pan = summary.pan;
                            any_changed = true;
                        }
                        if active_id == Some(tid) {
                            let hold_entry = self.meter_holds.entry(tid).or_default();
                            hold_entry.update(
                                snapshot.meters.left_peak,
                                snapshot.meters.right_peak,
                                dt_secs,
                            );
                            let next_meter = MiniMeterInput::from_engine_snapshot(
                                &snapshot,
                                item.flags.mute,
                                Some(*hold_entry),
                            );
                            if item.meter != next_meter {
                                item.meter = next_meter;
                                any_changed = true;
                            }
                        } else if item.meter.muted != item.flags.mute {
                            item.meter.muted = item.flags.mute;
                            any_changed = true;
                        }
                    }
                }
                any_changed
            }
            TrackHeaderProAction::SetTheme(theme) => {
                let diff = self.theme != theme;
                self.theme = theme;
                diff
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

pub fn apply_track_header_action<A: Application>(
    state: &mut TrackHeaderProState,
    runtime: &mut AppRuntime<A>,
    action: TrackHeaderProAction,
) -> Result<bool, TrackHeaderProError> {
    let result = state.apply_action(action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}

pub fn build_track_header_pro_panel(
    state: &TrackHeaderProState,
    metrics: TrackHeaderViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.header_width_px))
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(4.0, 4.0, 4.0, 4.0))
        .gap(4.0);
    view.container(ui_key!("daw_thp_root"), root_desc, |col| {
        build_track_header_pro_toolbar(state, metrics, col);

        for item in &state.tracks {
            let tier = state.zoom.effective_tier(item.track_id);
            let is_selected = state.selected_track_id == Some(item.track_id);
            build_track_header_pro_row(item, tier, is_selected, metrics, dark, col);

            if let Some(pop) = state.color_popover
                && pop.track_id == item.track_id
            {
                build_color_palette_popover(
                    item.track_id,
                    &item.name,
                    item.color_index,
                    pop.focused_index,
                    dark,
                    col,
                );
            }
            if let Some(pop) = state.instrument_popover
                && pop.track_id == item.track_id
            {
                build_instrument_picker_popover(
                    item.track_id,
                    &item.name,
                    item.instrument,
                    pop.focused_index,
                    col,
                );
            }
        }

        col.declare_semantic(ui_key!("daw_thp_root"), Role::Group, COPY_PANEL_A11Y_LABEL);
    });
}

fn build_track_header_pro_toolbar(
    state: &TrackHeaderProState,
    metrics: TrackHeaderViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
        .gap(4.0);
    view.container(ui_key!("daw_thp_toolbar"), bar_desc, |bar| {
        bar.text(
            ui_key!("daw_thp_title"),
            format_track_count_heading(state.tracks.len()),
            TextStyle::sized(if metrics.compact_toolbar { 11.5 } else { 12.5 }),
        );
        for &tier in &TrackHeightTier::ALL {
            let active =
                state.zoom.global_tier == tier && state.zoom.per_track_overrides.is_empty();
            let btn = ButtonDesc::toggle_button(tier.label(), active)
                .compact()
                .with_accessible_name(format!("{COPY_ZOOM_GROUP_LABEL}：{}", tier.label()));
            bar.button_action(
                ui_key!("daw_thp_zoom_btn") ^ (tier.height_px() as u64),
                btn,
                TrackHeaderProAction::SetGlobalHeightTier(tier),
            );
        }
    });
}

fn build_track_header_pro_row(
    item: &TrackHeaderProItem,
    tier: TrackHeightTier,
    is_selected: bool,
    metrics: TrackHeaderViewportMetrics,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let disclosure = tier.disclosure();
    let row_height = tier.height_px();
    let seed = item.track_id.get().wrapping_mul(0x94D0_49BB);
    let swatch = track_pro_swatch(item.color_index);

    let card_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(row_height))
        .fill(if is_selected {
            Token::SURFACE_RAISED.raw()
        } else {
            Token::SURFACE_SUNKEN.raw()
        })
        .padding(Edges::ltrb(2.0, 2.0, 4.0, 2.0))
        .gap(4.0);

    view.container(ui_key!("daw_thp_card") ^ seed, card_desc, |card| {
        let strip_cmds =
            build_color_strip_commands(item.color_index, row_height - 4.0, dark, is_selected);
        card.canvas_draw_list(
            ui_key!("daw_thp_color_strip") ^ seed,
            Some(Vec2::new(TRACK_COLOR_STRIP_WIDTH_PX, row_height - 4.0)),
            strip_cmds,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(metrics.content_width_px))
            .flex_grow(1.0)
            .gap(2.0);
        card.container(ui_key!("daw_thp_body") ^ seed, body_desc, |body| {
            body.row(ui_key!("daw_thp_row1") ^ seed, |row1| {
                let color_btn = ButtonDesc::new(Rect::ZERO, "")
                    .with_shell_icon(FluentIcon::Palette)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format_color_swatch_a11y(&item.name, swatch.name));
                row1.button_action(
                    ui_key!("daw_thp_color_btn") ^ seed,
                    color_btn,
                    TrackHeaderProAction::OpenColorPalette {
                        track_id: item.track_id,
                    },
                );

                let inst_btn = ButtonDesc::new(Rect::ZERO, "")
                    .with_shell_icon(item.instrument.icon())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format_instrument_a11y(
                        &item.name,
                        item.instrument.label(),
                    ));
                row1.button_action(
                    ui_key!("daw_thp_inst_btn") ^ seed,
                    inst_btn,
                    TrackHeaderProAction::OpenInstrumentPicker {
                        track_id: item.track_id,
                    },
                );

                let select_btn = ButtonDesc::list_item(item.name.clone(), is_selected)
                    .compact()
                    .with_accessible_name(format!("选择音轨 {}", item.name));
                row1.button_action(
                    ui_key!("daw_thp_sel_btn") ^ seed,
                    select_btn,
                    TrackHeaderProAction::SelectTrack {
                        track_id: item.track_id,
                    },
                );

                if !disclosure.show_extended_freeze_monitor_badges {
                    build_track_badge_group(
                        item.track_id,
                        &item.name,
                        item.flags,
                        &TrackBadgeKind::CORE_COMPACT,
                        false,
                        row1,
                    );
                }

                let tier_btn = ButtonDesc::new(Rect::ZERO, tier.label())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format_height_tier_a11y(&item.name, tier.label()));
                row1.button_action(
                    ui_key!("daw_thp_tier_btn") ^ seed,
                    tier_btn,
                    TrackHeaderProAction::CycleTrackHeightTier {
                        track_id: item.track_id,
                    },
                );
            });

            if disclosure.show_extended_freeze_monitor_badges {
                body.row(ui_key!("daw_thp_row2") ^ seed, |row2| {
                    build_track_badge_group(
                        item.track_id,
                        &item.name,
                        item.flags,
                        &TrackBadgeKind::ALL,
                        true,
                        row2,
                    );
                    if disclosure.show_gain_pan_readout {
                        row2.badge(
                            ui_key!("daw_thp_gain_badge") ^ seed,
                            BadgeDesc::label(format_gain_db_compact(item.gain_db)),
                        );
                        row2.badge(
                            ui_key!("daw_thp_pan_badge") ^ seed,
                            BadgeDesc::label(format_pan_compact(item.pan)),
                        );
                    }
                });
            }

            if disclosure.show_gain_stepper || disclosure.show_record_freeze_status_strip {
                body.row(ui_key!("daw_thp_row3") ^ seed, |row3| {
                    if disclosure.show_gain_stepper {
                        let dec_btn = ButtonDesc::new(Rect::ZERO, COPY_GAIN_STEP_DOWN)
                            .with_shell_icon(FluentIcon::Minus)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("降低 {} 增益", item.name));
                        row3.button_action(
                            ui_key!("daw_thp_gain_dec") ^ seed,
                            dec_btn,
                            TrackHeaderProAction::StepTrackGainDb {
                                track_id: item.track_id,
                                delta_db: -GAIN_MICRO_STEP_DB,
                            },
                        );

                        let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_GAIN_RESET)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("重置 {} 增益为零分贝", item.name));
                        row3.button_action(
                            ui_key!("daw_thp_gain_reset") ^ seed,
                            reset_btn,
                            TrackHeaderProAction::ResetTrackGainDb {
                                track_id: item.track_id,
                            },
                        );

                        let inc_btn = ButtonDesc::new(Rect::ZERO, COPY_GAIN_STEP_UP)
                            .with_shell_icon(FluentIcon::Plus)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("提高 {} 增益", item.name));
                        row3.button_action(
                            ui_key!("daw_thp_gain_inc") ^ seed,
                            inc_btn,
                            TrackHeaderProAction::StepTrackGainDb {
                                track_id: item.track_id,
                                delta_db: GAIN_MICRO_STEP_DB,
                            },
                        );
                    }

                    if disclosure.show_record_freeze_status_strip {
                        let rec_label = if item.audio_record_active {
                            COPY_STATUS_RECORDING_ACTIVE
                        } else if item.flags.record_arm {
                            COPY_STATUS_RECORDING_ARMED
                        } else {
                            COPY_STATUS_RECORDING_IDLE
                        };
                        row3.badge(
                            ui_key!("daw_thp_rec_strip") ^ seed,
                            BadgeDesc::label(rec_label),
                        );
                        row3.badge(
                            ui_key!("daw_thp_frz_strip") ^ seed,
                            BadgeDesc::label(format_frozen_strip_label(
                                item.flags.frozen,
                                item.frozen_duration_secs,
                            )),
                        );
                    }

                    if item.meter.sample().any_clipped() {
                        let clip_btn = ButtonDesc::new(Rect::ZERO, COPY_METER_CLIP_RESET)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("清除 {} 削波提示", item.name));
                        row3.button_action(
                            ui_key!("daw_thp_clip_reset") ^ seed,
                            clip_btn,
                            TrackHeaderProAction::ResetTrackMeterClip {
                                track_id: item.track_id,
                            },
                        );
                    }
                });
            }
        });

        let meter_h = disclosure.meter_height_px;
        let meter_cmds =
            build_mini_meter_commands(&item.meter, metrics.meter_width_px, meter_h, dark);
        let meter_key = ui_key!("daw_thp_mini_meter") ^ seed;
        card.canvas_draw_list(
            meter_key,
            Some(Vec2::new(metrics.meter_width_px, meter_h)),
            meter_cmds,
        );
        card.declare_semantic(meter_key, Role::Meter, COPY_METER_A11Y_LABEL);
    });
}
