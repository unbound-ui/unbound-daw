use crate::views::audition_deck_ui::copy::format_sent_notice;
use crate::views::audition_deck_ui::types::{
    AuditionDeckAction, AuditionQuantizeMode, AuditionSendTarget, DEFAULT_AUDITION_VOLUME_DB,
    DEFAULT_TARGET_LUFS, LoopHandleKind, LoopSliceRange, MAX_AUDITION_VOLUME_DB,
    MIN_AUDITION_VOLUME_DB, sanitize_unit, sanitize_volume_db,
};

#[must_use]
pub const fn audition_ui_key(name: &str) -> u64 {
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

#[must_use]
pub const fn indexed_audition_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_AUDITION_ROOT: u64 = audition_ui_key("daw_audition_deck_root");
pub const KEY_AUDITION_HEADER: u64 = audition_ui_key("daw_audition_deck_header");
pub const KEY_AUDITION_CONTROLS: u64 = audition_ui_key("daw_audition_deck_controls");
pub const KEY_AUDITION_CANVAS: u64 = audition_ui_key("daw_audition_deck_canvas");
pub const KEY_AUDITION_FOOTER: u64 = audition_ui_key("daw_audition_deck_footer");

pub const KEY_AUDITION_PLAY_BTN: u64 = audition_ui_key("daw_audition_play_btn");
pub const KEY_AUDITION_STOP_BTN: u64 = audition_ui_key("daw_audition_stop_btn");
pub const KEY_AUDITION_AUTO_BTN: u64 = audition_ui_key("daw_audition_auto_btn");
pub const KEY_AUDITION_LOOP_BTN: u64 = audition_ui_key("daw_audition_loop_btn");
pub const KEY_AUDITION_SYNC_BPM_BTN: u64 = audition_ui_key("daw_audition_sync_bpm_btn");
pub const KEY_AUDITION_SYNC_KEY_BTN: u64 = audition_ui_key("daw_audition_sync_key_btn");
pub const KEY_AUDITION_LOUDNESS_BTN: u64 = audition_ui_key("daw_audition_loudness_btn");
pub const KEY_AUDITION_RESET_LOOP_BTN: u64 = audition_ui_key("daw_audition_reset_loop_btn");
pub const KEY_AUDITION_VOL_DOWN_BTN: u64 = audition_ui_key("daw_audition_vol_down_btn");
pub const KEY_AUDITION_VOL_UP_BTN: u64 = audition_ui_key("daw_audition_vol_up_btn");
pub const KEY_AUDITION_QUANTIZE_BASE: u64 = audition_ui_key("daw_audition_quantize_base");
pub const KEY_AUDITION_SEND_TRACK_BTN: u64 = audition_ui_key("daw_audition_send_track_btn");
pub const KEY_AUDITION_SEND_SAMPLER_BTN: u64 = audition_ui_key("daw_audition_send_sampler_btn");

#[derive(Debug, Clone, PartialEq)]
pub struct AuditionDeckState {
    pub active_sample_name: Option<String>,
    pub waveform_peaks: Vec<(f32, f32)>,
    pub beat_positions_norm: Vec<f32>,
    pub transient_positions_norm: Vec<f32>,
    pub is_playing: bool,
    pub waiting_for_bar: bool,
    pub playhead_norm: f32,
    pub loop_enabled: bool,
    pub sync_bpm_enabled: bool,
    pub sync_key_enabled: bool,
    pub loudness_match_enabled: bool,
    pub volume_db: f32,
    pub quantize_label: String,
    pub peak_meter_l: f32,
    pub peak_meter_r: f32,
    pub drag_to_track_active: bool,
    pub drag_target_hint: Option<String>,
    pub auto_audition_enabled: bool,
    pub quantize_mode: AuditionQuantizeMode,
    pub loop_range: LoopSliceRange,
    pub active_drag_handle: Option<LoopHandleKind>,
    pub selected_transient_index: Option<usize>,
    pub source_bpm: Option<f32>,
    pub host_bpm: f32,
    pub source_key_label: Option<String>,
    pub host_key_label: String,
    pub loudness_lufs: Option<f32>,
    pub target_lufs: f32,
    pub send_target: AuditionSendTarget,
    pub last_sent_notice: Option<String>,
    pub bar_pulse_phase: f32,
}

impl Default for AuditionDeckState {
    fn default() -> Self {
        Self::new_empty()
    }
}

impl AuditionDeckState {
    #[must_use]
    pub fn new_empty() -> Self {
        let quantize_mode = AuditionQuantizeMode::OneBeat;
        Self {
            active_sample_name: None,
            waveform_peaks: Vec::new(),
            beat_positions_norm: Vec::new(),
            transient_positions_norm: Vec::new(),
            is_playing: false,
            waiting_for_bar: false,
            playhead_norm: 0.0,
            loop_enabled: true,
            sync_bpm_enabled: true,
            sync_key_enabled: false,
            loudness_match_enabled: true,
            volume_db: DEFAULT_AUDITION_VOLUME_DB,
            quantize_label: quantize_mode.label().to_string(),
            peak_meter_l: 0.0,
            peak_meter_r: 0.0,
            drag_to_track_active: false,
            drag_target_hint: None,
            auto_audition_enabled: true,
            quantize_mode,
            loop_range: LoopSliceRange::default(),
            active_drag_handle: None,
            selected_transient_index: None,
            source_bpm: None,
            host_bpm: 120.0,
            source_key_label: None,
            host_key_label: "C大调".to_string(),
            loudness_lufs: None,
            target_lufs: DEFAULT_TARGET_LUFS,
            send_target: AuditionSendTarget::AudioTrack,
            last_sent_notice: None,
            bar_pulse_phase: 0.0,
        }
    }

    #[must_use]
    pub fn new_full_load_sample() -> Self {
        let peak_count = 512usize;
        let mut peaks = Vec::with_capacity(peak_count);
        for i in 0..peak_count {
            let phase = (i as f32) / (peak_count as f32);
            let beat_env = 1.0 - ((phase * 16.0).fract() * 0.72);
            let carrier = (phase * 48.0 * core::f32::consts::TAU).sin().abs();
            let amp = (0.14 + 0.78 * beat_env * (0.45 + 0.55 * carrier)).clamp(0.05, 0.96);
            peaks.push((-amp * 0.92, amp));
        }

        let beat_positions_norm = (0..16).map(|i| (i as f32) / 16.0).collect();
        let transient_positions_norm = (0..12).map(|i| 0.04 + (i as f32) * 0.08).collect();
        let quantize_mode = AuditionQuantizeMode::OneBar;

        Self {
            active_sample_name: Some("复古碎拍鼓组_124拍_A小调.wav".to_string()),
            waveform_peaks: peaks,
            beat_positions_norm,
            transient_positions_norm,
            is_playing: true,
            waiting_for_bar: false,
            playhead_norm: 0.36,
            loop_enabled: true,
            sync_bpm_enabled: true,
            sync_key_enabled: true,
            loudness_match_enabled: true,
            volume_db: -2.5,
            quantize_label: quantize_mode.label().to_string(),
            peak_meter_l: 0.74,
            peak_meter_r: 0.69,
            drag_to_track_active: true,
            drag_target_hint: Some("目标音轨：鼓组总线 · 自动匹配 128 拍/分".to_string()),
            auto_audition_enabled: true,
            quantize_mode,
            loop_range: LoopSliceRange::new(0.125, 0.75),
            active_drag_handle: None,
            selected_transient_index: Some(3),
            source_bpm: Some(124.0),
            host_bpm: 128.0,
            source_key_label: Some("A小调".to_string()),
            host_key_label: "C大调".to_string(),
            loudness_lufs: Some(-11.6),
            target_lufs: DEFAULT_TARGET_LUFS,
            send_target: AuditionSendTarget::AudioTrack,
            last_sent_notice: None,
            bar_pulse_phase: 0.5,
        }
    }

    #[must_use]
    pub fn loudness_gain_compensation_db(&self) -> f32 {
        if !self.loudness_match_enabled {
            return 0.0;
        }
        match self.loudness_lufs {
            Some(src) if src.is_finite() && self.target_lufs.is_finite() => {
                (self.target_lufs - src).clamp(-18.0, 18.0)
            }
            _ => 0.0,
        }
    }

    #[must_use]
    pub fn volume_norm(&self) -> f32 {
        let clamped = sanitize_volume_db(self.volume_db);
        ((clamped - MIN_AUDITION_VOLUME_DB) / (MAX_AUDITION_VOLUME_DB - MIN_AUDITION_VOLUME_DB))
            .clamp(0.0, 1.0)
    }

    pub fn set_volume_from_norm(&mut self, norm: f32) -> bool {
        let t = sanitize_unit(norm);
        let db = MIN_AUDITION_VOLUME_DB + t * (MAX_AUDITION_VOLUME_DB - MIN_AUDITION_VOLUME_DB);
        self.apply_action(AuditionDeckAction::SetVolumeDb(db))
    }

    pub fn apply_action(&mut self, action: AuditionDeckAction) -> bool {
        match action {
            AuditionDeckAction::TogglePlay => {
                if self.is_playing || self.waiting_for_bar {
                    self.is_playing = false;
                    self.waiting_for_bar = false;
                } else if self.quantize_mode == AuditionQuantizeMode::OneBar {
                    self.waiting_for_bar = true;
                    self.is_playing = true;
                } else {
                    self.waiting_for_bar = false;
                    self.is_playing = true;
                }
                true
            }
            AuditionDeckAction::Stop => {
                let changed = self.is_playing
                    || self.waiting_for_bar
                    || (self.playhead_norm - self.loop_range.start_norm).abs() > 1e-4;
                self.is_playing = false;
                self.waiting_for_bar = false;
                self.playhead_norm = self.loop_range.start_norm;
                self.peak_meter_l = 0.0;
                self.peak_meter_r = 0.0;
                changed
            }
            AuditionDeckAction::ToggleAutoAudition => {
                self.auto_audition_enabled = !self.auto_audition_enabled;
                true
            }
            AuditionDeckAction::ToggleLoop => {
                self.loop_enabled = !self.loop_enabled;
                true
            }
            AuditionDeckAction::ToggleSyncBpm => {
                self.sync_bpm_enabled = !self.sync_bpm_enabled;
                true
            }
            AuditionDeckAction::ToggleSyncKey => {
                self.sync_key_enabled = !self.sync_key_enabled;
                true
            }
            AuditionDeckAction::ToggleLoudnessMatch => {
                self.loudness_match_enabled = !self.loudness_match_enabled;
                true
            }
            AuditionDeckAction::SetVolumeDb(db) => {
                let next = sanitize_volume_db(db);
                let changed = (self.volume_db - next).abs() > 1e-4;
                self.volume_db = next;
                changed
            }
            AuditionDeckAction::AdjustVolumeDb(delta) => {
                let next = sanitize_volume_db(self.volume_db + delta);
                let changed = (self.volume_db - next).abs() > 1e-4;
                self.volume_db = next;
                changed
            }
            AuditionDeckAction::SetQuantizeMode(mode) => {
                let changed = self.quantize_mode != mode || self.quantize_label != mode.label();
                self.quantize_mode = mode;
                self.quantize_label = mode.label().to_string();
                changed
            }
            AuditionDeckAction::CycleQuantizeMode => {
                let next = self.quantize_mode.next();
                self.quantize_mode = next;
                self.quantize_label = next.label().to_string();
                true
            }
            AuditionDeckAction::SeekPlayhead(norm) => {
                let next = sanitize_unit(norm);
                let changed = (self.playhead_norm - next).abs() > 1e-4;
                self.playhead_norm = next;
                changed
            }
            AuditionDeckAction::BeginLoopHandleDrag(handle) => {
                let changed = self.active_drag_handle != Some(handle);
                self.active_drag_handle = Some(handle);
                changed
            }
            AuditionDeckAction::UpdateLoopHandleDrag(norm) => {
                if let Some(handle) = self.active_drag_handle {
                    let next = self.loop_range.with_handle_moved(handle, norm);
                    let changed = next != self.loop_range;
                    self.loop_range = next;
                    if self.loop_enabled {
                        self.playhead_norm = self
                            .playhead_norm
                            .clamp(self.loop_range.start_norm, self.loop_range.end_norm);
                    }
                    changed
                } else {
                    false
                }
            }
            AuditionDeckAction::EndLoopHandleDrag => self.active_drag_handle.take().is_some(),
            AuditionDeckAction::ResetLoopRange => {
                let default_range = LoopSliceRange::default();
                let changed = self.loop_range != default_range;
                self.loop_range = default_range;
                changed
            }
            AuditionDeckAction::SelectTransient(idx) => {
                if let Some(&pos) = self.transient_positions_norm.get(idx) {
                    self.selected_transient_index = Some(idx);
                    self.playhead_norm = sanitize_unit(pos);
                    true
                } else {
                    false
                }
            }
            AuditionDeckAction::SendToAudioTrack => {
                self.send_target = AuditionSendTarget::AudioTrack;
                self.last_sent_notice = Some(format_sent_notice(
                    AuditionSendTarget::AudioTrack.label(),
                    self.active_sample_name.as_deref(),
                ));
                true
            }
            AuditionDeckAction::SendToSampler => {
                self.send_target = AuditionSendTarget::Sampler;
                self.last_sent_notice = Some(format_sent_notice(
                    AuditionSendTarget::Sampler.label(),
                    self.active_sample_name.as_deref(),
                ));
                true
            }
            AuditionDeckAction::BeginDragToTrack(hint) => {
                self.drag_to_track_active = true;
                self.drag_target_hint = hint;
                true
            }
            AuditionDeckAction::EndDragToTrack => {
                let changed = self.drag_to_track_active || self.drag_target_hint.is_some();
                self.drag_to_track_active = false;
                self.drag_target_hint = None;
                changed
            }
        }
    }
}
