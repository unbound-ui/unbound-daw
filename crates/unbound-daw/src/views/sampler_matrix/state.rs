use std::collections::BTreeMap;

use unbound_ui::theme::ThemeKind;

use crate::views::sampler_matrix::copy::{
    COPY_EMPTY_SELECTION_HINT, COPY_STATUS_GROUP_UPDATED, COPY_STATUS_MODE_DRUM,
    COPY_STATUS_MODE_MULTI, COPY_STATUS_NO_HISTORY, COPY_STATUS_READY, COPY_STATUS_REDONE,
    COPY_STATUS_UNDONE, COPY_STATUS_ZONE_RESET, COPY_STATUS_ZONE_UPDATED, format_overlap_warning,
    format_trigger_status, validation_error_copy,
};
use crate::views::sampler_matrix::types::{
    ChokeGroupId, DRUM_PAD_COUNT, FILTER_MS_MAX, FILTER_MS_MIN, FilterAdsrParams, LoopRange,
    MAX_CHOKE_GROUP, MAX_ROUND_ROBIN_GROUP, MIDI_KEY_MAX, PITCH_CENT_MAX, PITCH_CENT_MIN,
    PITCH_SEMITONE_MAX, PITCH_SEMITONE_MIN, PitchTuneParams, RoundRobinConfig,
    SAMPLER_COMPACT_WIDTH_PX, SamplerMatrixAction, SamplerMatrixMode, SamplerZoneEntry,
    SamplerZoneValidationError, VELOCITY_MAX, VELOCITY_MIN, ZoneOverlapInfo,
};
use crate::views::viewmodel::FrameInvalidationTracker;

pub trait SamplerMatrixAdapter {
    fn load_initial_zones(&self) -> Vec<SamplerZoneEntry>;
    fn default_zone_for_id(&self, zone_id: u32) -> Option<SamplerZoneEntry>;
}

#[derive(Debug, Clone, Default)]
pub struct MockSamplerMatrixAdapter;

impl MockSamplerMatrixAdapter {
    pub fn build_whitebox_preset_zones() -> Vec<SamplerZoneEntry> {
        let drum_names = [
            "底鼓轻击",
            "底鼓重击",
            "军鼓轮循甲",
            "军鼓轮循乙",
            "闭镲紧凑",
            "开镲延音",
            "拍手齐奏",
            "边击木音",
            "低音通鼓",
            "中音通鼓",
            "高音通鼓",
            "碎音吊镲",
            "叮叮节奏镲",
            "沙锤颗粒",
            "牛铃切分",
            "合成次低音",
        ];

        let mut zones = Vec::with_capacity(DRUM_PAD_COUNT);
        for (idx, name) in drum_names.iter().enumerate() {
            let pad = idx as u8;
            let zone_id = (idx as u32) + 1;
            let (key_min, key_max, root_key, vel_min, vel_max, round_robin, choke_group, loop_on) =
                match idx {
                    0 => (36, 36, 36, 1, 79, None, None, false),
                    1 => (36, 36, 36, 80, 127, None, None, false),
                    2 => (
                        38,
                        38,
                        38,
                        1,
                        127,
                        Some(RoundRobinConfig {
                            group_id: 1,
                            slot_index: 0,
                        }),
                        None,
                        false,
                    ),
                    3 => (
                        38,
                        38,
                        38,
                        1,
                        127,
                        Some(RoundRobinConfig {
                            group_id: 1,
                            slot_index: 1,
                        }),
                        None,
                        false,
                    ),
                    4 => (42, 42, 42, 1, 127, None, Some(ChokeGroupId(1)), false),
                    5 => (46, 46, 46, 1, 127, None, Some(ChokeGroupId(1)), false),
                    15 => (60, 84, 60, 1, 127, None, None, true),
                    _ => {
                        let base = 47 + pad.saturating_sub(6);
                        (base, base, base, 1, 127, None, None, false)
                    }
                };
            let total_frames = 48_000_u64 + (idx as u64) * 2_400;
            zones.push(SamplerZoneEntry {
                zone_id,
                pad_index: Some(pad),
                slice_name: (*name).to_string(),
                audio_asset_ref: format!("whitebox_slice_{zone_id:02}"),
                key_min,
                key_max,
                root_key,
                vel_min,
                vel_max,
                start_frame: 0,
                end_frame: total_frames,
                total_frames,
                loop_range: LoopRange {
                    enabled: loop_on,
                    start_frame: total_frames / 4,
                    end_frame: (total_frames * 3) / 4,
                },
                pitch_tune: PitchTuneParams {
                    semitones: 0,
                    cents: 0,
                },
                filter_adsr: FilterAdsrParams {
                    attack_ms: 4.0,
                    decay_ms: 140.0,
                    sustain_level: 0.65,
                    release_ms: 180.0,
                    cutoff_hz: 12_000.0,
                    resonance: 0.2,
                },
                round_robin,
                choke_group,
                gain_db: 0.0,
            });
        }
        zones
    }
}

impl SamplerMatrixAdapter for MockSamplerMatrixAdapter {
    fn load_initial_zones(&self) -> Vec<SamplerZoneEntry> {
        Self::build_whitebox_preset_zones()
    }

    fn default_zone_for_id(&self, zone_id: u32) -> Option<SamplerZoneEntry> {
        Self::build_whitebox_preset_zones()
            .into_iter()
            .find(|zone| zone.zone_id == zone_id)
    }
}

#[derive(Debug, Clone)]
pub struct SamplerMatrixViewState {
    pub mode: SamplerMatrixMode,
    pub zones: Vec<SamplerZoneEntry>,
    pub selected_zone_id: Option<u32>,
    pub selected_pad_index: u8,
    pub theme: ThemeKind,
    pub viewport_width: f32,
    pub scale_factor: f32,
    pub status_notice: String,
    pub validation_warning: Option<String>,
    pub round_robin_cursors: BTreeMap<u8, usize>,
    pub last_triggered_zone_id: Option<u32>,
    pub choked_zone_ids: Vec<u32>,
    undo_stack: Vec<Vec<SamplerZoneEntry>>,
    redo_stack: Vec<Vec<SamplerZoneEntry>>,
}

impl Default for SamplerMatrixViewState {
    fn default() -> Self {
        Self::with_adapter(&MockSamplerMatrixAdapter, 1280.0, 1.5, ThemeKind::Dark)
    }
}

impl SamplerMatrixViewState {
    pub fn with_adapter<A: SamplerMatrixAdapter>(
        adapter: &A,
        viewport_width: f32,
        scale_factor: f32,
        theme: ThemeKind,
    ) -> Self {
        let zones = adapter.load_initial_zones();
        let selected_zone_id = zones.first().map(|z| z.zone_id);
        let selected_pad_index = zones.first().and_then(|z| z.pad_index).unwrap_or(0);
        let mut state = Self {
            mode: SamplerMatrixMode::MultiSampler,
            zones,
            selected_zone_id,
            selected_pad_index,
            theme,
            viewport_width,
            scale_factor,
            status_notice: COPY_STATUS_READY.to_string(),
            validation_warning: None,
            round_robin_cursors: BTreeMap::new(),
            last_triggered_zone_id: None,
            choked_zone_ids: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };
        state.refresh_overlap_warning();
        state
    }

    pub fn is_compact_viewport(&self) -> bool {
        let logical_width = self.viewport_width / self.scale_factor.max(1.0);
        logical_width < SAMPLER_COMPACT_WIDTH_PX
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn selected_zone(&self) -> Option<&SamplerZoneEntry> {
        let id = self.selected_zone_id?;
        self.zones.iter().find(|z| z.zone_id == id)
    }

    pub fn zone_for_pad(&self, pad_index: u8) -> Option<&SamplerZoneEntry> {
        self.zones.iter().find(|z| z.pad_index == Some(pad_index))
    }

    pub fn detect_overlaps(&self) -> Vec<ZoneOverlapInfo> {
        let mut overlaps = Vec::new();
        for i in 0..self.zones.len() {
            for j in (i + 1)..self.zones.len() {
                if self.zones[i].overlaps_with(&self.zones[j]) {
                    overlaps.push(ZoneOverlapInfo {
                        zone_a_id: self.zones[i].zone_id,
                        zone_b_id: self.zones[j].zone_id,
                        zone_a_name: self.zones[i].slice_name.clone(),
                        zone_b_name: self.zones[j].slice_name.clone(),
                    });
                }
            }
        }
        overlaps
    }

    pub fn apply_action<A: SamplerMatrixAdapter>(
        &mut self,
        action: SamplerMatrixAction,
        adapter: &A,
        invalidation: &mut FrameInvalidationTracker,
    ) -> Result<bool, SamplerZoneValidationError> {
        let changed = match action {
            SamplerMatrixAction::SwitchMode(mode) => {
                if self.mode == mode {
                    false
                } else {
                    self.mode = mode;
                    self.status_notice = match mode {
                        SamplerMatrixMode::MultiSampler => COPY_STATUS_MODE_MULTI.to_string(),
                        SamplerMatrixMode::DrumPad16 => COPY_STATUS_MODE_DRUM.to_string(),
                    };
                    true
                }
            }
            SamplerMatrixAction::SelectZone(zone_id) => {
                if let Some(zone) = self.zones.iter().find(|z| z.zone_id == zone_id) {
                    self.selected_zone_id = Some(zone_id);
                    if let Some(pad) = zone.pad_index {
                        self.selected_pad_index = pad;
                    }
                    true
                } else {
                    false
                }
            }
            SamplerMatrixAction::SelectPad(pad_index) => {
                if usize::from(pad_index) < DRUM_PAD_COUNT {
                    self.selected_pad_index = pad_index;
                    if let Some(zone) = self.zone_for_pad(pad_index) {
                        self.selected_zone_id = Some(zone.zone_id);
                    }
                    true
                } else {
                    false
                }
            }
            SamplerMatrixAction::TriggerPad(pad_index) => self.trigger_pad(pad_index),
            SamplerMatrixAction::StepKeyMin(delta) => self.edit_selected_zone(|zone| {
                let next = i16::from(zone.key_min) + i16::from(delta);
                if !(0..=i16::from(MIDI_KEY_MAX)).contains(&next) {
                    return Err(SamplerZoneValidationError::KeyOutOfBounds);
                }
                zone.key_min = next as u8;
                Ok(())
            })?,
            SamplerMatrixAction::StepKeyMax(delta) => self.edit_selected_zone(|zone| {
                let next = i16::from(zone.key_max) + i16::from(delta);
                if !(0..=i16::from(MIDI_KEY_MAX)).contains(&next) {
                    return Err(SamplerZoneValidationError::KeyOutOfBounds);
                }
                zone.key_max = next as u8;
                Ok(())
            })?,
            SamplerMatrixAction::StepVelMin(delta) => self.edit_selected_zone(|zone| {
                let next = i16::from(zone.vel_min) + i16::from(delta);
                if !(i16::from(VELOCITY_MIN)..=i16::from(VELOCITY_MAX)).contains(&next) {
                    return Err(SamplerZoneValidationError::VelocityOutOfBounds);
                }
                zone.vel_min = next as u8;
                Ok(())
            })?,
            SamplerMatrixAction::StepVelMax(delta) => self.edit_selected_zone(|zone| {
                let next = i16::from(zone.vel_max) + i16::from(delta);
                if !(i16::from(VELOCITY_MIN)..=i16::from(VELOCITY_MAX)).contains(&next) {
                    return Err(SamplerZoneValidationError::VelocityOutOfBounds);
                }
                zone.vel_max = next as u8;
                Ok(())
            })?,
            SamplerMatrixAction::SetKeyRange {
                zone_id,
                key_min,
                key_max,
            } => self.edit_zone_by_id(zone_id, |zone| {
                zone.key_min = key_min;
                zone.key_max = key_max;
                Ok(())
            })?,
            SamplerMatrixAction::SetVelocityRange {
                zone_id,
                vel_min,
                vel_max,
            } => self.edit_zone_by_id(zone_id, |zone| {
                zone.vel_min = vel_min;
                zone.vel_max = vel_max;
                Ok(())
            })?,
            SamplerMatrixAction::StepStartFrame(delta) => self.edit_selected_zone(|zone| {
                let next = i128::from(zone.start_frame) + i128::from(delta);
                if next < 0 || next >= i128::from(zone.end_frame) {
                    return Err(SamplerZoneValidationError::FrameRangeInvalid);
                }
                zone.start_frame = next as u64;
                if zone.loop_range.enabled && zone.loop_range.start_frame < zone.start_frame {
                    zone.loop_range.start_frame = zone.start_frame;
                }
                Ok(())
            })?,
            SamplerMatrixAction::StepEndFrame(delta) => self.edit_selected_zone(|zone| {
                let next = i128::from(zone.end_frame) + i128::from(delta);
                if next <= i128::from(zone.start_frame) || next > i128::from(zone.total_frames) {
                    return Err(SamplerZoneValidationError::FrameRangeInvalid);
                }
                zone.end_frame = next as u64;
                if zone.loop_range.enabled && zone.loop_range.end_frame > zone.end_frame {
                    zone.loop_range.end_frame = zone.end_frame;
                }
                Ok(())
            })?,
            SamplerMatrixAction::ToggleLoop => self.edit_selected_zone(|zone| {
                zone.loop_range.enabled = !zone.loop_range.enabled;
                if zone.loop_range.enabled {
                    let span = zone.end_frame.saturating_sub(zone.start_frame);
                    if zone.loop_range.start_frame < zone.start_frame
                        || zone.loop_range.end_frame > zone.end_frame
                        || zone.loop_range.end_frame <= zone.loop_range.start_frame
                    {
                        zone.loop_range.start_frame = zone.start_frame.saturating_add(span / 4);
                        zone.loop_range.end_frame = zone.end_frame.saturating_sub(span / 4);
                    }
                }
                Ok(())
            })?,
            SamplerMatrixAction::StepLoopStart(delta) => self.edit_selected_zone(|zone| {
                let next = i128::from(zone.loop_range.start_frame) + i128::from(delta);
                if next < i128::from(zone.start_frame)
                    || next >= i128::from(zone.loop_range.end_frame)
                {
                    return Err(SamplerZoneValidationError::LoopRangeInvalid);
                }
                zone.loop_range.start_frame = next as u64;
                Ok(())
            })?,
            SamplerMatrixAction::StepLoopEnd(delta) => self.edit_selected_zone(|zone| {
                let next = i128::from(zone.loop_range.end_frame) + i128::from(delta);
                if next <= i128::from(zone.loop_range.start_frame)
                    || next > i128::from(zone.end_frame)
                {
                    return Err(SamplerZoneValidationError::LoopRangeInvalid);
                }
                zone.loop_range.end_frame = next as u64;
                Ok(())
            })?,
            SamplerMatrixAction::StepPitchSemitones(delta) => self.edit_selected_zone(|zone| {
                let next = i16::from(zone.pitch_tune.semitones) + i16::from(delta);
                if !(i16::from(PITCH_SEMITONE_MIN)..=i16::from(PITCH_SEMITONE_MAX)).contains(&next)
                {
                    return Err(SamplerZoneValidationError::PitchOutOfBounds);
                }
                zone.pitch_tune.semitones = next as i8;
                Ok(())
            })?,
            SamplerMatrixAction::StepPitchCents(delta) => self.edit_selected_zone(|zone| {
                let next = i16::from(zone.pitch_tune.cents) + i16::from(delta);
                if !(i16::from(PITCH_CENT_MIN)..=i16::from(PITCH_CENT_MAX)).contains(&next) {
                    return Err(SamplerZoneValidationError::PitchOutOfBounds);
                }
                zone.pitch_tune.cents = next as i8;
                Ok(())
            })?,
            SamplerMatrixAction::StepFilterAttackMs(delta) => self.edit_selected_zone(|zone| {
                let next = (zone.filter_adsr.attack_ms + delta).clamp(FILTER_MS_MIN, FILTER_MS_MAX);
                zone.filter_adsr.attack_ms = next;
                Ok(())
            })?,
            SamplerMatrixAction::StepFilterDecayMs(delta) => self.edit_selected_zone(|zone| {
                let next = (zone.filter_adsr.decay_ms + delta).clamp(FILTER_MS_MIN, FILTER_MS_MAX);
                zone.filter_adsr.decay_ms = next;
                Ok(())
            })?,
            SamplerMatrixAction::StepFilterSustain(delta) => self.edit_selected_zone(|zone| {
                zone.filter_adsr.sustain_level =
                    (zone.filter_adsr.sustain_level + delta).clamp(0.0, 1.0);
                Ok(())
            })?,
            SamplerMatrixAction::StepFilterReleaseMs(delta) => self.edit_selected_zone(|zone| {
                let next =
                    (zone.filter_adsr.release_ms + delta).clamp(FILTER_MS_MIN, FILTER_MS_MAX);
                zone.filter_adsr.release_ms = next;
                Ok(())
            })?,
            SamplerMatrixAction::SetRoundRobinGroup { zone_id, group_id } => {
                let changed = self.edit_zone_by_id(zone_id, |zone| {
                    zone.round_robin = group_id.map(|g| RoundRobinConfig {
                        group_id: g,
                        slot_index: 0,
                    });
                    Ok(())
                })?;
                if changed {
                    self.reindex_round_robin_slots();
                    self.status_notice = COPY_STATUS_GROUP_UPDATED.to_string();
                }
                changed
            }
            SamplerMatrixAction::SetChokeGroup {
                zone_id,
                choke_group,
            } => {
                let changed = self.edit_zone_by_id(zone_id, |zone| {
                    zone.choke_group = choke_group;
                    Ok(())
                })?;
                if changed {
                    self.status_notice = COPY_STATUS_GROUP_UPDATED.to_string();
                }
                changed
            }
            SamplerMatrixAction::CycleRoundRobinGroup => {
                let Some(zone_id) = self.selected_zone_id else {
                    self.status_notice = COPY_EMPTY_SELECTION_HINT.to_string();
                    return Ok(false);
                };
                let next_group =
                    self.selected_zone()
                        .and_then(|z| z.round_robin)
                        .map_or(Some(1), |cfg| {
                            if cfg.group_id >= MAX_ROUND_ROBIN_GROUP {
                                None
                            } else {
                                Some(cfg.group_id + 1)
                            }
                        });
                let changed = self.edit_zone_by_id(zone_id, |zone| {
                    zone.round_robin = next_group.map(|g| RoundRobinConfig {
                        group_id: g,
                        slot_index: 0,
                    });
                    Ok(())
                })?;
                if changed {
                    self.reindex_round_robin_slots();
                    self.status_notice = COPY_STATUS_GROUP_UPDATED.to_string();
                }
                changed
            }
            SamplerMatrixAction::CycleChokeGroup => {
                let Some(zone_id) = self.selected_zone_id else {
                    self.status_notice = COPY_EMPTY_SELECTION_HINT.to_string();
                    return Ok(false);
                };
                let next_choke = self.selected_zone().and_then(|z| z.choke_group).map_or(
                    Some(ChokeGroupId(1)),
                    |cg| {
                        if cg.0 >= MAX_CHOKE_GROUP {
                            None
                        } else {
                            Some(ChokeGroupId(cg.0 + 1))
                        }
                    },
                );
                let changed = self.edit_zone_by_id(zone_id, |zone| {
                    zone.choke_group = next_choke;
                    Ok(())
                })?;
                if changed {
                    self.status_notice = COPY_STATUS_GROUP_UPDATED.to_string();
                }
                changed
            }
            SamplerMatrixAction::ResetSelectedZone => {
                let Some(zone_id) = self.selected_zone_id else {
                    self.status_notice = COPY_EMPTY_SELECTION_HINT.to_string();
                    return Ok(false);
                };
                let Some(default_zone) = adapter.default_zone_for_id(zone_id) else {
                    return Ok(false);
                };
                let snapshot = self.zones.clone();
                if let Some(slot) = self.zones.iter_mut().find(|z| z.zone_id == zone_id) {
                    *slot = default_zone;
                    self.undo_stack.push(snapshot);
                    self.redo_stack.clear();
                    self.reindex_round_robin_slots();
                    self.status_notice = COPY_STATUS_ZONE_RESET.to_string();
                    self.refresh_overlap_warning();
                    true
                } else {
                    false
                }
            }
            SamplerMatrixAction::Undo => {
                if let Some(prev) = self.undo_stack.pop() {
                    let current = std::mem::replace(&mut self.zones, prev);
                    self.redo_stack.push(current);
                    self.status_notice = COPY_STATUS_UNDONE.to_string();
                    self.refresh_overlap_warning();
                    true
                } else {
                    self.status_notice = COPY_STATUS_NO_HISTORY.to_string();
                    false
                }
            }
            SamplerMatrixAction::Redo => {
                if let Some(next) = self.redo_stack.pop() {
                    let current = std::mem::replace(&mut self.zones, next);
                    self.undo_stack.push(current);
                    self.status_notice = COPY_STATUS_REDONE.to_string();
                    self.refresh_overlap_warning();
                    true
                } else {
                    self.status_notice = COPY_STATUS_NO_HISTORY.to_string();
                    false
                }
            }
        };

        if changed {
            invalidation.notify_layout_change();
        }
        Ok(changed)
    }

    fn trigger_pad(&mut self, pad_index: u8) -> bool {
        let Some(base_zone) = self.zone_for_pad(pad_index).cloned() else {
            return false;
        };
        self.selected_pad_index = pad_index;

        let triggered_zone = if let Some(rr) = base_zone.round_robin {
            let members: Vec<SamplerZoneEntry> = self
                .zones
                .iter()
                .filter(|z| z.round_robin.is_some_and(|c| c.group_id == rr.group_id))
                .cloned()
                .collect();
            if members.is_empty() {
                base_zone
            } else {
                let cursor = self.round_robin_cursors.entry(rr.group_id).or_insert(0);
                let chosen = members[*cursor % members.len()].clone();
                *cursor = (*cursor + 1) % members.len();
                chosen
            }
        } else {
            base_zone
        };

        self.selected_zone_id = Some(triggered_zone.zone_id);
        self.last_triggered_zone_id = Some(triggered_zone.zone_id);
        self.choked_zone_ids.clear();

        if let Some(choke) = triggered_zone.choke_group {
            for zone in &self.zones {
                if zone.zone_id != triggered_zone.zone_id && zone.choke_group == Some(choke) {
                    self.choked_zone_ids.push(zone.zone_id);
                }
            }
        }

        self.status_notice =
            format_trigger_status(&triggered_zone.slice_name, self.choked_zone_ids.len());
        true
    }

    fn edit_selected_zone<F>(&mut self, mutate: F) -> Result<bool, SamplerZoneValidationError>
    where
        F: FnOnce(&mut SamplerZoneEntry) -> Result<(), SamplerZoneValidationError>,
    {
        let Some(zone_id) = self.selected_zone_id else {
            self.status_notice = COPY_EMPTY_SELECTION_HINT.to_string();
            return Ok(false);
        };
        self.edit_zone_by_id(zone_id, mutate)
    }

    fn edit_zone_by_id<F>(
        &mut self,
        zone_id: u32,
        mutate: F,
    ) -> Result<bool, SamplerZoneValidationError>
    where
        F: FnOnce(&mut SamplerZoneEntry) -> Result<(), SamplerZoneValidationError>,
    {
        let Some(idx) = self.zones.iter().position(|z| z.zone_id == zone_id) else {
            return Ok(false);
        };
        let mut candidate = self.zones[idx].clone();
        if let Err(err) = mutate(&mut candidate).and_then(|()| candidate.validate()) {
            self.validation_warning = Some(validation_error_copy(&err).to_string());
            return Err(err);
        }
        if candidate == self.zones[idx] {
            return Ok(false);
        }
        let snapshot = self.zones.clone();
        self.zones[idx] = candidate;
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
        self.status_notice = COPY_STATUS_ZONE_UPDATED.to_string();
        self.refresh_overlap_warning();
        Ok(true)
    }

    fn reindex_round_robin_slots(&mut self) {
        let mut counts: BTreeMap<u8, u8> = BTreeMap::new();
        for zone in &mut self.zones {
            if let Some(rr) = &mut zone.round_robin {
                let slot = counts.entry(rr.group_id).or_insert(0);
                rr.slot_index = *slot;
                *slot = slot.saturating_add(1);
            }
        }
    }

    fn refresh_overlap_warning(&mut self) {
        let overlaps = self.detect_overlaps();
        if let Some(first) = overlaps.first() {
            self.validation_warning = Some(format_overlap_warning(
                &first.zone_a_name,
                &first.zone_b_name,
            ));
        } else {
            self.validation_warning = None;
        }
    }
}
