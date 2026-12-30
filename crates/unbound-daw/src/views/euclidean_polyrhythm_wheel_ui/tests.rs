use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_app::{AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::euclidean_polyrhythm_wheel_ui::copy::UI_COPY_CATALOG;
use crate::views::euclidean_polyrhythm_wheel_ui::geometry::{
    HitTarget, WheelLayout, angle_to_rotation_step, bjorklund_pattern, hit_test_wheel, polar_point,
    rotate_pattern, step_angle_rad,
};
use crate::views::euclidean_polyrhythm_wheel_ui::theme_adapter::wheel_contrast_pairs;
use crate::views::euclidean_polyrhythm_wheel_ui::{
    EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES, EuclideanPolyrhythmWheelView, EuclideanWheelAction,
    EuclideanWheelProps, KEY_EUCLIDEAN_WHEEL_CANVAS, KEY_EUCLIDEAN_WHEEL_ROOT, MAX_WHEEL_LANES,
    MAX_WHEEL_STEPS, apply_wheel_action, build_euclidean_wheel_view, render_euclidean_wheel_canvas,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct WheelTestApp {
    props: EuclideanWheelProps,
    width: f32,
    height: f32,
}

impl WheelTestApp {
    fn new(props: EuclideanWheelProps, width: f32, height: f32) -> Self {
        Self {
            props,
            width,
            height,
        }
    }
}

impl Application for WheelTestApp {
    type State = EuclideanWheelProps;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.props.clone()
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
        let tokens = StudioThemeTokens::for_theme(state.theme_id);
        build_euclidean_wheel_view(state, tokens, self.width, self.height, builder);
    }
}

fn module_source_files() -> Vec<PathBuf> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/euclidean_polyrhythm_wheel_ui");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("read module dir")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("rs"))
        .collect();
    files.sort();
    files
}

fn rect_inside_bounds(rect: Rect, width: f32, height: f32) -> bool {
    rect.origin.x >= -0.5
        && rect.origin.y >= -0.5
        && rect.origin.x + rect.size.x <= width + 0.5
        && rect.origin.y + rect.size.y <= height + 0.5
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let ax2 = a.origin.x + a.size.x;
    let ay2 = a.origin.y + a.size.y;
    let bx2 = b.origin.x + b.size.x;
    let by2 = b.origin.y + b.size.y;
    a.origin.x < bx2 && ax2 > b.origin.x && a.origin.y < by2 && ay2 > b.origin.y
}

#[test]
fn source_hygiene_guard() {
    let files = module_source_files();
    assert_eq!(files.len(), 7);

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let raw_rgba = concat!("Draw2dColor::", "Rgba");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_call = concat!("pan", "ic!(");
    let todo_call = concat!("to", "do!(");
    let unimpl_call = concat!("unimple", "mented!(");

    for path in files {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let content = fs::read_to_string(&path).expect("read source file");
        assert!(
            !content.contains(line_comment),
            "forbidden comment in {name}"
        );
        assert!(
            !content.contains(block_comment),
            "forbidden block in {name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden keyword-u in {name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden keyword-e in {name}"
        );
        assert!(!content.contains(hash_map), "forbidden map in {name}");
        assert!(!content.contains(hash_set), "forbidden set in {name}");
        assert!(!content.contains(raw_rgba), "forbidden color in {name}");
        if name != "tests.rs" {
            assert!(!content.contains(unwrap_call), "forbidden unwrap in {name}");
            assert!(!content.contains(expect_call), "forbidden expect in {name}");
            assert!(!content.contains(panic_call), "forbidden panic in {name}");
            assert!(!content.contains(todo_call), "forbidden todo in {name}");
            assert!(!content.contains(unimpl_call), "forbidden unimpl in {name}");
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "DTO",
        "SSOT",
        "Draw2d",
        "Wave-",
        "POLYGEN",
        "TODO",
        "FIXME",
        "HitTest",
        "Offscreen",
        "Rust",
        "Vulkan",
        "crate",
        "struct",
        "enum",
        "props",
        "action",
        "Wheel",
        "Euclidean",
        "Polyrhythm",
        "Step",
        "Pulse",
        "Ratchet",
        "Mute",
        "Solo",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.text.trim().is_empty(), "empty copy {}", entry.id);
        let has_cjk = entry
            .text
            .chars()
            .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch));
        assert!(
            has_cjk,
            "copy {} missing Chinese characters: {}",
            entry.id, entry.text
        );
        for token in forbidden {
            assert!(
                !entry.text.contains(token),
                "copy {} leaked forbidden token {}: {}",
                entry.id,
                token,
                entry.text
            );
        }
    }
}

#[test]
fn worst_case_8x64_primitive_budget_1280x800() {
    let props = EuclideanWheelProps::worst_case_8x64(DawThemeId::Dark);
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let cmds = render_euclidean_wheel_canvas(&props, tokens, 1280.0, 800.0);
    assert!(!cmds.is_empty());
    assert!(
        cmds.len() <= EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES,
        "cmd len {} exceeded {}",
        cmds.len(),
        EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES
    );
    assert_eq!(props.lanes.len(), MAX_WHEEL_LANES);
    assert_eq!(props.lanes[0].steps, MAX_WHEEL_STEPS);
}

#[test]
fn worst_case_8x64_primitive_budget_1024x720() {
    let props = EuclideanWheelProps::worst_case_8x64(DawThemeId::HighContrast);
    let tokens = StudioThemeTokens::for_theme(DawThemeId::HighContrast);
    let cmds = render_euclidean_wheel_canvas(&props, tokens, 1024.0, 720.0);
    assert!(!cmds.is_empty());
    assert!(
        cmds.len() <= EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES,
        "cmd len {} exceeded {}",
        cmds.len(),
        EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES
    );
}

#[test]
fn layout_dual_viewport_no_overlap_and_in_bounds() {
    for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
        let layout = WheelLayout::compute(w, h);
        assert!(rect_inside_bounds(layout.header_rect, w, h));
        assert!(rect_inside_bounds(layout.wheel_card_rect, w, h));
        assert!(rect_inside_bounds(layout.strip_rect, w, h));
        assert!(rect_inside_bounds(layout.footer_rect, w, h));
        assert!(!rects_overlap(layout.wheel_card_rect, layout.strip_rect));
        assert!(!rects_overlap(layout.header_rect, layout.wheel_card_rect));
        assert!(!rects_overlap(layout.header_rect, layout.strip_rect));
        assert!(!rects_overlap(layout.wheel_card_rect, layout.footer_rect));
        assert!(!rects_overlap(layout.strip_rect, layout.footer_rect));
        assert!(layout.outer_radius > layout.inner_radius);
        assert!(layout.label_radius > layout.outer_radius);
    }
}

#[test]
fn four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let pairs = wheel_contrast_pairs(tokens);
        for (name, fg, bg, is_text) in pairs {
            let ratio = contrast_ratio(fg, bg);
            let min_ratio = if theme_id == DawThemeId::HighContrast {
                if is_text { 7.0 } else { 4.5 }
            } else if is_text {
                4.5
            } else {
                3.0
            };
            assert!(
                ratio >= min_ratio,
                "theme {:?} pair {} contrast {:.2} < {:.2}",
                theme_id,
                name,
                ratio,
                min_ratio
            );
        }
    }
}

#[test]
fn four_themes_produce_distinct_backgrounds() {
    let mut fills = Vec::new();
    for theme_id in DawThemeId::ALL {
        let props = EuclideanWheelProps::demo_studio(theme_id);
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let view = EuclideanPolyrhythmWheelView::new();
        let cmds = view.render_commands(&props, tokens, 1280.0, 800.0);
        assert!(!cmds.is_empty());
        if let Draw2dCommand::RoundedRect { fill, .. } = &cmds[0] {
            fills.push(*fill);
        } else {
            panic!("first command should be header background RoundedRect");
        }
    }
    assert_eq!(fills.len(), 4);
    for i in 0..fills.len() {
        for j in (i + 1)..fills.len() {
            assert_ne!(
                fills[i], fills[j],
                "themes {i} and {j} share identical fill"
            );
        }
    }
}

#[test]
fn bjorklund_classic_rhythms() {
    let e38 = bjorklund_pattern(3, 8);
    assert_eq!(e38.iter().filter(|&&b| b).count(), 3);
    assert_eq!(e38.len(), 8);

    let e58 = bjorklund_pattern(5, 8);
    assert_eq!(e58.iter().filter(|&&b| b).count(), 5);
    assert_eq!(e58.len(), 8);

    let e516 = bjorklund_pattern(5, 16);
    assert_eq!(e516.iter().filter(|&&b| b).count(), 5);
    assert_eq!(e516.len(), 16);

    let e712 = bjorklund_pattern(7, 12);
    assert_eq!(e712.iter().filter(|&&b| b).count(), 7);
    assert_eq!(e712.len(), 12);

    assert_eq!(bjorklund_pattern(0, 8), vec![false; 8]);
    assert_eq!(bjorklund_pattern(8, 8), vec![true; 8]);

    let rot = rotate_pattern(&[true, false, false, false], 2);
    assert_eq!(rot, vec![false, false, true, false]);
}

#[test]
fn polar_geometry_and_rotation_angles() {
    let center = Vec2::new(400.0, 400.0);
    let top = polar_point(center, 100.0, step_angle_rad(0, 16));
    assert!((top.x - 400.0).abs() < 0.01);
    assert!((top.y - 300.0).abs() < 0.01);

    let right = polar_point(center, 100.0, step_angle_rad(4, 16));
    assert!((right.x - 500.0).abs() < 0.01);
    assert!((right.y - 400.0).abs() < 0.01);

    assert_eq!(angle_to_rotation_step(center, top, 16), 0);
    assert_eq!(angle_to_rotation_step(center, right, 16), 4);
}

#[test]
fn hit_test_step_node_selection_across_all_8_lanes() {
    let props = EuclideanWheelProps::demo_studio(DawThemeId::Dark);
    let layout = WheelLayout::compute(1280.0, 800.0);
    for lane_idx in 0..MAX_WHEEL_LANES {
        let steps = props.lanes[lane_idx].steps;
        let target_step = steps / 2;
        let p = layout.step_point(lane_idx, MAX_WHEEL_LANES, target_step, steps);
        let hit = hit_test_wheel(&layout, &props, p);
        assert!(
            matches!(
                hit,
                Some(HitTarget::StepNode { lane_index, step_index })
                if lane_index == lane_idx && step_index == target_step
            ) || matches!(
                hit,
                Some(HitTarget::RotationHandle { lane_index }) if lane_index == props.selected_lane
            ),
            "unexpected hit {:?} for lane {} step {}",
            hit,
            lane_idx,
            target_step
        );
    }
}

#[test]
fn hit_test_rotation_handle_drag_clamping() {
    let mut props = EuclideanWheelProps::demo_studio(DawThemeId::Dark);
    let layout = WheelLayout::compute(1280.0, 800.0);
    let lane_idx = props.selected_lane;
    let (rotation, steps) = {
        let lane = &props.lanes[lane_idx];
        (lane.rotation, lane.steps)
    };
    let handle_pt = layout.rotation_handle_point(lane_idx, MAX_WHEEL_LANES, rotation, steps);
    assert_eq!(
        hit_test_wheel(&layout, &props, handle_pt),
        Some(HitTarget::RotationHandle {
            lane_index: lane_idx
        })
    );

    let dragged_step = angle_to_rotation_step(
        layout.wheel_center,
        polar_point(layout.wheel_center, 150.0, step_angle_rad(7, steps)),
        steps,
    );
    apply_wheel_action(
        &mut props,
        EuclideanWheelAction::SetRotation {
            lane_index: lane_idx,
            rotation: dragged_step + steps * 3,
        },
    );
    assert_eq!(props.lanes[lane_idx].rotation, dragged_step % steps);
}

#[test]
fn hit_test_lane_strip_controls_dispatch_actions() {
    let props = EuclideanWheelProps::demo_studio(DawThemeId::Light);
    let layout = WheelLayout::compute(1280.0, 800.0);
    let rect_center = |r: Rect| Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    assert_eq!(
        hit_test_wheel(&layout, &props, rect_center(layout.steps_inc_rect)),
        Some(HitTarget::StepsInc)
    );
    assert_eq!(
        hit_test_wheel(&layout, &props, rect_center(layout.pulses_dec_rect)),
        Some(HitTarget::PulsesDec)
    );
    assert_eq!(
        hit_test_wheel(&layout, &props, rect_center(layout.mute_btn_rect)),
        Some(HitTarget::MuteToggle)
    );
    assert_eq!(
        hit_test_wheel(&layout, &props, rect_center(layout.solo_btn_rect)),
        Some(HitTarget::SoloToggle)
    );
    assert_eq!(
        hit_test_wheel(&layout, &props, rect_center(layout.ratchet_btn_rects[2])),
        Some(HitTarget::RatchetMult(3))
    );
    assert_eq!(
        hit_test_wheel(&layout, &props, rect_center(layout.variation_slot_rects[3])),
        Some(HitTarget::VariationSlot(3))
    );
    assert_eq!(
        hit_test_wheel(&layout, &props, rect_center(layout.lane_row_rects[4])),
        Some(HitTarget::LaneRow { lane_index: 4 })
    );
}

#[test]
fn state_machine_action_application_and_bounds() {
    let mut props = EuclideanWheelProps::demo_studio(DawThemeId::Dark);
    apply_wheel_action(&mut props, EuclideanWheelAction::SelectLane(3));
    assert_eq!(props.selected_lane, 3);

    apply_wheel_action(
        &mut props,
        EuclideanWheelAction::SetSteps {
            lane_index: 3,
            steps: 99,
        },
    );
    assert_eq!(props.lanes[3].steps, MAX_WHEEL_STEPS);

    apply_wheel_action(
        &mut props,
        EuclideanWheelAction::SetPulses {
            lane_index: 3,
            pulses: 99,
        },
    );
    assert_eq!(props.lanes[3].pulses, MAX_WHEEL_STEPS);

    apply_wheel_action(
        &mut props,
        EuclideanWheelAction::SetPolymeterRatio {
            lane_index: 3,
            numerator: 0,
            denominator: 99,
        },
    );
    assert_eq!(props.lanes[3].ratio.numerator, 1);
    assert_eq!(props.lanes[3].ratio.denominator, 32);

    apply_wheel_action(
        &mut props,
        EuclideanWheelAction::SetRatchet {
            lane_index: 3,
            ratchet: 9,
        },
    );
    assert_eq!(props.lanes[3].ratchet, 4);

    apply_wheel_action(&mut props, EuclideanWheelAction::ToggleMute(3));
    assert!(props.lanes[3].muted);
    apply_wheel_action(&mut props, EuclideanWheelAction::ToggleSolo(3));
    assert!(props.lanes[3].solo);

    apply_wheel_action(&mut props, EuclideanWheelAction::SelectVariationSlot(6));
    assert_eq!(props.variation_slot, 2);

    apply_wheel_action(
        &mut props,
        EuclideanWheelAction::CycleStepProbability {
            lane_index: 3,
            step_index: 1,
        },
    );
    assert_eq!(props.selected_step, 1);
}

#[test]
fn probability_encoding_scales_node_radius_and_opacity() {
    let mut low = EuclideanWheelProps::demo_studio(DawThemeId::Dark);
    let mut high = low.clone();
    low.lanes.truncate(1);
    high.lanes.truncate(1);
    low.lanes[0].steps = 4;
    low.lanes[0].pulses = 4;
    low.lanes[0].step_probabilities = vec![0.1; 4];
    high.lanes[0].steps = 4;
    high.lanes[0].pulses = 4;
    high.lanes[0].step_probabilities = vec![1.0; 4];

    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let low_cmds = render_euclidean_wheel_canvas(&low, tokens, 1280.0, 800.0);
    let high_cmds = render_euclidean_wheel_canvas(&high, tokens, 1280.0, 800.0);

    let avg_circle_r = |cmds: &[Draw2dCommand]| -> f32 {
        let vals: Vec<f32> = cmds
            .iter()
            .filter_map(|cmd| match cmd {
                Draw2dCommand::Circle { radius, .. } if *radius > 2.5 && *radius < 9.5 => {
                    Some(*radius)
                }
                _ => None,
            })
            .collect();
        vals.iter().sum::<f32>() / vals.len().max(1) as f32
    };
    assert!(avg_circle_r(&high_cmds) > avg_circle_r(&low_cmds));
}

#[test]
fn view_builder_semantic_declarations() {
    let props = EuclideanWheelProps::demo_studio(DawThemeId::WarmAnalog);
    let app = WheelTestApp::new(props, 1280.0, 800.0);
    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
        return;
    };
    let _ = harness.render_frame(0.0).expect("render warm analog frame");
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_EUCLIDEAN_WHEEL_ROOT)
            .is_some()
    );
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_EUCLIDEAN_WHEEL_CANVAS)
            .is_some()
    );
}

#[test]
fn offscreen_render_four_themes_webp_export() {
    let capture_dir = std::env::var_os("EUCLIDEAN_WHEEL_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("01_euclidean_wheel_dark", DawThemeId::Dark, 1280u32, 800u32),
        (
            "02_euclidean_wheel_light",
            DawThemeId::Light,
            1280u32,
            800u32,
        ),
        (
            "03_euclidean_wheel_warm_analog",
            DawThemeId::WarmAnalog,
            1280u32,
            800u32,
        ),
        (
            "04_euclidean_wheel_high_contrast",
            DawThemeId::HighContrast,
            1024u32,
            720u32,
        ),
    ];

    let mut rendered_1280 = Vec::new();
    for (name, theme_id, width, height) in cases {
        let props = EuclideanWheelProps::demo_studio(theme_id);
        let app = WheelTestApp::new(props, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render euclidean wheel theme frame");
        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }
        if width == 1280 {
            rendered_1280.push(img);
        }
    }

    if rendered_1280.len() == 3 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[1], full_rect, 4) > 0.15);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[2], full_rect, 4) > 0.05);
    }
}
