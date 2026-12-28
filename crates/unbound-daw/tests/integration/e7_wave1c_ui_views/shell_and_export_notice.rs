use std::path::PathBuf;

use unbound_app::prelude::AppRuntime;
use unbound_daw::bridge::ExportState;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::layout::format_export_acoustic_badge;
use unbound_daw::views::meters::format_status_bar_export_notice;
use unbound_daw_core::acoustic::{ExportAcousticSummary, SILENCE_DBFS};
use unbound_daw_core::tempo_map::AudioStretchMode;
use unbound_daw_dsp::build_demo_project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use super::helpers::{E7ShellHarnessApp, sample_export_summary};

#[test]
fn status_bar_export_notice_reuses_compact_loudness_source_of_truth() {
    assert_eq!(
        format_status_bar_export_notice(&ExportState::Idle, None),
        "就绪：可播放、编曲或导出 WAV"
    );
    assert_eq!(
        format_status_bar_export_notice(
            &ExportState::Failed {
                message: "磁盘已满".to_string()
            },
            None
        ),
        "导出失败：磁盘已满"
    );

    let completed = ExportState::Completed {
        path: PathBuf::from("/tmp/demo_mix.wav"),
        bytes: 204_800,
    };
    assert_eq!(
        format_status_bar_export_notice(&completed, None),
        "已导出 demo_mix.wav（200 KB）"
    );

    let clean = sample_export_summary(false);
    let expected_loudness = clean.format_compact_loudness();
    let status_clean = format_status_bar_export_notice(&completed, Some(&clean));
    assert_eq!(
        status_clean,
        format!("已导出 demo_mix.wav（200 KB · {expected_loudness}）")
    );
    let toast_badge = format_export_acoustic_badge(204_800, &clean);
    assert!(toast_badge.contains(&expected_loudness));

    let clipped = sample_export_summary(true);
    let status_clipped = format_status_bar_export_notice(&completed, Some(&clipped));
    assert!(status_clipped.contains(&clipped.format_compact_loudness()));
    assert!(status_clipped.contains("存在削波"));

    let silent = ExportAcousticSummary {
        integrated_lufs: SILENCE_DBFS,
        lufs_gated: false,
        true_peak_dbtp: -96.0,
        ..clean
    };
    let status_silent = format_status_bar_export_notice(&completed, Some(&silent));
    assert!(status_silent.contains(&silent.format_compact_loudness()));
}

#[test]
fn workspace_shell_renders_expanded_tempo_track_and_export_loudness_in_dark_and_light() {
    let project = (*build_demo_project().expect("demo project")).clone();
    for (theme, width, height) in [
        (ThemeKind::Dark, 1280.0, 800.0),
        (ThemeKind::Light, 1280.0, 800.0),
        (ThemeKind::Dark, 1024.0, 720.0),
    ] {
        let mut workspace = WorkspaceViewState::default();
        workspace.tempo_track.expanded = true;
        workspace.tempo_track.selected_stretch_mode = AudioStretchMode::TransientPhaseVocoder;
        workspace.last_export_summary = Some(sample_export_summary(false));

        let app = E7ShellHarnessApp {
            project: project.clone(),
            workspace,
            theme,
            viewport_width: width,
            viewport_height: height,
            export_state: ExportState::Completed {
                path: PathBuf::from("/tmp/final.wav"),
                bytes: 512_000,
            },
        };
        let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
        let _ = runtime.tick(0.016);
    }
}
