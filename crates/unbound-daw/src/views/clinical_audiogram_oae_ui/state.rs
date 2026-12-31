pub const CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS: usize = 1150;
pub const STANDARD_FREQS_HZ: [u32; 8] = [125, 250, 500, 1000, 2000, 4000, 6000, 8000];
pub const MIN_DB_HL: f32 = -10.0;
pub const MAX_DB_HL: f32 = 120.0;
pub const NORMAL_HEARING_LIMIT_DB_HL: f32 = 20.0;
pub const MIN_OAE_SNR_DB: f32 = -6.0;
pub const MAX_OAE_SNR_DB: f32 = 30.0;
pub const DPOAE_PASS_SNR_DB: f32 = 6.0;
pub const DPOAE_BORDERLINE_SNR_DB: f32 = 3.0;
pub const MAX_RENDERED_SYMBOLS: usize = 128;
pub const MAX_RENDERED_OAE_POINTS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudiogramViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for AudiogramViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudiogramSymbolVm {
    pub freq_hz: u32,
    pub threshold_db_hl: f32,
    pub is_left_ear: bool,
    pub is_bone: bool,
    pub masked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClinicalAudiogramOaeViewState {
    pub subject_case_code: String,
    pub calibration_valid: bool,
    pub masking_recommended: bool,
    pub loss_type_label_zh: String,
    pub points: Vec<AudiogramSymbolVm>,
    pub oae_snr_points_db: Vec<(u32, f32)>,
}

impl Default for ClinicalAudiogramOaeViewState {
    fn default() -> Self {
        Self {
            subject_case_code: String::from("0000"),
            calibration_valid: true,
            masking_recommended: false,
            loss_type_label_zh: String::from("待评估"),
            points: Vec::new(),
            oae_snr_points_db: Vec::new(),
        }
    }
}

impl ClinicalAudiogramOaeViewState {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn sample_showcase() -> Self {
        let mut points = Vec::new();
        let right_air = [
            (125, 15.0),
            (250, 20.0),
            (500, 35.0),
            (1000, 45.0),
            (2000, 50.0),
            (4000, 60.0),
            (6000, 55.0),
            (8000, 65.0),
        ];
        let right_bone = [
            (250, 10.0),
            (500, 15.0),
            (1000, 20.0),
            (2000, 25.0),
            (4000, 35.0),
        ];
        let left_air = [
            (125, 10.0),
            (250, 15.0),
            (500, 20.0),
            (1000, 25.0),
            (2000, 35.0),
            (4000, 55.0),
            (6000, 60.0),
            (8000, 70.0),
        ];
        let left_bone = [
            (250, 10.0),
            (500, 15.0),
            (1000, 20.0),
            (2000, 30.0),
            (4000, 50.0),
        ];
        for (freq_hz, threshold_db_hl) in right_air {
            points.push(AudiogramSymbolVm {
                freq_hz,
                threshold_db_hl,
                is_left_ear: false,
                is_bone: false,
                masked: freq_hz >= 2000,
            });
        }
        for (freq_hz, threshold_db_hl) in right_bone {
            points.push(AudiogramSymbolVm {
                freq_hz,
                threshold_db_hl,
                is_left_ear: false,
                is_bone: true,
                masked: freq_hz >= 500,
            });
        }
        for (freq_hz, threshold_db_hl) in left_air {
            points.push(AudiogramSymbolVm {
                freq_hz,
                threshold_db_hl,
                is_left_ear: true,
                is_bone: false,
                masked: false,
            });
        }
        for (freq_hz, threshold_db_hl) in left_bone {
            points.push(AudiogramSymbolVm {
                freq_hz,
                threshold_db_hl,
                is_left_ear: true,
                is_bone: true,
                masked: freq_hz >= 2000,
            });
        }
        let oae_snr_points_db = vec![
            (500, 14.5),
            (750, 16.2),
            (1000, 18.0),
            (1500, 12.4),
            (2000, 7.8),
            (3000, 4.2),
            (4000, 1.5),
            (6000, -1.2),
            (8000, -2.8),
        ];
        Self {
            subject_case_code: String::from("2026-0842"),
            calibration_valid: true,
            masking_recommended: true,
            loss_type_label_zh: String::from("混合性听力损失"),
            points,
            oae_snr_points_db,
        }
    }

    pub fn sample_dense() -> Self {
        let mut points = Vec::new();
        for cycle in 0..4 {
            let offset = cycle as f32 * 2.5;
            for freq_hz in STANDARD_FREQS_HZ {
                points.push(AudiogramSymbolVm {
                    freq_hz,
                    threshold_db_hl: (15.0 + offset + (cycle * 5) as f32)
                        .clamp(MIN_DB_HL, MAX_DB_HL),
                    is_left_ear: false,
                    is_bone: false,
                    masked: cycle % 2 == 1,
                });
                points.push(AudiogramSymbolVm {
                    freq_hz,
                    threshold_db_hl: (10.0 + offset).clamp(MIN_DB_HL, MAX_DB_HL),
                    is_left_ear: false,
                    is_bone: true,
                    masked: cycle % 2 == 1,
                });
                points.push(AudiogramSymbolVm {
                    freq_hz,
                    threshold_db_hl: (20.0 + offset + (cycle * 4) as f32)
                        .clamp(MIN_DB_HL, MAX_DB_HL),
                    is_left_ear: true,
                    is_bone: false,
                    masked: cycle % 2 == 0,
                });
                points.push(AudiogramSymbolVm {
                    freq_hz,
                    threshold_db_hl: (12.0 + offset).clamp(MIN_DB_HL, MAX_DB_HL),
                    is_left_ear: true,
                    is_bone: true,
                    masked: cycle % 2 == 0,
                });
            }
        }
        let mut oae_snr_points_db = Vec::new();
        for idx in 0..32 {
            let freq = 250 + idx * 250;
            let snr = (idx % 12) as f32 * 2.4 - 2.0;
            oae_snr_points_db.push((freq, snr));
        }
        Self {
            subject_case_code: String::from("2026-9999"),
            calibration_valid: true,
            masking_recommended: true,
            loss_type_label_zh: String::from("传导性听力损失"),
            points,
            oae_snr_points_db,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudiogramRenderStats {
    pub total_commands: usize,
    pub points_rendered: usize,
    pub within_budget: bool,
}
