use crate::restoration_chain_model::types::{
    DeClickParams, DeClipParams, DeHumParams, DeNoiseParams, RestorationBatchPreset,
    RestorationChainConfig,
};

pub fn builtin_restoration_presets() -> Vec<RestorationBatchPreset> {
    vec![
        RestorationBatchPreset {
            preset_id: "vinyl_denoise_declick".to_string(),
            name_zh: "黑胶老唱片去噪去咔嗒".to_string(),
            description_zh: "针对黑胶唱片炒豆声、划痕咔嗒声与持续表面底噪的温和修复链".to_string(),
            category_zh: "档案修复".to_string(),
            de_click: DeClickParams {
                enabled: true,
                sensitivity: 0.72,
                max_click_len_samples: 24,
                ar_order: 12,
                preserve_transients: 0.55,
            },
            de_clip: DeClipParams {
                enabled: false,
                threshold_linear: 0.99,
                auto_threshold: true,
                makeup_headroom_db: -0.5,
                ar_blend: 0.8,
            },
            de_hum: DeHumParams {
                enabled: true,
                base_freq_hz: 50.0,
                harmonic_count: 4,
                notch_q: 45.0,
                max_depth_db: 18.0,
                dynamic_tracking: true,
                adaptive_freq_track: true,
                odd_harmonics_only: false,
            },
            de_noise: DeNoiseParams {
                enabled: true,
                reduction_db: 14.0,
                sensitivity_db: 1.5,
                dd_alpha: 0.96,
                freq_smoothing: 0.45,
                learn_mode: false,
            },
            dry_wet_mix: 0.92,
            output_trim_db: 0.0,
        },
        RestorationBatchPreset {
            preset_id: "clip_overload_rescue".to_string(),
            name_zh: "爆音过载削波抢救".to_string(),
            description_zh: "用于严重削波失真录音的波形重建，并自动预留安全余量".to_string(),
            category_zh: "紧急抢救".to_string(),
            de_click: DeClickParams {
                enabled: true,
                sensitivity: 0.38,
                max_click_len_samples: 12,
                ar_order: 8,
                preserve_transients: 0.75,
            },
            de_clip: DeClipParams {
                enabled: true,
                threshold_linear: 0.90,
                auto_threshold: true,
                makeup_headroom_db: -3.0,
                ar_blend: 0.92,
            },
            de_hum: DeHumParams {
                enabled: false,
                base_freq_hz: 50.0,
                harmonic_count: 4,
                notch_q: 35.0,
                max_depth_db: 12.0,
                dynamic_tracking: false,
                adaptive_freq_track: false,
                odd_harmonics_only: false,
            },
            de_noise: DeNoiseParams {
                enabled: false,
                reduction_db: 6.0,
                sensitivity_db: 0.0,
                dd_alpha: 0.95,
                freq_smoothing: 0.3,
                learn_mode: false,
            },
            dry_wet_mix: 1.0,
            output_trim_db: -1.5,
        },
        RestorationBatchPreset {
            preset_id: "hum_50hz_removal".to_string(),
            name_zh: "50 Hz 交流电哼声清除".to_string(),
            description_zh: "高 Q 值动态陷波清除 50 Hz 工频基频及其高次谐波嗡声".to_string(),
            category_zh: "电源干扰".to_string(),
            de_click: DeClickParams {
                enabled: false,
                sensitivity: 0.3,
                max_click_len_samples: 8,
                ar_order: 6,
                preserve_transients: 0.8,
            },
            de_clip: DeClipParams {
                enabled: false,
                threshold_linear: 0.98,
                auto_threshold: true,
                makeup_headroom_db: 0.0,
                ar_blend: 0.8,
            },
            de_hum: DeHumParams {
                enabled: true,
                base_freq_hz: 50.0,
                harmonic_count: 8,
                notch_q: 55.0,
                max_depth_db: 42.0,
                dynamic_tracking: true,
                adaptive_freq_track: true,
                odd_harmonics_only: false,
            },
            de_noise: DeNoiseParams {
                enabled: true,
                reduction_db: 8.0,
                sensitivity_db: -1.0,
                dd_alpha: 0.97,
                freq_smoothing: 0.35,
                learn_mode: false,
            },
            dry_wet_mix: 1.0,
            output_trim_db: 0.0,
        },
        RestorationBatchPreset {
            preset_id: "room_dialogue_denoise".to_string(),
            name_zh: "室内对话底噪净化".to_string(),
            description_zh: "抑制空调与设备风扇低频底噪，同时保持人声清晰度与自然尾音".to_string(),
            category_zh: "人声对话".to_string(),
            de_click: DeClickParams {
                enabled: true,
                sensitivity: 0.45,
                max_click_len_samples: 10,
                ar_order: 6,
                preserve_transients: 0.7,
            },
            de_clip: DeClipParams {
                enabled: false,
                threshold_linear: 0.98,
                auto_threshold: true,
                makeup_headroom_db: -0.5,
                ar_blend: 0.85,
            },
            de_hum: DeHumParams {
                enabled: true,
                base_freq_hz: 50.0,
                harmonic_count: 5,
                notch_q: 40.0,
                max_depth_db: 22.0,
                dynamic_tracking: true,
                adaptive_freq_track: true,
                odd_harmonics_only: false,
            },
            de_noise: DeNoiseParams {
                enabled: true,
                reduction_db: 18.0,
                sensitivity_db: 2.0,
                dd_alpha: 0.975,
                freq_smoothing: 0.5,
                learn_mode: false,
            },
            dry_wet_mix: 0.88,
            output_trim_db: 0.5,
        },
        RestorationBatchPreset {
            preset_id: "live_transient_repair".to_string(),
            name_zh: "现场录音瞬态异响修复".to_string(),
            description_zh: "保留演出动态与乐器击打瞬态，精准剔除麦克风爆破及突发咔嗒".to_string(),
            category_zh: "现场实录".to_string(),
            de_click: DeClickParams {
                enabled: true,
                sensitivity: 0.62,
                max_click_len_samples: 32,
                ar_order: 14,
                preserve_transients: 0.88,
            },
            de_clip: DeClipParams {
                enabled: true,
                threshold_linear: 0.94,
                auto_threshold: false,
                makeup_headroom_db: -1.5,
                ar_blend: 0.76,
            },
            de_hum: DeHumParams {
                enabled: true,
                base_freq_hz: 50.0,
                harmonic_count: 6,
                notch_q: 50.0,
                max_depth_db: 20.0,
                dynamic_tracking: true,
                adaptive_freq_track: false,
                odd_harmonics_only: true,
            },
            de_noise: DeNoiseParams {
                enabled: true,
                reduction_db: 9.0,
                sensitivity_db: -0.5,
                dd_alpha: 0.94,
                freq_smoothing: 0.25,
                learn_mode: false,
            },
            dry_wet_mix: 0.85,
            output_trim_db: 0.0,
        },
        RestorationBatchPreset {
            preset_id: "podcast_broadcast_polish".to_string(),
            name_zh: "播客广播全链路精修".to_string(),
            description_zh: "串联去咔嗒、防削波、去哼声与人声降噪，适合播客发布前批量精修"
                .to_string(),
            category_zh: "播客广播".to_string(),
            de_click: DeClickParams {
                enabled: true,
                sensitivity: 0.58,
                max_click_len_samples: 16,
                ar_order: 10,
                preserve_transients: 0.68,
            },
            de_clip: DeClipParams {
                enabled: true,
                threshold_linear: 0.95,
                auto_threshold: true,
                makeup_headroom_db: -1.0,
                ar_blend: 0.84,
            },
            de_hum: DeHumParams {
                enabled: true,
                base_freq_hz: 50.0,
                harmonic_count: 6,
                notch_q: 48.0,
                max_depth_db: 28.0,
                dynamic_tracking: true,
                adaptive_freq_track: true,
                odd_harmonics_only: false,
            },
            de_noise: DeNoiseParams {
                enabled: true,
                reduction_db: 16.0,
                sensitivity_db: 1.0,
                dd_alpha: 0.97,
                freq_smoothing: 0.42,
                learn_mode: false,
            },
            dry_wet_mix: 0.95,
            output_trim_db: 0.5,
        },
    ]
}

pub fn find_builtin_preset(preset_id: &str) -> Option<RestorationBatchPreset> {
    builtin_restoration_presets()
        .into_iter()
        .find(|preset| preset.preset_id == preset_id)
}

pub fn apply_preset(cfg: &mut RestorationChainConfig, preset: &RestorationBatchPreset) {
    cfg.de_click = preset.de_click.clone();
    cfg.de_clip = preset.de_clip.clone();
    cfg.de_hum = preset.de_hum.clone();
    cfg.de_noise = preset.de_noise.clone();
    cfg.dry_wet_mix = preset.dry_wet_mix;
    cfg.output_trim_db = preset.output_trim_db;
    cfg.active_preset_id = Some(preset.preset_id.clone());
}
