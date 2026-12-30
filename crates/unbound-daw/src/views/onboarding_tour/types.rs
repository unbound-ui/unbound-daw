use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ONBOARDING_STATE_VERSION: u32 = 1;

pub const fn onboarding_key(name: &str) -> u64 {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TourAnchorId {
    AudioDeviceCheck,
    QuickStartCard,
    TransportBar,
    TrackList,
    PianoRollEditor,
    InstrumentRack,
    MixerConsole,
    ExportMaster,
}

impl TourAnchorId {
    pub const ALL: [Self; 8] = [
        Self::AudioDeviceCheck,
        Self::QuickStartCard,
        Self::TransportBar,
        Self::TrackList,
        Self::PianoRollEditor,
        Self::InstrumentRack,
        Self::MixerConsole,
        Self::ExportMaster,
    ];

    pub const fn stable_key(self) -> &'static str {
        match self {
            Self::AudioDeviceCheck => "daw_anchor_audio_device_check",
            Self::QuickStartCard => "daw_anchor_quick_start_card",
            Self::TransportBar => "daw_anchor_transport_bar",
            Self::TrackList => "daw_anchor_track_list",
            Self::PianoRollEditor => "daw_anchor_piano_roll_editor",
            Self::InstrumentRack => "daw_anchor_instrument_rack",
            Self::MixerConsole => "daw_anchor_mixer_console",
            Self::ExportMaster => "daw_anchor_export_master",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StepCompletionEvent {
    AudioCheckPassed,
    TestToneAuditioned,
    ProjectCreatedOrDemoLoaded,
    PlaybackStarted,
    TrackMuteOrSoloToggled,
    TempoAdjusted,
    NoteEditedInPianoRoll,
    InstrumentTweaked,
    MixerFaderAdjusted,
    ExportOpenedOrCompleted,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum OnboardingLessonId {
    #[default]
    QuickStartBeat,
    MelodyAndInstruments,
    MixingAndExport,
}

impl OnboardingLessonId {
    pub const ALL: [Self; 3] = [
        Self::QuickStartBeat,
        Self::MelodyAndInstruments,
        Self::MixingAndExport,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TourStep {
    pub id: &'static str,
    pub lesson_id: OnboardingLessonId,
    pub step_index: usize,
    pub anchor: TourAnchorId,
    pub title: &'static str,
    pub description: &'static str,
    pub action_hint: &'static str,
    pub shortcut_hint: &'static str,
    pub completion_event: StepCompletionEvent,
    pub skippable: bool,
    pub estimated_seconds: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardingLesson {
    pub id: OnboardingLessonId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub recommended_demo: &'static str,
    pub steps: Vec<TourStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AudioDeviceCheckStatus {
    #[default]
    Pending,
    Checking,
    Ready,
    FallbackNotice,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioQuickCheckCard {
    pub device_name: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub estimated_latency_ms: f32,
    pub status: AudioDeviceCheckStatus,
    pub test_tone_played: bool,
}

impl Default for AudioQuickCheckCard {
    fn default() -> Self {
        Self {
            device_name: "系统默认音频输出".to_owned(),
            sample_rate_hz: 48_000,
            buffer_frames: 256,
            estimated_latency_ms: 10.7,
            status: AudioDeviceCheckStatus::Ready,
            test_tone_played: false,
        }
    }
}

impl AudioQuickCheckCard {
    pub fn recompute_latency_ms(&mut self) {
        if self.sample_rate_hz == 0 {
            self.estimated_latency_ms = 0.0;
            return;
        }
        let one_way_ms = (self.buffer_frames as f32 / self.sample_rate_hz as f32) * 1000.0;
        self.estimated_latency_ms = (one_way_ms * 2.0 * 10.0).round() / 10.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuickStartChoice {
    LoadDemoNeonNightDrive,
    LoadDemoMorningRainLofi,
    CreateBlankProject,
    OpenTemplateBeat,
}

impl QuickStartChoice {
    pub const ALL: [Self; 4] = [
        Self::LoadDemoNeonNightDrive,
        Self::LoadDemoMorningRainLofi,
        Self::CreateBlankProject,
        Self::OpenTemplateBeat,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpotlightRect {
    pub origin_x: f32,
    pub origin_y: f32,
    pub width: f32,
    pub height: f32,
    pub corner_radius: f32,
}

impl SpotlightRect {
    pub const fn new(
        origin_x: f32,
        origin_y: f32,
        width: f32,
        height: f32,
        corner_radius: f32,
    ) -> Self {
        Self {
            origin_x,
            origin_y,
            width,
            height,
            corner_radius,
        }
    }

    pub fn right(self) -> f32 {
        self.origin_x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.origin_y + self.height
    }

    pub fn center_x(self) -> f32 {
        self.origin_x + self.width * 0.5
    }

    pub fn center_y(self) -> f32 {
        self.origin_y + self.height * 0.5
    }

    pub fn clamped_to_viewport(self, viewport_w: f32, viewport_h: f32) -> Self {
        let w = self.width.max(24.0).min(viewport_w.max(24.0));
        let h = self.height.max(24.0).min(viewport_h.max(24.0));
        let x = self.origin_x.clamp(0.0, (viewport_w - w).max(0.0));
        let y = self.origin_y.clamp(0.0, (viewport_h - h).max(0.0));
        Self {
            origin_x: x,
            origin_y: y,
            width: w,
            height: h,
            corner_radius: self.corner_radius.max(0.0),
        }
    }
}

pub type AnchorBoundsMap = BTreeMap<TourAnchorId, SpotlightRect>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoachCardPlacement {
    Bottom,
    Top,
    Right,
    Left,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoachCardGeometry {
    pub origin_x: f32,
    pub origin_y: f32,
    pub width: f32,
    pub height: f32,
    pub placement: CoachCardPlacement,
}

impl CoachCardGeometry {
    pub fn fits_within(self, viewport_w: f32, viewport_h: f32) -> bool {
        self.origin_x >= 0.0
            && self.origin_y >= 0.0
            && self.origin_x + self.width <= viewport_w + 0.5
            && self.origin_y + self.height <= viewport_h + 0.5
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OnboardingMode {
    #[default]
    Active,
    Paused,
    Completed,
    Dismissed,
}

#[derive(Debug, Error)]
pub enum OnboardingPersistenceError {
    #[error("导览进度内容解析失败: {0}")]
    Deserialize(#[from] serde_json::Error),
    #[error("不支持的导览进度版本 {found}，当前仅支持版本 {expected}")]
    UnsupportedVersion { found: u32, expected: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingState {
    pub version: u32,
    pub mode: OnboardingMode,
    pub active_lesson: OnboardingLessonId,
    pub active_step_index: usize,
    pub completed_steps: Vec<String>,
    pub completed_lessons: Vec<OnboardingLessonId>,
    pub skipped_steps: Vec<String>,
    pub audio_check_completed: bool,
    pub selected_quick_start: Option<QuickStartChoice>,
    pub silent_skip_for_returning_user: bool,
    pub replay_count: u32,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            version: ONBOARDING_STATE_VERSION,
            mode: OnboardingMode::Active,
            active_lesson: OnboardingLessonId::QuickStartBeat,
            active_step_index: 0,
            completed_steps: Vec::new(),
            completed_lessons: Vec::new(),
            skipped_steps: Vec::new(),
            audio_check_completed: false,
            selected_quick_start: None,
            silent_skip_for_returning_user: false,
            replay_count: 0,
        }
    }
}

impl OnboardingState {
    pub fn for_returning_user() -> Self {
        Self {
            mode: OnboardingMode::Dismissed,
            silent_skip_for_returning_user: true,
            ..Self::default()
        }
    }

    pub const fn should_auto_launch(&self) -> bool {
        !self.silent_skip_for_returning_user && matches!(self.mode, OnboardingMode::Active)
    }

    pub fn mark_returning_user_silent_skip(&mut self) {
        self.silent_skip_for_returning_user = true;
        self.mode = OnboardingMode::Dismissed;
    }

    pub fn is_step_completed(&self, step_id: &str) -> bool {
        self.completed_steps.iter().any(|item| item == step_id)
    }

    pub fn mark_step_completed(&mut self, step_id: &str) {
        if !self.is_step_completed(step_id) {
            self.completed_steps.push(step_id.to_owned());
            self.completed_steps.sort();
        }
        self.skipped_steps.retain(|item| item != step_id);
    }

    pub fn mark_step_skipped(&mut self, step_id: &str) {
        if !self.is_step_completed(step_id)
            && !self.skipped_steps.iter().any(|item| item == step_id)
        {
            self.skipped_steps.push(step_id.to_owned());
            self.skipped_steps.sort();
        }
    }

    pub fn mark_lesson_completed(&mut self, lesson_id: OnboardingLessonId) {
        if !self.completed_lessons.contains(&lesson_id) {
            self.completed_lessons.push(lesson_id);
            self.completed_lessons.sort();
        }
    }

    pub fn to_serialized_string(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_serialized_str(raw: &str) -> Result<Self, OnboardingPersistenceError> {
        let mut parsed: Self = serde_json::from_str(raw)?;
        if parsed.version == 0 || parsed.version > ONBOARDING_STATE_VERSION {
            return Err(OnboardingPersistenceError::UnsupportedVersion {
                found: parsed.version,
                expected: ONBOARDING_STATE_VERSION,
            });
        }
        parsed.completed_steps.sort();
        parsed.completed_steps.dedup();
        parsed.skipped_steps.sort();
        parsed.skipped_steps.dedup();
        parsed.completed_lessons.sort();
        parsed.completed_lessons.dedup();
        Ok(parsed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnboardingTourAction {
    Start,
    StartLesson(OnboardingLessonId),
    Next,
    Back,
    SkipStep,
    JumpToStep(usize),
    Pause,
    Resume,
    Dismiss,
    Replay,
    ResetAll,
    RunAudioCheck,
    TriggerTestTone,
    SelectQuickStart(QuickStartChoice),
    RecordCompletionEvent(StepCompletionEvent),
    ToggleSpotlight(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnboardingTourEvent {
    RequestAudioDeviceProbe,
    RequestPlayTestTone,
    RequestQuickStart(QuickStartChoice),
    StepAdvanced {
        lesson_id: OnboardingLessonId,
        step_index: usize,
    },
    TourCompleted(OnboardingLessonId),
    TourDismissed,
    TourReplayed,
}

pub trait OnboardingHostBridge {
    fn on_onboarding_event(&mut self, event: &OnboardingTourEvent);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnboardingViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact_layout: bool,
    pub coach_card_width: f32,
    pub coach_card_max_height: f32,
    pub spotlight_canvas_height: f32,
}

impl OnboardingViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1280.0
        };
        let h = if height.is_finite() {
            height.max(480.0)
        } else {
            800.0
        };
        let sf = if scale_factor.is_finite() {
            scale_factor.clamp(1.0, 3.0)
        } else {
            1.0
        };
        let compact = w < 1120.0 || h < 740.0;
        let coach_card_width = if compact {
            (w - 48.0).clamp(360.0, 460.0)
        } else {
            (w * 0.42).clamp(440.0, 560.0)
        };
        let coach_card_max_height = if compact {
            (h - 140.0).clamp(320.0, 460.0)
        } else {
            (h - 160.0).clamp(380.0, 540.0)
        };
        let spotlight_canvas_height = if compact {
            (h - 210.0).clamp(240.0, 460.0)
        } else {
            (h - 220.0).clamp(320.0, 540.0)
        };
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: sf,
            compact_layout: compact,
            coach_card_width,
            coach_card_max_height,
            spotlight_canvas_height,
        }
    }
}
