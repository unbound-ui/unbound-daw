use unbound_ui::widgets::Draw2dCommand;

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const MAX_PRIMITIVES_LOUDNESS_HUD_UI: usize = 950;
pub const MAX_VISIBLE_TRACK_ROWS: usize = 16;

pub const LUFS_PASS_TOLERANCE_LU: f32 = 1.0;
pub const LUFS_WARNING_TOLERANCE_LU: f32 = 2.0;
pub const TRUE_PEAK_PASS_MARGIN_DB: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryQcLamp {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackLoudnessMeterRow {
    pub track_id: String,
    pub display_name: String,
    pub measured_lufs: f32,
    pub gain_offset_db: f32,
    pub true_peak_dbtp: f32,
    pub lamp: DeliveryQcLamp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PodcastLoudnessHudState {
    pub preset_label: String,
    pub target_lufs: f32,
    pub max_true_peak_dbtp: f32,
    pub program_lufs: f32,
    pub program_true_peak_dbtp: f32,
    pub overall_lamp: DeliveryQcLamp,
    pub tracks: Vec<TrackLoudnessMeterRow>,
}

impl Default for PodcastLoudnessHudState {
    fn default() -> Self {
        let target_lufs = -16.0;
        let max_true_peak_dbtp = -1.0;
        let program_lufs = -16.2;
        let program_true_peak_dbtp = -1.4;
        Self {
            preset_label: "苹果播客".to_string(),
            target_lufs,
            max_true_peak_dbtp,
            program_lufs,
            program_true_peak_dbtp,
            overall_lamp: evaluate_overall_lamp(
                program_lufs,
                target_lufs,
                program_true_peak_dbtp,
                max_true_peak_dbtp,
            ),
            tracks: Vec::new(),
        }
    }
}

pub fn evaluate_overall_lamp(
    program_lufs: f32,
    target_lufs: f32,
    program_true_peak_dbtp: f32,
    max_true_peak_dbtp: f32,
) -> DeliveryQcLamp {
    if !program_lufs.is_finite()
        || !target_lufs.is_finite()
        || !program_true_peak_dbtp.is_finite()
        || !max_true_peak_dbtp.is_finite()
    {
        return DeliveryQcLamp::Fail;
    }

    let lufs_err = (program_lufs - target_lufs).abs();
    let peak_margin = max_true_peak_dbtp - program_true_peak_dbtp;

    if lufs_err > LUFS_WARNING_TOLERANCE_LU || peak_margin < 0.0 {
        DeliveryQcLamp::Fail
    } else if lufs_err > LUFS_PASS_TOLERANCE_LU || peak_margin < TRUE_PEAK_PASS_MARGIN_DB {
        DeliveryQcLamp::Warning
    } else {
        DeliveryQcLamp::Pass
    }
}

pub fn count_track_lamps(tracks: &[TrackLoudnessMeterRow]) -> (usize, usize, usize) {
    let mut pass = 0usize;
    let mut warning = 0usize;
    let mut fail = 0usize;
    for row in tracks {
        match row.lamp {
            DeliveryQcLamp::Pass => pass += 1,
            DeliveryQcLamp::Warning => warning += 1,
            DeliveryQcLamp::Fail => fail += 1,
        }
    }
    (pass, warning, fail)
}
