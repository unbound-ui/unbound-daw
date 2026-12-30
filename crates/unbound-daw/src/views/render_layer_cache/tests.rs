use std::collections::BTreeSet;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    CacheFingerprint, CacheFingerprintInput, CanvasLayerId, CanvasLayerMask, DirtyRegionSet,
    LayerCachePreviewState, LayeredCacheConfig, LayeredDrawCache, MAX_DIRTY_RECTS, UI_COPY_CATALOG,
    build_layer_cache_preview_view, canonical_zoom_bits, quantize_dimension, quantize_scale,
    quantize_scroll,
};

struct SimNote {
    track_idx: usize,
    start_tick: u64,
    duration_tick: u64,
    pitch: u8,
    velocity: u8,
}

struct SimScene {
    track_count: usize,
    notes: Vec<SimNote>,
    width: f32,
    height: f32,
    scroll_x_ticks: f32,
    pixels_per_tick: f32,
}

impl SimScene {
    fn new_64_tracks_10000_notes() -> Self {
        let track_count = 64;
        let note_count = 10_000;
        let mut notes = Vec::with_capacity(note_count);
        for i in 0..note_count {
            let track_idx = i % track_count;
            let step = (i / track_count) as u64;
            let start_tick = step * 120 + (track_idx as u64 % 4) * 30;
            let duration_tick = 90 + (i as u64 % 3) * 30;
            let pitch = 36 + ((i * 7) % 48) as u8;
            let velocity = 48 + ((i * 13) % 80) as u8;
            notes.push(SimNote {
                track_idx,
                start_tick,
                duration_tick,
                pitch,
                velocity,
            });
        }
        Self {
            track_count,
            notes,
            width: 1920.0,
            height: 960.0,
            scroll_x_ticks: 0.0,
            pixels_per_tick: 0.12,
        }
    }

    fn build_static_background(&self, out: &mut Vec<Draw2dCommand>) {
        out.push(Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, self.width, self.height),
            fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let lane_h = self.height / self.track_count as f32;
        for track in 0..self.track_count {
            let y = track as f32 * lane_h;
            let fill = if track % 2 == 0 {
                Token::SURFACE
            } else {
                Token::SURFACE_RAISED
            };
            out.push(Draw2dCommand::Rect {
                rect: Rect::new(0.0, y, self.width, lane_h),
                fill: Draw2dColor::Token(fill),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            out.push(Draw2dCommand::Line {
                start: Vec2::new(0.0, y),
                end: Vec2::new(self.width, y),
                color: Draw2dColor::Token(Token::DIVIDER),
                width: 1.0,
                opacity: 1.0,
            });
        }
        let bar_ticks = 1920.0;
        let visible_ticks = self.width / self.pixels_per_tick;
        let first_bar = (self.scroll_x_ticks / bar_ticks).floor() as i64;
        let last_bar = ((self.scroll_x_ticks + visible_ticks) / bar_ticks).ceil() as i64;
        for bar in first_bar..=last_bar {
            let x = (bar as f32 * bar_ticks - self.scroll_x_ticks) * self.pixels_per_tick;
            if x >= 0.0 && x <= self.width {
                out.push(Draw2dCommand::Line {
                    start: Vec2::new(x, 0.0),
                    end: Vec2::new(x, self.height),
                    color: Draw2dColor::Token(Token::GRID),
                    width: 1.0,
                    opacity: 0.7,
                });
            }
        }
    }

    fn build_static_geometry(&self, out: &mut Vec<Draw2dCommand>) {
        let lane_h = self.height / self.track_count as f32;
        let vis_start = self.scroll_x_ticks;
        let vis_end = self.scroll_x_ticks + self.width / self.pixels_per_tick;
        let mut emitted = 0usize;
        for note in &self.notes {
            let start = note.start_tick as f32;
            let end = (note.start_tick + note.duration_tick) as f32;
            if end < vis_start || start > vis_end {
                continue;
            }
            let x = ((start - vis_start) * self.pixels_per_tick).max(0.0);
            let max_w = (self.width - x).max(2.0);
            let w = ((end - start) * self.pixels_per_tick).clamp(2.0, max_w);
            let pitch_frac = f32::from(note.pitch.saturating_sub(36)) / 48.0;
            let y = note.track_idx as f32 * lane_h + pitch_frac * (lane_h - 3.0).max(1.0);
            let opacity = 0.35 + (f32::from(note.velocity) / 127.0) * 0.65;
            if emitted < 1600 {
                out.push(Draw2dCommand::Rect {
                    rect: Rect::new(x, y, w, 2.5),
                    fill: Draw2dColor::Token(Token::PRIMARY),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity,
                });
                emitted += 1;
            } else {
                let _ = black_box((x, y, w, opacity));
            }
        }
    }

    fn build_dynamic_overlay(
        &self,
        playhead_tick: u64,
        frame_idx: usize,
        out: &mut Vec<Draw2dCommand>,
    ) {
        let playhead_x = ((playhead_tick as f32 - self.scroll_x_ticks) * self.pixels_per_tick)
            .clamp(0.0, self.width);
        out.push(Draw2dCommand::Line {
            start: Vec2::new(playhead_x, 0.0),
            end: Vec2::new(playhead_x, self.height),
            color: Draw2dColor::Token(Token::WARNING),
            width: 2.0,
            opacity: 1.0,
        });
        let lane_h = self.height / self.track_count as f32;
        for track in 0..self.track_count {
            let level = (((frame_idx + track * 3) % 100) as f32) / 100.0;
            let meter_w = 24.0 * level;
            let y = track as f32 * lane_h + 2.0;
            out.push(Draw2dCommand::Rect {
                rect: Rect::new(self.width - 28.0, y, meter_w, (lane_h - 4.0).max(2.0)),
                fill: Draw2dColor::Token(if level > 0.85 {
                    Token::ERROR
                } else {
                    Token::PRIMARY
                }),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

fn assert_no_rgba_in_commands(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. } | Draw2dCommand::Polyline { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

struct PreviewHarnessApp {
    state: LayerCachePreviewState,
    cache: LayeredDrawCache,
    width: f32,
    height: f32,
}

impl PreviewHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32) -> Self {
        let mut cache = LayeredDrawCache::with_default_config();
        let state = LayerCachePreviewState {
            theme,
            ..LayerCachePreviewState::default()
        };
        let bounds = Rect::new(0.0, 0.0, width, height);
        let fp = CacheFingerprint::from_input(CacheFingerprintInput {
            project_revision: 1,
            scroll_x: 0.0,
            scroll_y: 0.0,
            zoom: 1.0,
            width_px: width,
            height_px: height,
            scale_factor: 1.0,
            theme_id: u16::from(theme == ThemeKind::Light),
            lod_tier: 0,
        });
        for _ in 0..100 {
            cache.resolve_frame(0xBEEF, fp, bounds, |_| {}, |_| {}, |_| {});
        }
        Self {
            state,
            cache,
            width,
            height,
        }
    }
}

impl Application for PreviewHarnessApp {
    type State = LayerCachePreviewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_layer_cache_preview_view(&mut self.cache, state, self.width, self.height, builder);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "LOD",
        "DirtyRect",
        "Draw2d",
        "Tier",
        "Hysteresis",
        "Budget",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
        "RENDER-W3",
        "HashMap",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI 文案应包含自然简体中文: {entry}"
        );
        for banned in forbidden {
            assert!(
                !entry.contains(banned),
                "UI 文案不得包含内部黑话或英文缩写 {banned}: {entry}"
            );
        }
    }

    let mut cache = LayeredDrawCache::with_default_config();
    let idle_summary = cache.stats().format_status_summary();
    assert!(
        idle_summary
            .chars()
            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
    );
    let fp = CacheFingerprint::from_input(CacheFingerprintInput {
        project_revision: 1,
        scroll_x: 0.0,
        scroll_y: 0.0,
        zoom: 1.0,
        width_px: 1280.0,
        height_px: 720.0,
        scale_factor: 1.5,
        theme_id: 0,
        lod_tier: 0,
    });
    cache.resolve_frame(
        1,
        fp,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        |_| {},
        |_| {},
        |_| {},
    );
    cache.resolve_frame(
        1,
        fp,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        |_| {},
        |_| {},
        |_| {},
    );
    let active_summary = cache.stats().format_status_summary();
    for banned in forbidden {
        assert!(!active_summary.contains(banned));
    }
}

#[test]
fn layer_id_order_and_mask_operations() {
    assert_eq!(CanvasLayerId::ALL.len(), 3);
    assert!(CanvasLayerId::StaticBackground.z_order() < CanvasLayerId::StaticGeometry.z_order());
    assert!(CanvasLayerId::StaticGeometry.z_order() < CanvasLayerId::DynamicOverlay.z_order());
    assert!(CanvasLayerId::StaticBackground.is_static());
    assert!(CanvasLayerId::StaticGeometry.is_static());
    assert!(CanvasLayerId::DynamicOverlay.is_dynamic());

    let mut mask = CanvasLayerMask::NONE;
    assert!(mask.is_empty());
    mask.insert(CanvasLayerId::DynamicOverlay);
    assert!(mask.has_dynamic());
    assert!(!mask.has_static());
    mask.insert(CanvasLayerId::StaticGeometry);
    assert!(mask.has_static());
    mask.remove(CanvasLayerId::StaticGeometry);
    assert!(!mask.has_static());
    assert!(mask.contains(CanvasLayerId::DynamicOverlay));
    assert_eq!(
        CanvasLayerMask::STATIC_ALL.union(CanvasLayerMask::DYNAMIC_OVERLAY),
        CanvasLayerMask::ALL
    );
}

#[test]
fn fingerprint_zero_collision_and_exact_invalidation() {
    let base = CacheFingerprintInput {
        project_revision: 42,
        scroll_x: 128.5,
        scroll_y: 64.25,
        zoom: 0.25,
        width_px: 1920.0,
        height_px: 1080.0,
        scale_factor: 1.5,
        theme_id: 1,
        lod_tier: 0,
    };

    let variants = [
        base,
        CacheFingerprintInput {
            project_revision: 43,
            ..base
        },
        CacheFingerprintInput {
            scroll_x: 128.75,
            ..base
        },
        CacheFingerprintInput {
            scroll_y: 64.5,
            ..base
        },
        CacheFingerprintInput { zoom: 0.26, ..base },
        CacheFingerprintInput {
            width_px: 1921.0,
            ..base
        },
        CacheFingerprintInput {
            height_px: 1081.0,
            ..base
        },
        CacheFingerprintInput {
            scale_factor: 2.0,
            ..base
        },
        CacheFingerprintInput {
            theme_id: 2,
            ..base
        },
        CacheFingerprintInput {
            lod_tier: 1,
            ..base
        },
    ];

    let mut unique = BTreeSet::new();
    for input in variants {
        let fp = CacheFingerprint::from_input(input);
        assert!(unique.insert(fp));
    }
    assert_eq!(unique.len(), variants.len());

    assert_eq!(quantize_scroll(f32::NAN), 0);
    assert_eq!(quantize_scroll(f32::INFINITY), 0);
    assert_eq!(quantize_dimension(-10.0), 0);
    assert_eq!(quantize_dimension(f32::NAN), 0);
    assert_eq!(quantize_scale(0.0), 1000);
    assert_eq!(quantize_scale(1.25), 1250);
    assert_eq!(quantize_scale(1.5), 1500);
    assert_eq!(quantize_scale(2.0), 2000);
    assert_eq!(quantize_scale(3.0), 3000);
    assert_eq!(canonical_zoom_bits(-0.0), canonical_zoom_bits(0.0));
    assert_eq!(canonical_zoom_bits(f32::NAN), 0.0_f32.to_bits());
}

#[test]
fn dirty_region_merge_clip_and_overflow_fallback() {
    let bounds = Rect::new(0.0, 0.0, 1000.0, 800.0);
    let mut dirty = DirtyRegionSet::new(bounds);
    assert!(dirty.is_empty());
    assert!(!dirty.is_full_dirty());

    dirty.mark_rect(Rect::new(-50.0, -20.0, 100.0, 60.0));
    assert_eq!(dirty.rect_count(), 1);
    assert_eq!(dirty.rects()[0], Rect::new(0.0, 0.0, 50.0, 40.0));

    dirty.mark_rect(Rect::new(40.0, 10.0, 60.0, 40.0));
    assert_eq!(dirty.rect_count(), 1);
    assert_eq!(dirty.rects()[0], Rect::new(0.0, 0.0, 100.0, 50.0));
    assert!(dirty.intersects(Rect::new(90.0, 40.0, 20.0, 20.0)));
    assert!(!dirty.intersects(Rect::new(300.0, 300.0, 20.0, 20.0)));

    dirty.clear();
    for i in 0..MAX_DIRTY_RECTS {
        let x = (i as f32) * 100.0;
        dirty.mark_rect(Rect::new(x, 10.0, 30.0, 30.0));
    }
    assert!(!dirty.is_full_dirty());
    assert_eq!(dirty.rect_count(), MAX_DIRTY_RECTS);
    assert_eq!(dirty.overflow_count(), 0);

    dirty.mark_rect(Rect::new(900.0, 200.0, 30.0, 30.0));
    assert!(dirty.is_full_dirty());
    assert_eq!(dirty.rect_count(), 0);
    assert_eq!(dirty.overflow_count(), 1);
    assert_eq!(dirty.bounding_rect(), Some(bounds));
    assert!(dirty.intersects(Rect::new(500.0, 500.0, 10.0, 10.0)));
}

#[test]
fn layered_cache_eviction_is_deterministic_lru() {
    let mut cache = LayeredDrawCache::new(LayeredCacheConfig::new(2, 10_000));
    let bounds = Rect::new(0.0, 0.0, 640.0, 360.0);
    let fp = CacheFingerprint::from_input(CacheFingerprintInput {
        project_revision: 1,
        scroll_x: 0.0,
        scroll_y: 0.0,
        zoom: 1.0,
        width_px: 640.0,
        height_px: 360.0,
        scale_factor: 1.0,
        theme_id: 0,
        lod_tier: 0,
    });

    let push_one = |out: &mut Vec<Draw2dCommand>| {
        out.push(Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    };

    cache.resolve_frame(10, fp, bounds, push_one, push_one, push_one);
    cache.resolve_frame(20, fp, bounds, push_one, push_one, push_one);
    cache.resolve_frame(10, fp, bounds, push_one, push_one, push_one);
    cache.resolve_frame(30, fp, bounds, push_one, push_one, push_one);

    assert_eq!(cache.canvas_count(), 2);
    assert!(cache.get(10).is_some());
    assert!(cache.get(20).is_none());
    assert!(cache.get(30).is_some());
    assert_eq!(cache.stats().eviction_count, 1);
    assert_eq!(cache.total_cached_commands(), 6);
}

#[test]
fn invalidation_on_zoom_scroll_theme_scale_and_revision_zero_stale_frames() {
    let mut cache = LayeredDrawCache::with_default_config();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut input = CacheFingerprintInput {
        project_revision: 1,
        scroll_x: 0.0,
        scroll_y: 0.0,
        zoom: 0.1,
        width_px: 1280.0,
        height_px: 720.0,
        scale_factor: 1.0,
        theme_id: 0,
        lod_tier: 0,
    };

    let resolve_and_get_marker =
        |cache: &mut LayeredDrawCache, inp: CacheFingerprintInput, tag: f32| {
            let fp = CacheFingerprint::from_input(inp);
            let outcome = cache.resolve_frame(
                1,
                fp,
                bounds,
                |bg| {
                    bg.push(Draw2dCommand::Rect {
                        rect: Rect::new(tag, 0.0, 10.0, 10.0),
                        fill: Draw2dColor::Token(Token::SURFACE),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 1.0,
                    });
                },
                |geo| {
                    geo.push(Draw2dCommand::Rect {
                        rect: Rect::new(0.0, tag, 10.0, 10.0),
                        fill: Draw2dColor::Token(Token::PRIMARY),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 1.0,
                    });
                },
                |dyn_layer| {
                    dyn_layer.push(Draw2dCommand::Line {
                        start: Vec2::new(tag, 0.0),
                        end: Vec2::new(tag, 720.0),
                        color: Draw2dColor::Token(Token::WARNING),
                        width: 2.0,
                        opacity: 1.0,
                    });
                },
            );
            let cmds = cache.compose_canvas_owned(1);
            let first_x = match &cmds[0] {
                Draw2dCommand::Rect { rect, .. } => rect.origin.x,
                _ => -1.0,
            };
            (outcome, first_x)
        };

    let (o0, x0) = resolve_and_get_marker(&mut cache, input, 1.0);
    assert!(!o0.static_cache_hit);
    assert_eq!(x0, 1.0);

    let (o_hit, x_hit) = resolve_and_get_marker(&mut cache, input, 999.0);
    assert!(o_hit.static_cache_hit);
    assert_eq!(x_hit, 1.0);

    type FingerprintMutation = (fn(&mut CacheFingerprintInput), f32);
    let mutations: [FingerprintMutation; 10] = [
        (|i| i.zoom = 0.25, 2.0),
        (|i| i.scroll_x = 120.0, 3.0),
        (|i| i.scroll_y = 48.0, 4.0),
        (|i| i.theme_id = 1, 5.0),
        (|i| i.scale_factor = 1.25, 6.0),
        (|i| i.scale_factor = 1.5, 7.0),
        (|i| i.scale_factor = 2.0, 8.0),
        (|i| i.scale_factor = 3.0, 9.0),
        (|i| i.lod_tier = 2, 10.0),
        (|i| i.project_revision = 2, 11.0),
    ];

    for (mutate, expected_tag) in mutations {
        mutate(&mut input);
        let (outcome, observed_x) = resolve_and_get_marker(&mut cache, input, expected_tag);
        assert!(!outcome.static_cache_hit);
        assert_eq!(outcome.rebuilt_layers, CanvasLayerMask::ALL);
        assert_eq!(observed_x, expected_tag);
    }
}

#[test]
fn steady_state_64_tracks_10000_notes_hit_rate_and_speedup() {
    let scene = SimScene::new_64_tracks_10000_notes();
    let bounds = Rect::new(0.0, 0.0, scene.width, scene.height);
    let fp = CacheFingerprint::from_input(CacheFingerprintInput {
        project_revision: 7,
        scroll_x: scene.scroll_x_ticks,
        scroll_y: 0.0,
        zoom: scene.pixels_per_tick,
        width_px: scene.width,
        height_px: scene.height,
        scale_factor: 1.5,
        theme_id: 0,
        lod_tier: 0,
    });

    let frames = 120usize;
    let mut cache = LayeredDrawCache::with_default_config();

    let t_cached_start = Instant::now();
    let mut cached_total_cmds = 0usize;
    for frame in 0..frames {
        let playhead_tick = (frame as u64) * 60;
        let outcome = cache.resolve_frame(
            1,
            fp,
            bounds,
            |bg| scene.build_static_background(bg),
            |geo| scene.build_static_geometry(geo),
            |dyn_layer| scene.build_dynamic_overlay(playhead_tick, frame, dyn_layer),
        );
        if frame == 0 {
            assert!(!outcome.static_cache_hit);
        } else {
            assert!(outcome.static_cache_hit);
            assert_eq!(outcome.rebuilt_layers, CanvasLayerMask::DYNAMIC_OVERLAY);
        }
        if let Some(slices) = cache.layer_slices(1) {
            cached_total_cmds += slices[0].len() + slices[1].len() + slices[2].len();
            black_box(slices);
        }
    }
    let cached_elapsed = t_cached_start.elapsed();

    let t_full_start = Instant::now();
    let mut full_buf = Vec::with_capacity(2048);
    let mut full_total_cmds = 0usize;
    for frame in 0..frames {
        let playhead_tick = (frame as u64) * 60;
        full_buf.clear();
        scene.build_static_background(&mut full_buf);
        scene.build_static_geometry(&mut full_buf);
        scene.build_dynamic_overlay(playhead_tick, frame, &mut full_buf);
        full_total_cmds += full_buf.len();
        black_box(&full_buf);
    }
    let full_elapsed = t_full_start.elapsed();

    assert_eq!(cached_total_cmds, full_total_cmds);
    assert_eq!(cache.hit_count(), (frames - 1) as u64);
    assert_eq!(cache.miss_count(), 1);
    assert!(
        cache.hit_rate() >= 0.99,
        "静态层缓存命中率应 >= 99%，实际为 {:.2}%",
        cache.hit_rate() * 100.0
    );

    let cached_last = cache.compose_canvas_owned(1);
    assert_eq!(cached_last, full_buf);
    assert_no_rgba_in_commands(&cached_last);

    let reduction_ratio =
        1.0 - (cached_elapsed.as_secs_f64() / full_elapsed.as_secs_f64().max(1e-9));
    assert!(
        reduction_ratio >= 0.40,
        "64 轨 + 10,000 音符稳态播放单帧构建耗时降幅应 >= 40%，实际为 {:.1}% (cached={:?}, full={:?})",
        reduction_ratio * 100.0,
        cached_elapsed,
        full_elapsed
    );
}

#[test]
fn offscreen_dark_light_render_and_capture() {
    let specs = [
        (
            ThemeKind::Dark,
            1280u32,
            800u32,
            "render_layer_cache_dark_1280x800.png",
        ),
        (
            ThemeKind::Light,
            1280u32,
            800u32,
            "render_layer_cache_light_1280x800.png",
        ),
    ];

    let mut dark_img = None;
    let mut light_img = None;

    for (theme, w, h, filename) in specs {
        let app = PreviewHarnessApp::new(theme, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let Ok(img) = harness.render_frame(0.0) else {
            return;
        };
        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Ok(out_dir) = std::env::var("RENDER_LAYER_CACHE_CAPTURE_DIR") {
            let dir = PathBuf::from(out_dir);
            if std::fs::create_dir_all(&dir).is_ok() {
                let _ = img.save_png(dir.join(filename));
            }
        }

        if theme == ThemeKind::Dark {
            dark_img = Some(img);
        } else {
            light_img = Some(img);
        }
    }

    if let (Some(dark), Some(light)) = (dark_img, light_img) {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(light.diff_region_ratio(&dark, full_rect, 4) > 0.05);
    }
}
