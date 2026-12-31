use std::collections::BTreeSet;

use crate::views::iem_personal_mixer_ui::{
    DRAW2D_PRIMITIVE_BUDGET, IemBusSnapshot, IemChannelKind, IemChannelStripState,
    IemPersonalMixerViewState, IemProtectionHudState, UI_COPY_CATALOG,
    build_iem_personal_mixer_primitives,
};
use crate::views::studio_theme::DawThemeId;

#[test]
fn all_four_themes_render_within_budget_and_differ() {
    let state = IemPersonalMixerViewState::default();
    let viewport = [0.0, 0.0, 1280.0, 720.0];
    let mut signatures = BTreeSet::new();

    for theme in DawThemeId::ALL {
        let primitives = build_iem_personal_mixer_primitives(&state, theme, viewport);
        assert!(!primitives.is_empty());
        assert!(primitives.len() <= DRAW2D_PRIMITIVE_BUDGET);
        signatures.insert(format!("{:?}", primitives.first()));
    }

    assert_eq!(signatures.len(), 4);
}

#[test]
fn stress_state_16_buses_32_sends_respects_budget() {
    let mut buses = Vec::new();
    for b in 0..16_u32 {
        let mut channels = Vec::new();
        for c in 0..32_u32 {
            channels.push(IemChannelStripState {
                source_id: c,
                kind: match c % 7 {
                    0 => IemChannelKind::ClickTrack,
                    1 => IemChannelKind::VoiceCue,
                    2 => IemChannelKind::BackingTracks,
                    3 => IemChannelKind::LiveVocal,
                    4 => IemChannelKind::LiveDrums,
                    5 => IemChannelKind::LiveInstrument,
                    _ => IemChannelKind::AudienceAmbience,
                },
                label_zh: format!("通道{}", c + 1),
                gain_db: -6.0 + (c as f32 * 0.25),
                pan: -1.0 + (c as f32 / 16.0),
                muted: c % 5 == 0,
                solo: c == 0,
                meter_l_dbfs: -12.0,
                meter_r_dbfs: -11.0,
                duck_target: c % 3 == 0,
            });
        }
        buses.push(IemBusSnapshot {
            bus_id: format!("iem-{b}"),
            musician_name_zh: format!("乐手{}", b + 1),
            role_label_zh: "现场".to_string(),
            stereo_mode: true,
            click_to_left_split: b % 2 == 0,
            master_gain_db: -1.0,
            protection: IemProtectionHudState {
                enabled: true,
                ceiling_dbfs: -1.0,
                limiter_gr_db: -6.5,
                peak_l_dbfs: -0.8,
                peak_r_dbfs: -1.2,
                cue_duck_active: true,
                sustained_warning: b % 3 == 0,
                release_ms: 90.0,
                exposure_ratio: 0.92,
            },
            channels,
        });
    }

    let state = IemPersonalMixerViewState {
        preset_id: "压力测试".to_string(),
        active_bus_index: 0,
        scroll_channel_offset: 0,
        buses,
    };

    for theme in DawThemeId::ALL {
        let primitives =
            build_iem_personal_mixer_primitives(&state, theme, [0.0, 0.0, 1440.0, 900.0]);
        assert!(!primitives.is_empty());
        assert!(primitives.len() <= DRAW2D_PRIMITIVE_BUDGET);
        assert!(primitives.len() <= 1000);
    }
}

#[test]
fn empty_state_and_invalid_viewports_are_safe() {
    let empty = IemPersonalMixerViewState::empty();
    let p_empty =
        build_iem_personal_mixer_primitives(&empty, DawThemeId::Dark, [0.0, 0.0, 960.0, 600.0]);
    assert!(!p_empty.is_empty());
    assert!(p_empty.len() <= DRAW2D_PRIMITIVE_BUDGET);

    let default_state = IemPersonalMixerViewState::default();
    assert!(
        build_iem_personal_mixer_primitives(
            &default_state,
            DawThemeId::Dark,
            [0.0, 0.0, 0.0, 600.0]
        )
        .is_empty()
    );
    assert!(
        build_iem_personal_mixer_primitives(
            &default_state,
            DawThemeId::Dark,
            [0.0, 0.0, 600.0, -5.0]
        )
        .is_empty()
    );
    assert!(
        build_iem_personal_mixer_primitives(
            &default_state,
            DawThemeId::Dark,
            [f32::NAN, 0.0, 600.0, 400.0]
        )
        .is_empty()
    );
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut keys = BTreeSet::new();
    let traditional_samples = [
        '節', '語', '監', '聽', '總', '線', '單', '聲', '立', '體', '靜', '獨', '護', '限', '減',
        '警', '啟', '觸', '軌', '場', '樂', '觀', '眾', '環', '暫', '無', '摺', '疊',
    ];

    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(keys.insert(*key));
        assert!(!value.is_empty());
        let has_han = value
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_han);
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(!value.chars().any(|ch| traditional_samples.contains(&ch)));
    }
}

#[test]
fn static_redlines_are_clean() {
    let mod_src = include_str!("mod.rs");
    let copy_src = include_str!("copy.rs");
    let state_src = include_str!("state.rs");
    let render_src = include_str!("render.rs");
    let tests_src = include_str!("tests.rs");

    let all_files = [mod_src, copy_src, state_src, render_src, tests_src];
    let prod_files = [mod_src, copy_src, state_src, render_src];

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let rgba_literal = concat!("Draw2dColor", "::", "Rgba");
    let kw_unsafe = concat!("un", "safe");
    let kw_extern = concat!("ex", "tern");
    let kw_hashmap = concat!("Hash", "Map");
    let kw_hashset = concat!("Hash", "Set");
    let kw_unwrap = concat!(".un", "wrap(");
    let kw_expect = concat!(".ex", "pect(");
    let kw_panic = concat!("pa", "nic!");
    let kw_todo = concat!("to", "do!");
    let kw_unimpl = concat!("unimple", "mented!");

    for src in all_files {
        assert!(!src.contains(line_comment));
        assert!(!src.contains(block_comment));
        assert!(!src.contains(rgba_literal));
        assert!(!src.contains(kw_unsafe));
        assert!(!src.contains(kw_extern));
        assert!(!src.contains(kw_hashmap));
        assert!(!src.contains(kw_hashset));
    }

    for src in prod_files {
        assert!(!src.contains(kw_unwrap));
        assert!(!src.contains(kw_expect));
        assert!(!src.contains(kw_panic));
        assert!(!src.contains(kw_todo));
        assert!(!src.contains(kw_unimpl));
    }
}
