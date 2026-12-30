use crate::views::rf_spectrum_coord_ui::{
    Draw2dScene, RF_SPECTRUM_UI_MAX_PRIMITIVES, RfSpectrumViewModel, SpectrumCarrierBadge,
    SpectrumExclusionBlock, UI_COPY_CATALOG, lookup_copy, render_rf_spectrum_coord_scene,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn build_full_load_vm() -> RfSpectrumViewModel {
    let start_khz = 470_000u32;
    let end_khz = 698_000u32;
    let span = end_khz - start_khz;

    let mut scan_trace_khz_dbm = Vec::with_capacity(512);
    for i in 0..512usize {
        let freq = start_khz + ((span as u64 * i as u64) / 511) as u32;
        let ripple = ((i as f32) * 0.13).sin() * 8.0 + ((i as f32) * 0.03).cos() * 6.0;
        let dbm = -96.0 + ripple;
        scan_trace_khz_dbm.push((freq, dbm));
    }

    let exclusions = (0..6u16)
        .map(|idx| {
            let block_start = 486_000 + u32::from(idx) * 32_000;
            SpectrumExclusionBlock {
                channel_number: 18 + idx * 4,
                start_khz: block_start,
                end_khz: block_start + 8_000,
            }
        })
        .collect();

    let imd_danger_khz: Vec<u32> = (0..48u32).map(|i| start_khz + 6_000 + i * 4_400).collect();

    let carriers: Vec<SpectrumCarrierBadge> = (0..64usize)
        .map(|i| SpectrumCarrierBadge {
            channel_id: format!("ch_{i:02}"),
            label: format!("通道 {}", i + 1),
            freq_khz: start_khz + 4_000 + (i as u32) * 3_400,
            is_backup: i >= 56,
            has_conflict: i == 12 || i == 37,
        })
        .collect();

    RfSpectrumViewModel {
        viewport_start_khz: start_khz,
        viewport_end_khz: end_khz,
        noise_threshold_dbm: -85.0,
        scan_trace_khz_dbm,
        exclusions,
        imd_danger_khz,
        carriers,
        selected_channel_id: Some("ch_12".to_string()),
    }
}

#[test]
fn spectrum_ui_primitive_budget_and_four_themes() {
    let vm = build_full_load_vm();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut scene = Draw2dScene::new();
        let stats =
            render_rf_spectrum_coord_scene(&mut scene, 1280.0, 520.0, theme_id, tokens, &vm);
        assert!(stats.within_budget);
        assert!(stats.primitive_count > 0);
        assert!(stats.primitive_count <= RF_SPECTRUM_UI_MAX_PRIMITIVES);
        assert_eq!(stats.primitive_count, scene.len());
        assert_eq!(stats.rendered_carriers, 64);
        assert_eq!(stats.rendered_exclusions, 6);
    }
}

#[test]
fn empty_and_invalid_inputs_stay_safe_and_bounded() {
    let vm = RfSpectrumViewModel {
        viewport_start_khz: 650_000,
        viewport_end_khz: 500_000,
        noise_threshold_dbm: f32::NAN,
        scan_trace_khz_dbm: vec![(500_000, f32::INFINITY), (520_000, f32::NEG_INFINITY)],
        exclusions: vec![SpectrumExclusionBlock {
            channel_number: 22,
            start_khz: 550_000,
            end_khz: 540_000,
        }],
        imd_danger_khz: vec![999_999],
        carriers: vec![SpectrumCarrierBadge {
            channel_id: "out_of_band".to_string(),
            label: "越界".to_string(),
            freq_khz: 900_000,
            is_backup: false,
            has_conflict: false,
        }],
        selected_channel_id: None,
    };
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut scene = Draw2dScene::new();
    let stats =
        render_rf_spectrum_coord_scene(&mut scene, f32::NAN, -10.0, DawThemeId::Dark, tokens, &vm);
    assert!(stats.within_budget);
    assert!(stats.primitive_count > 0);
    assert_eq!(stats.rendered_carriers, 0);
    assert_eq!(stats.rendered_exclusions, 0);
}

#[test]
fn copy_catalog_contains_expected_chinese_entries() {
    assert_eq!(UI_COPY_CATALOG.len(), 14);
    assert_eq!(lookup_copy("panel_title"), "无线射频频谱协调器");
    assert_eq!(
        lookup_copy("status_clean"),
        "频谱零冲突，互调保护带全部满足"
    );
    for &(_key, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(!text.bytes().any(|b| b.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let files = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("render.rs"),
    ];
    let banned_tokens = [
        "unsafe",
        "extern",
        "HashMap",
        "HashSet",
        "unwrap(",
        "expect(",
        "panic!(",
        "todo!(",
        "unimplemented!(",
        "Draw2dColor::Rgba",
        "//",
        "/*",
    ];
    for content in files {
        for token in banned_tokens {
            assert!(!content.contains(token));
        }
    }
}
