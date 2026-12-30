use std::collections::BTreeSet;

use unbound_ui::math::Rect;

use crate::views::keyzone_mapper_ui::copy::{
    COPY_LABEL_DEMO_KS_LEGATO, COPY_LABEL_DEMO_KS_PIZZ, COPY_LABEL_DEMO_KS_STACCATO,
    COPY_LABEL_DEMO_KS_SUSTAIN, COPY_LABEL_DEMO_ZONE_BASS, COPY_LABEL_DEMO_ZONE_BRIGHT,
    COPY_LABEL_DEMO_ZONE_MAIN, COPY_LABEL_DEMO_ZONE_REL, COPY_LABEL_DEMO_ZONE_WARM,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const KEYZONE_MAPPER_MAX_PRIMITIVES: usize = 1300;
pub const TOOLBAR_PRIMITIVE_BUDGET: usize = 140;
pub const MATRIX_PRIMITIVE_BUDGET: usize = 860;
pub const KEYBOARD_PRIMITIVE_BUDGET: usize = 260;
pub const MAX_VISIBLE_ZONE_TILES: usize = 96;
pub const MAX_KEYSWITCH_CHIPS: usize = 8;
pub const DEFAULT_VISIBLE_LOW_KEY: u8 = 21;
pub const DEFAULT_VISIBLE_HIGH_KEY: u8 = 108;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneEdgeHandle {
    LeftKey,
    RightKey,
    LowVelocity,
    HighVelocity,
    BodyMove,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyzoneTileVm {
    pub zone_id: u64,
    pub label_zh: String,
    pub root_key: u8,
    pub low_key: u8,
    pub high_key: u8,
    pub low_vel: u8,
    pub high_vel: u8,
    pub round_robin_group: u8,
    pub round_robin_index: u8,
    pub is_release_trigger: bool,
    pub tune_cents: i16,
    pub selected: bool,
    pub active_sounding: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyswitchChipVm {
    pub group_id: u8,
    pub name_zh: String,
    pub trigger_key: u8,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyzoneMapperUiState {
    pub theme_id: DawThemeId,
    pub visible_low_key: u8,
    pub visible_high_key: u8,
    pub active_keyswitch_group: Option<u8>,
    pub keyswitch_chips: Vec<KeyswitchChipVm>,
    pub zones: Vec<KeyzoneTileVm>,
    pub selected_zone_ids: BTreeSet<u64>,
    pub active_midi_keys_lo: u64,
    pub active_midi_keys_hi: u64,
    pub filter_rr_group: Option<u8>,
    pub show_release_layer: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KeyzoneMapperAction {
    SelectZone {
        zone_id: u64,
        additive: bool,
    },
    ResizeZoneEdge {
        zone_id: u64,
        edge: ZoneEdgeHandle,
        target_key: u8,
        target_vel: u8,
    },
    SetZoneRootKey {
        zone_id: u64,
        root_key: u8,
    },
    AutoFillSelectedGroup,
    BatchAdjustTuneCents(i16),
    SelectKeyswitchGroup(Option<u8>),
    FilterRoundRobinGroup(Option<u8>),
    ToggleReleaseLayer(bool),
    AuditionMidiKey {
        midi_key: u8,
        velocity: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyzoneMapperRenderStats {
    pub total_primitives: usize,
    pub keyboard_primitives: usize,
    pub matrix_primitives: usize,
    pub toolbar_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyzoneMapperLayout {
    pub outer: Rect,
    pub toolbar: Rect,
    pub axis_left: Rect,
    pub matrix: Rect,
    pub keyboard: Rect,
    pub btn_auto_fill: Rect,
    pub btn_tune_down: Rect,
    pub btn_tune_up: Rect,
    pub btn_release_layer: Rect,
    pub btn_rr_all: Rect,
    pub btn_ks_all: Rect,
}

impl KeyzoneMapperLayout {
    #[must_use]
    pub fn compute(width_px: f32, height_px: f32) -> Self {
        let w = if width_px.is_finite() {
            width_px.max(480.0)
        } else {
            1024.0
        };
        let h = if height_px.is_finite() {
            height_px.max(260.0)
        } else {
            420.0
        };
        let pad = 10.0_f32;
        let gap = 8.0_f32;
        let toolbar_h = 56.0_f32;
        let keyboard_h = (h * 0.22).clamp(64.0, 108.0);
        let axis_w = 34.0_f32;

        let inner_x = pad;
        let inner_w = (w - pad * 2.0).max(420.0);
        let toolbar = Rect::new(inner_x, pad, inner_w, toolbar_h);

        let matrix_y = toolbar.origin.y + toolbar.size.y + gap;
        let matrix_h = (h - pad * 2.0 - toolbar_h - keyboard_h - gap * 2.0).max(110.0);
        let axis_left = Rect::new(inner_x, matrix_y, axis_w, matrix_h);
        let matrix = Rect::new(inner_x + axis_w, matrix_y, inner_w - axis_w, matrix_h);

        let keyboard_y = matrix.origin.y + matrix.size.y + gap;
        let keyboard = Rect::new(inner_x + axis_w, keyboard_y, inner_w - axis_w, keyboard_h);

        let right_x = toolbar.origin.x + toolbar.size.x - 8.0;
        let btn_y = toolbar.origin.y + 6.0;
        let btn_h = 20.0_f32;
        let btn_gap = 6.0_f32;

        let btn_release_layer = Rect::new(right_x - 82.0, btn_y, 82.0, btn_h);
        let btn_tune_up = Rect::new(
            btn_release_layer.origin.x - btn_gap - 54.0,
            btn_y,
            54.0,
            btn_h,
        );
        let btn_tune_down = Rect::new(btn_tune_up.origin.x - btn_gap - 54.0, btn_y, 54.0, btn_h);
        let btn_auto_fill = Rect::new(btn_tune_down.origin.x - btn_gap - 88.0, btn_y, 88.0, btn_h);

        let row2_y = toolbar.origin.y + 30.0;
        let btn_ks_all = Rect::new(toolbar.origin.x + 8.0, row2_y, 70.0, 20.0);
        let btn_rr_all = Rect::new(right_x - 74.0, row2_y, 74.0, 20.0);

        Self {
            outer: Rect::new(0.0, 0.0, w, h),
            toolbar,
            axis_left,
            matrix,
            keyboard,
            btn_auto_fill,
            btn_tune_down,
            btn_tune_up,
            btn_release_layer,
            btn_rr_all,
            btn_ks_all,
        }
    }

    #[must_use]
    pub fn keyswitch_chip_rect(&self, index: usize) -> Rect {
        let start_x = self.btn_ks_all.origin.x + self.btn_ks_all.size.x + 6.0;
        let y = self.btn_ks_all.origin.y;
        let chip_w = 60.0_f32;
        let gap = 4.0_f32;
        Rect::new(start_x + (index as f32) * (chip_w + gap), y, chip_w, 20.0)
    }

    #[must_use]
    pub fn rr_legend_chip_rect(&self, rr_group: u8) -> Rect {
        let right_edge = self.btn_rr_all.origin.x - 6.0;
        let chip_w = 42.0_f32;
        let gap = 4.0_f32;
        let offset_from_right = (4usize.saturating_sub(usize::from(rr_group))) as f32;
        Rect::new(
            right_edge - offset_from_right * (chip_w + gap),
            self.btn_rr_all.origin.y,
            chip_w,
            20.0,
        )
    }
}

impl Default for KeyzoneMapperUiState {
    fn default() -> Self {
        Self::new_demo_state(DawThemeId::Dark)
    }
}

impl KeyzoneMapperUiState {
    #[must_use]
    pub fn new_demo_state(theme_id: DawThemeId) -> Self {
        let keyswitch_chips = vec![
            KeyswitchChipVm {
                group_id: 0,
                name_zh: COPY_LABEL_DEMO_KS_SUSTAIN.to_string(),
                trigger_key: 24,
                active: true,
            },
            KeyswitchChipVm {
                group_id: 1,
                name_zh: COPY_LABEL_DEMO_KS_STACCATO.to_string(),
                trigger_key: 25,
                active: false,
            },
            KeyswitchChipVm {
                group_id: 2,
                name_zh: COPY_LABEL_DEMO_KS_LEGATO.to_string(),
                trigger_key: 26,
                active: false,
            },
            KeyswitchChipVm {
                group_id: 3,
                name_zh: COPY_LABEL_DEMO_KS_PIZZ.to_string(),
                trigger_key: 27,
                active: false,
            },
        ];

        let mut zones = Vec::new();
        let mut next_id = 1u64;
        let pitch_ranges = [
            (28u8, 44u8, 36u8, COPY_LABEL_DEMO_ZONE_BASS),
            (45u8, 60u8, 52u8, COPY_LABEL_DEMO_ZONE_WARM),
            (61u8, 76u8, 69u8, COPY_LABEL_DEMO_ZONE_MAIN),
            (77u8, 96u8, 84u8, COPY_LABEL_DEMO_ZONE_BRIGHT),
        ];
        let vel_layers = [(0u8, 44u8), (45u8, 89u8), (90u8, 127u8)];

        for (p_idx, &(lo_k, hi_k, root_k, label)) in pitch_ranges.iter().enumerate() {
            for (v_idx, &(lo_v, hi_v)) in vel_layers.iter().enumerate() {
                let rr = ((p_idx + v_idx) % 3) as u8;
                zones.push(KeyzoneTileVm {
                    zone_id: next_id,
                    label_zh: label.to_string(),
                    root_key: root_k,
                    low_key: lo_k,
                    high_key: hi_k,
                    low_vel: lo_v,
                    high_vel: hi_v,
                    round_robin_group: rr,
                    round_robin_index: v_idx as u8,
                    is_release_trigger: false,
                    tune_cents: if v_idx == 2 { 2 } else { 0 },
                    selected: next_id == 6,
                    active_sounding: next_id == 6 || next_id == 9,
                });
                next_id += 1;
            }
        }

        zones.push(KeyzoneTileVm {
            zone_id: next_id,
            label_zh: COPY_LABEL_DEMO_ZONE_REL.to_string(),
            root_key: 60,
            low_key: 36,
            high_key: 88,
            low_vel: 0,
            high_vel: 36,
            round_robin_group: 3,
            round_robin_index: 0,
            is_release_trigger: true,
            tune_cents: 0,
            selected: false,
            active_sounding: false,
        });

        let mut selected = BTreeSet::new();
        selected.insert(6);

        let mut state = Self {
            theme_id,
            visible_low_key: DEFAULT_VISIBLE_LOW_KEY,
            visible_high_key: DEFAULT_VISIBLE_HIGH_KEY,
            active_keyswitch_group: Some(0),
            keyswitch_chips,
            zones,
            selected_zone_ids: selected,
            active_midi_keys_lo: 0,
            active_midi_keys_hi: 0,
            filter_rr_group: None,
            show_release_layer: true,
        };
        state.set_midi_key_active(60, true);
        state.set_midi_key_active(64, true);
        state.set_midi_key_active(67, true);
        state
    }

    #[must_use]
    pub fn new_full_load_state(theme_id: DawThemeId) -> Self {
        let mut keyswitch_chips = Vec::with_capacity(MAX_KEYSWITCH_CHIPS);
        for i in 0..MAX_KEYSWITCH_CHIPS {
            keyswitch_chips.push(KeyswitchChipVm {
                group_id: i as u8,
                name_zh: match i % 4 {
                    0 => COPY_LABEL_DEMO_KS_SUSTAIN,
                    1 => COPY_LABEL_DEMO_KS_STACCATO,
                    2 => COPY_LABEL_DEMO_KS_LEGATO,
                    _ => COPY_LABEL_DEMO_KS_PIZZ,
                }
                .to_string(),
                trigger_key: 21 + i as u8,
                active: i == 0,
            });
        }

        let mut zones = Vec::with_capacity(MAX_VISIBLE_ZONE_TILES);
        let cols = 16usize;
        let rows = 6usize;
        let key_span = DEFAULT_VISIBLE_HIGH_KEY - DEFAULT_VISIBLE_LOW_KEY + 1;
        for r in 0..rows {
            let low_vel = ((r * 128) / rows) as u8;
            let high_vel = ((((r + 1) * 128) / rows).saturating_sub(1)).min(127) as u8;
            for c in 0..cols {
                let id = (r * cols + c + 1) as u64;
                let low_key = DEFAULT_VISIBLE_LOW_KEY + ((c * usize::from(key_span)) / cols) as u8;
                let high_key = DEFAULT_VISIBLE_LOW_KEY
                    + ((((c + 1) * usize::from(key_span)) / cols).saturating_sub(1)) as u8;
                let root_key = low_key.saturating_add(high_key.saturating_sub(low_key) / 2);
                zones.push(KeyzoneTileVm {
                    zone_id: id,
                    label_zh: format!("层{}-{}", r + 1, c + 1),
                    root_key,
                    low_key,
                    high_key: high_key.max(low_key),
                    low_vel,
                    high_vel: high_vel.max(low_vel),
                    round_robin_group: ((r + c) % 4) as u8,
                    round_robin_index: (c % 4) as u8,
                    is_release_trigger: r == 0 && c % 4 == 0,
                    tune_cents: ((c as i16) % 5) - 2,
                    selected: id == 1 || id == 2,
                    active_sounding: id.is_multiple_of(13),
                });
            }
        }

        let mut selected = BTreeSet::new();
        selected.insert(1);
        selected.insert(2);

        let mut state = Self {
            theme_id,
            visible_low_key: DEFAULT_VISIBLE_LOW_KEY,
            visible_high_key: DEFAULT_VISIBLE_HIGH_KEY,
            active_keyswitch_group: Some(0),
            keyswitch_chips,
            zones,
            selected_zone_ids: selected,
            active_midi_keys_lo: 0,
            active_midi_keys_hi: 0,
            filter_rr_group: None,
            show_release_layer: true,
        };
        for k in [36u8, 48, 60, 64, 67, 72, 84] {
            state.set_midi_key_active(k, true);
        }
        state
    }

    #[must_use]
    pub const fn is_midi_key_active(&self, midi_key: u8) -> bool {
        if midi_key < 64 {
            (self.active_midi_keys_lo & (1u64 << midi_key)) != 0
        } else if midi_key < 128 {
            (self.active_midi_keys_hi & (1u64 << (midi_key - 64))) != 0
        } else {
            false
        }
    }

    pub fn set_midi_key_active(&mut self, midi_key: u8, active: bool) {
        if midi_key < 64 {
            let bit = 1u64 << midi_key;
            if active {
                self.active_midi_keys_lo |= bit;
            } else {
                self.active_midi_keys_lo &= !bit;
            }
        } else if midi_key < 128 {
            let bit = 1u64 << (midi_key - 64);
            if active {
                self.active_midi_keys_hi |= bit;
            } else {
                self.active_midi_keys_hi &= !bit;
            }
        }
    }

    #[must_use]
    pub fn keyswitch_for_key(&self, midi_key: u8) -> Option<&KeyswitchChipVm> {
        self.keyswitch_chips
            .iter()
            .find(|chip| chip.trigger_key == midi_key)
    }

    #[must_use]
    pub fn visible_zones(&self) -> Vec<&KeyzoneTileVm> {
        self.zones
            .iter()
            .filter(|z| {
                if !self.show_release_layer && z.is_release_trigger {
                    return false;
                }
                if let Some(rr) = self.filter_rr_group
                    && z.round_robin_group != rr
                {
                    return false;
                }
                z.high_key >= self.visible_low_key && z.low_key <= self.visible_high_key
            })
            .take(MAX_VISIBLE_ZONE_TILES)
            .collect()
    }

    #[must_use]
    pub fn selected_average_tune_cents(&self) -> i16 {
        let mut sum: i64 = 0;
        let mut count: i64 = 0;
        for z in &self.zones {
            if self.selected_zone_ids.contains(&z.zone_id) {
                sum += i64::from(z.tune_cents);
                count += 1;
            }
        }
        if count == 0 {
            0
        } else {
            (sum / count).clamp(-100, 100) as i16
        }
    }

    pub fn sync_selected_flags(&mut self) {
        for z in &mut self.zones {
            z.selected = self.selected_zone_ids.contains(&z.zone_id);
        }
    }

    pub fn apply_action(&mut self, action: KeyzoneMapperAction) -> bool {
        match action {
            KeyzoneMapperAction::SelectZone { zone_id, additive } => {
                if !self.zones.iter().any(|z| z.zone_id == zone_id) {
                    return false;
                }
                if additive {
                    if !self.selected_zone_ids.insert(zone_id) {
                        self.selected_zone_ids.remove(&zone_id);
                    }
                } else {
                    self.selected_zone_ids.clear();
                    self.selected_zone_ids.insert(zone_id);
                }
                self.sync_selected_flags();
                true
            }
            KeyzoneMapperAction::ResizeZoneEdge {
                zone_id,
                edge,
                target_key,
                target_vel,
            } => {
                let Some(zone) = self.zones.iter_mut().find(|z| z.zone_id == zone_id) else {
                    return false;
                };
                let k = target_key.min(127);
                let v = target_vel.min(127);
                match edge {
                    ZoneEdgeHandle::LeftKey => {
                        zone.low_key = k.min(zone.high_key);
                    }
                    ZoneEdgeHandle::RightKey => {
                        zone.high_key = k.max(zone.low_key);
                    }
                    ZoneEdgeHandle::LowVelocity => {
                        zone.low_vel = v.min(zone.high_vel);
                    }
                    ZoneEdgeHandle::HighVelocity => {
                        zone.high_vel = v.max(zone.low_vel);
                    }
                    ZoneEdgeHandle::BodyMove => {
                        let key_span = zone.high_key.saturating_sub(zone.low_key);
                        let new_low = k.min(127u8.saturating_sub(key_span));
                        zone.low_key = new_low;
                        zone.high_key = new_low.saturating_add(key_span);
                    }
                }
                true
            }
            KeyzoneMapperAction::SetZoneRootKey { zone_id, root_key } => {
                let Some(zone) = self.zones.iter_mut().find(|z| z.zone_id == zone_id) else {
                    return false;
                };
                zone.root_key = root_key.min(127);
                true
            }
            KeyzoneMapperAction::AutoFillSelectedGroup => self.auto_fill_visible_zones() > 0,
            KeyzoneMapperAction::BatchAdjustTuneCents(delta) => {
                self.batch_adjust_tune_cents(delta) > 0
            }
            KeyzoneMapperAction::SelectKeyswitchGroup(group_id) => {
                self.active_keyswitch_group = group_id;
                for chip in &mut self.keyswitch_chips {
                    chip.active = group_id == Some(chip.group_id);
                }
                true
            }
            KeyzoneMapperAction::FilterRoundRobinGroup(rr) => {
                self.filter_rr_group = rr;
                true
            }
            KeyzoneMapperAction::ToggleReleaseLayer(show) => {
                self.show_release_layer = show;
                true
            }
            KeyzoneMapperAction::AuditionMidiKey { midi_key, .. } => {
                let k = midi_key.min(127);
                self.set_midi_key_active(k, true);
                true
            }
        }
    }

    pub fn batch_adjust_tune_cents(&mut self, delta_cents: i16) -> usize {
        let mut updated = 0usize;
        for zone in &mut self.zones {
            if self.selected_zone_ids.contains(&zone.zone_id) {
                zone.tune_cents = zone.tune_cents.saturating_add(delta_cents).clamp(-100, 100);
                updated += 1;
            }
        }
        updated
    }

    pub fn auto_fill_visible_zones(&mut self) -> usize {
        let mut band_indices: Vec<usize> = self
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| {
                !z.is_release_trigger
                    && self
                        .filter_rr_group
                        .is_none_or(|rr| z.round_robin_group == rr)
            })
            .map(|(idx, _)| idx)
            .collect();

        if band_indices.is_empty() {
            return 0;
        }

        band_indices.sort_by_key(|&idx| (self.zones[idx].low_vel, self.zones[idx].root_key));

        let mut bands: Vec<Vec<usize>> = Vec::new();
        for idx in band_indices {
            let lv = self.zones[idx].low_vel;
            if let Some(last_band) = bands.last_mut()
                && let Some(&first_idx) = last_band.first()
                && self.zones[first_idx].low_vel == lv
            {
                last_band.push(idx);
                continue;
            }
            bands.push(vec![idx]);
        }

        let min_k = self.visible_low_key.min(self.visible_high_key);
        let max_k = self.visible_high_key.max(self.visible_low_key);
        let mut updated = 0usize;

        for band in bands {
            if band.len() == 1 {
                let z = &mut self.zones[band[0]];
                z.low_key = min_k;
                z.high_key = max_k;
                updated += 1;
                continue;
            }
            for pos in 0..band.len() {
                let curr_idx = band[pos];
                let curr_root = self.zones[curr_idx].root_key;
                let low_key = if pos == 0 {
                    min_k
                } else {
                    let prev_root = self.zones[band[pos - 1]].root_key;
                    prev_root
                        .saturating_add(curr_root.saturating_sub(prev_root) / 2)
                        .saturating_add(1)
                };
                let high_key = if pos + 1 == band.len() {
                    max_k
                } else {
                    let next_root = self.zones[band[pos + 1]].root_key;
                    curr_root.saturating_add(next_root.saturating_sub(curr_root) / 2)
                };
                let z = &mut self.zones[curr_idx];
                z.low_key = low_key.min(high_key).max(min_k);
                z.high_key = high_key.max(z.low_key).min(max_k);
                updated += 1;
            }
        }
        updated
    }
}
