use crate::views::podcast_dialogue_ui::copy;
use crate::views::studio_theme::ssot::DawThemeId;

pub const PODCAST_DIALOGUE_MAX_PRIMITIVES: usize = 1300;
pub const MAX_RENDERED_SPEAKERS: usize = 8;
pub const MAX_RENDERED_VAD_RIBBONS: usize = 64;
pub const MAX_RENDERED_TRIM_CANDIDATES: usize = 32;
pub const MAX_RENDERED_DUCKING_POINTS: usize = 128;
pub const MIN_DUCKING_DEPTH_DB: f64 = -24.0;
pub const MAX_DUCKING_DEPTH_DB: f64 = -3.0;
pub const DEFAULT_VIEWPORT_DURATION_MS: u64 = 120_000;

pub type Point = unbound_ui::math::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SpeakerRoleKind {
    #[default]
    Host,
    CoHost,
    Guest,
    Narrator,
    MusicBed,
    Sfx,
}

impl SpeakerRoleKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Host => copy::LABEL_ROLE_HOST,
            Self::CoHost => copy::LABEL_ROLE_CO_HOST,
            Self::Guest => copy::LABEL_ROLE_GUEST,
            Self::Narrator => copy::LABEL_ROLE_NARRATOR,
            Self::MusicBed => copy::LABEL_ROLE_MUSIC_BED,
            Self::Sfx => copy::LABEL_ROLE_SFX,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerLaneVm {
    pub track_id: String,
    pub display_name: String,
    pub role: SpeakerRoleKind,
    pub color_slot: u8,
    pub selected: bool,
    pub dugan_gain_db: f64,
    pub level_dbfs: f64,
    pub speaking_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceActivityRibbonVm {
    pub speaker_index: usize,
    pub start_ms: u64,
    pub end_ms: u64,
    pub confidence: f32,
    pub peak_dbfs: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimPreviewIntervalVm {
    pub start_ms: u64,
    pub end_ms: u64,
    pub saved_ms: u64,
    pub exempt: bool,
    pub mean_energy_dbfs: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckingPointVm {
    pub time_ms: u64,
    pub total_duck_db: f64,
    pub voice_band_duck_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PodcastDialogueAction {
    SelectSpeakerTrack { track_id: String },
    ToggleTrimCandidateExempt { index: usize },
    ApplyOneClickSilenceTrim,
    UndoSilenceTrimPreview,
    UpdateDuckingDepthDb { depth_db: f64 },
    SeekPlayheadMs { position_ms: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PodcastDialogueViewState {
    pub speakers: Vec<SpeakerLaneVm>,
    pub vad_ribbons: Vec<VoiceActivityRibbonVm>,
    pub trim_candidates: Vec<TrimPreviewIntervalVm>,
    pub ducking_envelope_points: Vec<DuckingPointVm>,
    pub show_trim_preview: bool,
    pub show_ducking_overlay: bool,
    pub total_saved_ms: u64,
    pub playhead_ms: u64,
    pub viewport_duration_ms: u64,
}

impl Default for PodcastDialogueViewState {
    fn default() -> Self {
        Self::studio_showcase()
    }
}

impl PodcastDialogueViewState {
    #[must_use]
    pub fn studio_showcase() -> Self {
        let speakers = vec![
            SpeakerLaneVm {
                track_id: "spk_host".to_string(),
                display_name: "林岚".to_string(),
                role: SpeakerRoleKind::Host,
                color_slot: 0,
                selected: true,
                dugan_gain_db: -0.4,
                level_dbfs: -15.2,
                speaking_active: true,
            },
            SpeakerLaneVm {
                track_id: "spk_cohost".to_string(),
                display_name: "周明".to_string(),
                role: SpeakerRoleKind::CoHost,
                color_slot: 2,
                selected: false,
                dugan_gain_db: -6.8,
                level_dbfs: -24.5,
                speaking_active: false,
            },
            SpeakerLaneVm {
                track_id: "spk_guest".to_string(),
                display_name: "陈思远".to_string(),
                role: SpeakerRoleKind::Guest,
                color_slot: 4,
                selected: false,
                dugan_gain_db: -11.2,
                level_dbfs: -31.0,
                speaking_active: false,
            },
            SpeakerLaneVm {
                track_id: "spk_music".to_string(),
                display_name: "片头垫乐".to_string(),
                role: SpeakerRoleKind::MusicBed,
                color_slot: 6,
                selected: false,
                dugan_gain_db: 0.0,
                level_dbfs: -22.4,
                speaking_active: false,
            },
        ];

        let vad_ribbons = vec![
            VoiceActivityRibbonVm {
                speaker_index: 0,
                start_ms: 2_000,
                end_ms: 18_500,
                confidence: 0.96,
                peak_dbfs: -14.2,
            },
            VoiceActivityRibbonVm {
                speaker_index: 1,
                start_ms: 21_000,
                end_ms: 39_000,
                confidence: 0.91,
                peak_dbfs: -16.8,
            },
            VoiceActivityRibbonVm {
                speaker_index: 2,
                start_ms: 42_500,
                end_ms: 68_000,
                confidence: 0.94,
                peak_dbfs: -15.6,
            },
            VoiceActivityRibbonVm {
                speaker_index: 0,
                start_ms: 71_000,
                end_ms: 98_000,
                confidence: 0.95,
                peak_dbfs: -14.8,
            },
        ];

        let trim_candidates = vec![
            TrimPreviewIntervalVm {
                start_ms: 18_500,
                end_ms: 21_000,
                saved_ms: 2_100,
                exempt: false,
                mean_energy_dbfs: -56.4,
            },
            TrimPreviewIntervalVm {
                start_ms: 39_000,
                end_ms: 42_500,
                saved_ms: 3_100,
                exempt: false,
                mean_energy_dbfs: -58.0,
            },
            TrimPreviewIntervalVm {
                start_ms: 68_000,
                end_ms: 71_000,
                saved_ms: 2_600,
                exempt: true,
                mean_energy_dbfs: -54.2,
            },
        ];

        let mut ducking_envelope_points = Vec::with_capacity(32);
        for i in 0..32usize {
            let time_ms = (i as u64) * 3_800;
            let phase = (i as f64) * 0.45;
            let activity = (phase.sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            let total_duck_db = -12.0 * activity;
            let voice_band_duck_db = -16.5 * activity;
            ducking_envelope_points.push(DuckingPointVm {
                time_ms,
                total_duck_db,
                voice_band_duck_db,
            });
        }

        let mut state = Self {
            speakers,
            vad_ribbons,
            trim_candidates,
            ducking_envelope_points,
            show_trim_preview: true,
            show_ducking_overlay: true,
            total_saved_ms: 0,
            playhead_ms: 28_400,
            viewport_duration_ms: DEFAULT_VIEWPORT_DURATION_MS,
        };
        state.recompute_total_saved_ms();
        state
    }

    #[must_use]
    pub fn stress_fixture() -> Self {
        let role_cycle = [
            SpeakerRoleKind::Host,
            SpeakerRoleKind::CoHost,
            SpeakerRoleKind::Guest,
            SpeakerRoleKind::Guest,
            SpeakerRoleKind::Guest,
            SpeakerRoleKind::Narrator,
            SpeakerRoleKind::MusicBed,
            SpeakerRoleKind::Sfx,
        ];
        let name_cycle = [
            "主持人甲",
            "联合主持乙",
            "嘉宾一",
            "嘉宾二",
            "嘉宾三",
            "旁白轨",
            "背景配乐",
            "过渡音效",
        ];

        let mut speakers = Vec::with_capacity(MAX_RENDERED_SPEAKERS);
        for idx in 0..MAX_RENDERED_SPEAKERS {
            speakers.push(SpeakerLaneVm {
                track_id: format!("speaker_{idx}"),
                display_name: name_cycle[idx].to_string(),
                role: role_cycle[idx],
                color_slot: idx as u8,
                selected: idx == 0,
                dugan_gain_db: -(idx as f64) * 1.8,
                level_dbfs: -14.0 - (idx as f64) * 2.2,
                speaking_active: idx % 2 == 0,
            });
        }

        let duration_ms = 240_000u64;
        let mut vad_ribbons = Vec::with_capacity(MAX_RENDERED_VAD_RIBBONS);
        for idx in 0..MAX_RENDERED_VAD_RIBBONS {
            let speaker_index = idx % MAX_RENDERED_SPEAKERS;
            let start_ms = (idx as u64) * 3_500 + 400;
            let end_ms = (start_ms + 2_600).min(duration_ms);
            vad_ribbons.push(VoiceActivityRibbonVm {
                speaker_index,
                start_ms,
                end_ms,
                confidence: 0.72 + ((idx % 4) as f32) * 0.07,
                peak_dbfs: -18.0 + ((idx % 5) as f32) * 1.2,
            });
        }

        let mut trim_candidates = Vec::with_capacity(MAX_RENDERED_TRIM_CANDIDATES);
        for idx in 0..MAX_RENDERED_TRIM_CANDIDATES {
            let start_ms = (idx as u64) * 7_200 + 1_800;
            let end_ms = (start_ms + 1_400).min(duration_ms);
            trim_candidates.push(TrimPreviewIntervalVm {
                start_ms,
                end_ms,
                saved_ms: 1_100,
                exempt: idx % 5 == 0,
                mean_energy_dbfs: -57.5,
            });
        }

        let mut ducking_envelope_points = Vec::with_capacity(MAX_RENDERED_DUCKING_POINTS);
        for idx in 0..MAX_RENDERED_DUCKING_POINTS {
            let time_ms = ((idx as u64) * duration_ms) / (MAX_RENDERED_DUCKING_POINTS as u64);
            let wave = ((idx as f64) * 0.25).sin() * 0.5 + 0.5;
            ducking_envelope_points.push(DuckingPointVm {
                time_ms,
                total_duck_db: -14.0 * wave,
                voice_band_duck_db: -19.0 * wave,
            });
        }

        let mut state = Self {
            speakers,
            vad_ribbons,
            trim_candidates,
            ducking_envelope_points,
            show_trim_preview: true,
            show_ducking_overlay: true,
            total_saved_ms: 0,
            playhead_ms: 64_000,
            viewport_duration_ms: duration_ms,
        };
        state.recompute_total_saved_ms();
        state
    }

    #[must_use]
    pub fn safe_viewport_duration_ms(&self) -> u64 {
        self.viewport_duration_ms.max(1_000)
    }

    #[must_use]
    pub fn effective_saved_ms(&self) -> u64 {
        if self.trim_candidates.is_empty() {
            return self.total_saved_ms;
        }
        self.trim_candidates
            .iter()
            .filter(|item| !item.exempt)
            .fold(0u64, |acc, item| acc.saturating_add(item.saved_ms))
    }

    pub fn recompute_total_saved_ms(&mut self) {
        self.total_saved_ms = self
            .trim_candidates
            .iter()
            .filter(|item| !item.exempt)
            .fold(0u64, |acc, item| acc.saturating_add(item.saved_ms));
    }

    #[must_use]
    pub fn inferred_ducking_depth_db(&self) -> f64 {
        let mut deepest = -12.0_f64;
        let mut found = false;
        for pt in &self.ducking_envelope_points {
            if pt.total_duck_db.is_finite() && (!found || pt.total_duck_db < deepest) {
                deepest = pt.total_duck_db;
                found = true;
            }
        }
        deepest.clamp(MIN_DUCKING_DEPTH_DB, MAX_DUCKING_DEPTH_DB)
    }

    pub fn apply_action(&mut self, action: &PodcastDialogueAction) {
        match action {
            PodcastDialogueAction::SelectSpeakerTrack { track_id } => {
                for speaker in &mut self.speakers {
                    speaker.selected = speaker.track_id == *track_id;
                }
            }
            PodcastDialogueAction::ToggleTrimCandidateExempt { index } => {
                if let Some(candidate) = self.trim_candidates.get_mut(*index) {
                    candidate.exempt = !candidate.exempt;
                    self.recompute_total_saved_ms();
                }
            }
            PodcastDialogueAction::ApplyOneClickSilenceTrim => {
                self.show_trim_preview = true;
                self.recompute_total_saved_ms();
            }
            PodcastDialogueAction::UndoSilenceTrimPreview => {
                self.show_trim_preview = false;
            }
            PodcastDialogueAction::UpdateDuckingDepthDb { depth_db } => {
                let target = if depth_db.is_finite() {
                    depth_db.clamp(MIN_DUCKING_DEPTH_DB, MAX_DUCKING_DEPTH_DB)
                } else {
                    -12.0
                };
                let prev = self.inferred_ducking_depth_db();
                let ratio = if prev.abs() > 0.1 {
                    (target / prev).clamp(0.1, 4.0)
                } else {
                    1.0
                };
                for pt in &mut self.ducking_envelope_points {
                    if pt.total_duck_db.is_finite() {
                        pt.total_duck_db = (pt.total_duck_db * ratio).clamp(-36.0, 0.0);
                    }
                    if pt.voice_band_duck_db.is_finite() {
                        pt.voice_band_duck_db = (pt.voice_band_duck_db * ratio).clamp(-36.0, 0.0);
                    }
                }
            }
            PodcastDialogueAction::SeekPlayheadMs { position_ms } => {
                let limit = self.safe_viewport_duration_ms();
                self.playhead_ms = (*position_ms).min(limit);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PodcastDialogueRenderReport {
    pub theme: DawThemeId,
    pub total_primitives: usize,
    pub chrome_primitives: usize,
    pub speaker_lane_primitives: usize,
    pub vad_ribbon_primitives: usize,
    pub trim_preview_primitives: usize,
    pub ducking_overlay_primitives: usize,
    pub rendered_speakers: usize,
    pub rendered_vad_ribbons: usize,
    pub rendered_trim_candidates: usize,
    pub rendered_ducking_points: usize,
    pub budget_clamped: bool,
}

#[must_use]
pub fn sanitize_f32(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[must_use]
pub fn clamp_f32(value: f32, min_v: f32, max_v: f32) -> f32 {
    let safe = sanitize_f32(value, min_v);
    if min_v <= max_v {
        safe.clamp(min_v, max_v)
    } else {
        min_v
    }
}
