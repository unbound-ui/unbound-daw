pub mod chrome;
pub mod recovery;
pub mod state;
pub mod toast;

pub use chrome::{
    build_bottom_drawer_header, build_bottom_drawer_resize_handle, build_collab_strip,
    build_collab_strip_for_budget, build_collab_strip_with_automix, build_collab_strip_with_diff,
    format_collab_automix_label, format_collab_diff_label, format_collab_status_label,
};
pub use recovery::{
    RECOVERY_BANNER_BUTTON_GAP_PX, RECOVERY_BANNER_NARROW_WIDTH_PX, RecoveryBannerLayoutMode,
    build_recovery_banner, build_recovery_banner_for_viewport, compute_recovery_banner_layout,
    format_recovery_timestamp_label,
};
pub use state::{HiDpiLayoutMetrics, WorkspaceLayoutState, WorkspacePanelGeometry};
pub use toast::{
    COLLAB_NARROW_WIDTH_PX, CollabToastLayoutBudget, TOAST_MIN_WIDTH_NARROW_PX,
    TOAST_MIN_WIDTH_STANDARD_PX, ToastNotice, build_export_toast_notice, build_toast_capsule,
    build_toast_capsule_for_width, compute_collab_and_toast_budgets, compute_toast_max_chars,
    elide_middle_preserving_extension, format_export_acoustic_badge,
};

pub const MIN_BOTTOM_DRAWER_HEIGHT_PX: f32 = 140.0;
pub const MAX_BOTTOM_DRAWER_HEIGHT_PX: f32 = 460.0;
pub const DEFAULT_BOTTOM_DRAWER_HEIGHT_PX: f32 = 240.0;
pub const BOTTOM_DRAWER_RESIZE_HANDLE_PX: f32 = 6.0;
pub const MIN_TRACK_HEADER_WIDTH_PX: f32 = 180.0;
pub const MAX_TRACK_HEADER_WIDTH_PX: f32 = 340.0;
pub const DEFAULT_TRACK_HEADER_WIDTH_PX: f32 = 236.0;
pub const DEFAULT_RIGHT_METER_WIDTH_PX: f32 = 196.0;
pub const DEFAULT_TOAST_MAX_CHARS: usize = 44;
pub const MIN_TOAST_MAX_CHARS: usize = 18;
pub const TOAST_CHAR_WIDTH_ESTIMATE_PX: f32 = 7.8;

pub const KEY_BOTTOM_DRAWER_ROOT: u64 = 0xD2A0_0001;
pub const KEY_BOTTOM_DRAWER_TABS: u64 = 0xD2A0_0002;
pub const KEY_BOTTOM_DRAWER_TOGGLE: u64 = 0xD2A0_0003;
pub const KEY_RIGHT_INSPECTOR_TOGGLE: u64 = 0xD2A0_0004;
pub const KEY_COLLAB_DIFF_BTN: u64 = 0xD2A0_0005;
pub const KEY_COLLAB_AB_BTN: u64 = 0xD2A0_0006;
pub const KEY_COLLAB_ROLLBACK_BTN: u64 = 0xD2A0_0007;
pub const KEY_BOTTOM_DRAWER_RESIZE_HANDLE: u64 = 0xD2A0_0008;
pub const KEY_BOTTOM_DRAWER_SOUND_MATCH_BTN: u64 = 0xD2A0_0009;
pub const KEY_RECOVERY_BANNER: u64 = 0xD2A0_000A;
pub const KEY_RECOVERY_RESTORE_BTN: u64 = 0xD2A0_000B;
pub const KEY_RECOVERY_DISCARD_BTN: u64 = 0xD2A0_000C;
pub const KEY_RECOVERY_KEEP_BACKUP_BTN: u64 = 0xD2A0_000D;
pub const KEY_BOTTOM_DRAWER_AUTOMIX_BTN: u64 = 0xD2A0_000E;
pub const KEY_BOTTOM_DRAWER_STEM_TELEMETRY_BTN: u64 = 0xD2A0_000F;
pub const KEY_BOTTOM_DRAWER_EXPR_BTN: u64 = 0xD2A0_0010;
pub const KEY_BOTTOM_DRAWER_ELASTIC_BTN: u64 = 0xD2A0_0011;
pub const KEY_BOTTOM_DRAWER_SAMPLER_BTN: u64 = 0xD2A0_0012;
pub const KEY_BOTTOM_DRAWER_MASTERING_BTN: u64 = 0xD2A0_0013;
pub const KEY_BOTTOM_DRAWER_PRESETS_BTN: u64 = 0xD2A0_0014;
pub const KEY_BOTTOM_DRAWER_PERF_EXPORT_BTN: u64 = 0xD2A0_0015;
pub const KEY_BOTTOM_DRAWER_TAPE_CONSOLE_BTN: u64 = 0xD2A0_0016;
pub const KEY_BOTTOM_DRAWER_MODULAR_STUDIO_BTN: u64 = 0xD2A0_0017;
pub const KEY_BOTTOM_DRAWER_POLYRHYTHM_STUDIO_BTN: u64 = 0xD2A0_0018;
pub const KEY_BOTTOM_DRAWER_GRANULAR_MORPH_BTN: u64 = 0xD2A0_0019;
pub const KEY_BOTTOM_DRAWER_SPATIAL_REVERB_STUDIO_BTN: u64 = 0xD2A0_001A;
pub const KEY_BOTTOM_DRAWER_SPECTRAL_DYNAMICS_BTN: u64 = 0xD2A0_001B;
pub const KEY_BOTTOM_DRAWER_PHYSICAL_MODEL_BTN: u64 = 0xD2A0_001C;
pub const KEY_BOTTOM_DRAWER_MODFX_STUDIO_BTN: u64 = 0xD2A0_001D;
pub const KEY_BOTTOM_DRAWER_FM_ADDITIVE_BTN: u64 = 0xD2A0_001E;
pub const KEY_BOTTOM_DRAWER_VOCAL_PITCH_HARMONY_BTN: u64 = 0xD2A0_001F;
pub const KEY_BOTTOM_DRAWER_DRUM_TRIGGER_STUDIO_BTN: u64 = 0xD2A0_0020;
pub const KEY_BOTTOM_DRAWER_DJ_STEM_STUDIO_BTN: u64 = 0xD2A0_0021;
pub const KEY_BOTTOM_DRAWER_MULTIBAND_SATURATOR_BTN: u64 = 0xD2A0_0022;
pub const KEY_BOTTOM_DRAWER_VOCODER_STUDIO_BTN: u64 = 0xD2A0_0023;
pub const KEY_BOTTOM_DRAWER_ELECTRIC_PIANO_STUDIO_BTN: u64 = 0xD2A0_0024;
pub const KEY_BOTTOM_DRAWER_TONEWHEEL_ORGAN_STUDIO_BTN: u64 = 0xD2A0_0025;
pub const KEY_BOTTOM_DRAWER_ANALOG_FILTERBANK_STUDIO_BTN: u64 = 0xD2A0_0026;
pub const KEY_BOTTOM_DRAWER_ACOUSTIC_DRUM_STUDIO_BTN: u64 = 0xD2A0_0027;
pub const KEY_BOTTOM_DRAWER_CONTROL_SURFACE_STUDIO_BTN: u64 = 0xD2A0_0028;
pub const KEY_BOTTOM_DRAWER_BROADCAST_LOUDNESS_STUDIO_BTN: u64 = 0xD2A0_0029;
pub const KEY_BOTTOM_DRAWER_SESSION_STUDIO_BTN: u64 = 0xD2A0_002A;
pub const KEY_BOTTOM_DRAWER_GUITAR_TAB_STUDIO_BTN: u64 = 0xD2A0_002B;
pub const KEY_BOTTOM_DRAWER_CONTROL_ROOM_STUDIO_BTN: u64 = 0xD2A0_002C;
pub const KEY_BOTTOM_DRAWER_SOUND_LIBRARY_STUDIO_BTN: u64 = 0xD2A0_002D;
pub const KEY_BOTTOM_DRAWER_EXPRESSION_MAP_STUDIO_BTN: u64 = 0xD2A0_002E;
pub const KEY_BOTTOM_DRAWER_FILM_SCORING_STUDIO_BTN: u64 = 0xD2A0_002F;
pub const KEY_BOTTOM_DRAWER_TUNING_STUDIO_BTN: u64 = 0xD2A0_0030;
pub const KEY_BOTTOM_DRAWER_SPATIAL_STUDIO_BTN: u64 = 0xD2A0_0031;
pub const KEY_BOTTOM_DRAWER_INSTRUMENT_BUILDER_STUDIO_BTN: u64 = 0xD2A0_0032;
pub const KEY_BOTTOM_DRAWER_ADAPTIVE_MUSIC_STUDIO_BTN: u64 = 0xD2A0_0033;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BottomDrawerTab {
    #[default]
    PianoRoll,
    Mixer,
    Whitebox,
}

impl BottomDrawerTab {
    pub const ALL: [Self; 3] = [Self::PianoRoll, Self::Mixer, Self::Whitebox];

    pub const fn label(self) -> &'static str {
        match self {
            Self::PianoRoll => "钢琴卷帘",
            Self::Mixer => "混音台",
            Self::Whitebox => "白盒参数",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::PianoRoll => 0,
            Self::Mixer => 1,
            Self::Whitebox => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::PianoRoll,
            1 => Self::Mixer,
            _ => Self::Whitebox,
        }
    }
}
