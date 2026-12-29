use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

pub const fn delivery_key(name: &str) -> u64 {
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

pub const fn indexed_delivery_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_DELIVERY_ROOT: u64 = delivery_key("daw_streaming_delivery_root");
pub const KEY_DELIVERY_HEADER: u64 = delivery_key("daw_streaming_delivery_header");
pub const KEY_DELIVERY_PRESET_ROW: u64 = delivery_key("daw_streaming_delivery_preset_row");
pub const KEY_DELIVERY_PRESET_BTN_BASE: u64 = delivery_key("daw_streaming_delivery_preset_btn");
pub const KEY_DELIVERY_FORMAT_ROW: u64 = delivery_key("daw_streaming_delivery_format_row");
pub const KEY_DELIVERY_FORMAT_BTN_BASE: u64 = delivery_key("daw_streaming_delivery_format_btn");
pub const KEY_DELIVERY_DITHER_ROW: u64 = delivery_key("daw_streaming_delivery_dither_row");
pub const KEY_DELIVERY_DITHER_BTN_BASE: u64 = delivery_key("daw_streaming_delivery_dither_btn");
pub const KEY_DELIVERY_LIMITER_BTN: u64 = delivery_key("daw_streaming_delivery_limiter_btn");
pub const KEY_DELIVERY_SCOPE_ROW: u64 = delivery_key("daw_streaming_delivery_scope_row");
pub const KEY_DELIVERY_SCOPE_BTN_BASE: u64 = delivery_key("daw_streaming_delivery_scope_btn");
pub const KEY_DELIVERY_STEM_LIST_ROW: u64 = delivery_key("daw_streaming_delivery_stem_list");
pub const KEY_DELIVERY_STEM_BTN_BASE: u64 = delivery_key("daw_streaming_delivery_stem_btn");
pub const KEY_DELIVERY_SELECT_ALL_STEMS_BTN: u64 =
    delivery_key("daw_streaming_delivery_select_all_stems_btn");
pub const KEY_DELIVERY_TARGET_DOWN_BTN: u64 = delivery_key("daw_streaming_delivery_target_down");
pub const KEY_DELIVERY_TARGET_UP_BTN: u64 = delivery_key("daw_streaming_delivery_target_up");
pub const KEY_DELIVERY_CEILING_DOWN_BTN: u64 = delivery_key("daw_streaming_delivery_ceiling_down");
pub const KEY_DELIVERY_CEILING_UP_BTN: u64 = delivery_key("daw_streaming_delivery_ceiling_up");
pub const KEY_DELIVERY_START_BTN: u64 = delivery_key("daw_streaming_delivery_start_btn");
pub const KEY_DELIVERY_CANCEL_BTN: u64 = delivery_key("daw_streaming_delivery_cancel_btn");
pub const KEY_DELIVERY_PROGRESS_CANVAS: u64 = delivery_key("daw_streaming_delivery_progress");
pub const KEY_DELIVERY_CERTIFICATE_PANEL: u64 = delivery_key("daw_streaming_delivery_cert_panel");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingPresetOption {
    SpotifyStandard,
    AppleMusicStandard,
    ClubHighLoudness,
    Custom,
}

impl StreamingPresetOption {
    pub const ALL: [Self; 4] = [
        Self::SpotifyStandard,
        Self::AppleMusicStandard,
        Self::ClubHighLoudness,
        Self::Custom,
    ];

    pub const fn default_target_lufs(self) -> f64 {
        match self {
            Self::SpotifyStandard => -14.0,
            Self::AppleMusicStandard => -16.0,
            Self::ClubHighLoudness => -8.0,
            Self::Custom => -14.0,
        }
    }

    pub const fn default_ceiling_dbtp(self) -> f64 {
        match self {
            Self::SpotifyStandard | Self::AppleMusicStandard | Self::Custom => -1.0,
            Self::ClubHighLoudness => -0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingFormatOption {
    Wav16,
    Wav24,
    Wav32f,
    Flac16,
    Flac24,
    OggVorbis,
    Mp3,
}

impl StreamingFormatOption {
    pub const ALL: [Self; 7] = [
        Self::Wav16,
        Self::Wav24,
        Self::Wav32f,
        Self::Flac16,
        Self::Flac24,
        Self::OggVorbis,
        Self::Mp3,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherModeOption {
    Off,
    Tpdf,
    TpdfNoiseShaped,
}

impl DitherModeOption {
    pub const ALL: [Self; 3] = [Self::Off, Self::Tpdf, Self::TpdfNoiseShaped];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemExportScopeOption {
    MasterOnly,
    SelectedStems,
    AllStemsAndMaster,
}

impl StemExportScopeOption {
    pub const ALL: [Self; 3] = [
        Self::MasterOnly,
        Self::SelectedStems,
        Self::AllStemsAndMaster,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemSelectionItem {
    pub track_id: u64,
    pub track_name: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamingDeliveryConfig {
    pub preset: StreamingPresetOption,
    pub format: StreamingFormatOption,
    pub dither_mode: DitherModeOption,
    pub enable_true_peak_limiter: bool,
    pub scope: StemExportScopeOption,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub output_title: String,
    pub write_certificates: bool,
}

impl Default for StreamingDeliveryConfig {
    fn default() -> Self {
        Self {
            preset: StreamingPresetOption::SpotifyStandard,
            format: StreamingFormatOption::Flac24,
            dither_mode: DitherModeOption::Tpdf,
            enable_true_peak_limiter: true,
            scope: StemExportScopeOption::AllStemsAndMaster,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: -1.0,
            output_title: "commercial_master".to_string(),
            write_certificates: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeliveryProgressState {
    Idle,
    Running {
        progress_percent: f32,
        current_label: String,
    },
    Completed,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceBadgePreview {
    pub platform_label: String,
    pub target_lufs: f64,
    pub ceiling_dbtp: f64,
    pub loudness_delta_lu: f64,
    pub true_peak_margin_db: f64,
    pub compliant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CertificateFilePreview {
    pub file_name: String,
    pub kind_label: String,
    pub byte_size: u64,
    pub post_lufs: f64,
    pub post_true_peak_dbtp: f64,
    pub sha256_prefix: String,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceCertificatePreview {
    pub project_name: String,
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub true_peak_dbtp: f64,
    pub all_passed: bool,
    pub badges: Vec<ComplianceBadgePreview>,
    pub files: Vec<CertificateFilePreview>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamingDeliveryRequest {
    pub config: StreamingDeliveryConfig,
    pub selected_stem_ids: Vec<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryNavKey {
    Tab,
    ShiftTab,
    Enter,
    Space,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamingDeliveryAction {
    SelectPreset(StreamingPresetOption),
    SelectFormat(StreamingFormatOption),
    SelectDitherMode(DitherModeOption),
    ToggleTruePeakLimiter,
    SelectScope(StemExportScopeOption),
    ToggleStemTrack(u64),
    SelectAllStems,
    StepTargetLufs(f64),
    SetTargetLufs(f64),
    StepTruePeakCeiling(f64),
    SetTruePeakCeiling(f64),
    StartExport,
    CancelExport,
    UpdateProgress {
        progress_percent: f32,
        current_label: String,
    },
    RecordCertificatePreview(ComplianceCertificatePreview),
    RecordExportFailure(String),
    SetTheme(ThemeKind),
    FocusWidget(u64),
    NavigateFocus(DeliveryNavKey),
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamingDeliveryEvent {
    ExportRequested(StreamingDeliveryRequest),
    ExportCancelled,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamingDeliveryError {
    EmptyStemSelection,
    InvalidTargetLufs(f64),
    InvalidTruePeakCeiling(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamingDeliveryViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub narrow: bool,
    pub progress_bar_size: Vec2,
}

impl StreamingDeliveryViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let clamped_w = width.max(320.0);
        let clamped_h = height.max(240.0);
        let narrow = clamped_w < 900.0;
        let bar_w = (clamped_w - 48.0).clamp(220.0, 960.0);
        Self {
            viewport_width: clamped_w,
            viewport_height: clamped_h,
            scale_factor: scale_factor.max(1.0),
            narrow,
            progress_bar_size: Vec2::new(bar_w, if narrow { 16.0 } else { 20.0 }),
        }
    }
}
