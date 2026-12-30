use crate::notation_layout::input_contract::{
    AccidentalKind, ArticulationKind, BarlineStyle, DurationKind, NotationDocument,
};
use crate::notation_layout::ir::{EngravedMeasure, EngravedScore, EngravedSystem, StemDirection};
use crate::notation_layout::metrics::MM_PER_STAFF_SPACE;
use crate::notation_svg_export::glyphs::{
    ACCENT_PATH, NOTEHEAD_HALF_PATH, NOTEHEAD_SOLID_PATH, NOTEHEAD_WHOLE_PATH, REPEAT_DOT_RADIUS,
    STACCATO_RADIUS, TENUTO_PATH, accidental_path, clef_path, dynamic_glyph_paths, flag_path,
    jianpu_dash_count, jianpu_degree_from_midi, jianpu_digit_path, jianpu_underline_count,
    rest_path,
};
use crate::notation_svg_export::lead_sheet::{
    lookup_guitar_chord, lookup_piano_chord_pitch_classes, render_guitar_chord_svg,
    render_piano_chord_svg,
};
use crate::notation_svg_export::part_extractor::MultiMeasureRestRun;
use crate::notation_svg_export::xml_escape::escape_xml_text;
use crate::notation_svg_export::{
    ChordDiagramKind, SvgExportBundle, SvgExportError, SvgExportOptions, SvgPageArtifact,
    SvgPageThumbnailMeta, TemplateKind,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

struct SafeBounds {
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
}

impl SafeBounds {
    fn cx(&self, x: f32) -> f32 {
        x.clamp(self.min_x, self.max_x)
    }

    fn cy(&self, y: f32) -> f32 {
        y.clamp(self.min_y, self.max_y)
    }

    fn width(&self) -> f32 {
        (self.max_x - self.min_x).max(0.0)
    }
}

fn sp_to_mm(v: f32) -> f32 {
    v * MM_PER_STAFF_SPACE
}

fn draw_barline(
    buf: &mut String,
    x: f32,
    y_top: f32,
    y_bot: f32,
    style: BarlineStyle,
    bounds: &SafeBounds,
) -> usize {
    let bx = bounds.cx(x);
    let yt = bounds.cy(y_top);
    let yb = bounds.cy(y_bot);
    let mut count = 0usize;
    let mid = (yt + yb) * 0.5;
    match style {
        BarlineStyle::Single => {
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.26\"/>",
                bx, yt, bx, yb
            );
            count += 1;
        }
        BarlineStyle::Double => {
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
                bounds.cx(bx - 0.8),
                yt,
                bounds.cx(bx - 0.8),
                yb
            );
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
                bx, yt, bx, yb
            );
            count += 2;
        }
        BarlineStyle::Final => {
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
                bounds.cx(bx - 1.1),
                yt,
                bounds.cx(bx - 1.1),
                yb
            );
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.78\"/>",
                bx, yt, bx, yb
            );
            count += 2;
        }
        BarlineStyle::RepeatStart => {
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.78\"/>",
                bx, yt, bx, yb
            );
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
                bounds.cx(bx + 1.0),
                yt,
                bounds.cx(bx + 1.0),
                yb
            );
            let r = sp_to_mm(REPEAT_DOT_RADIUS);
            let dx = bounds.cx(bx + 2.0);
            let _ = writeln!(
                buf,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#111111\"/>",
                dx,
                bounds.cy(mid - 0.85),
                r
            );
            let _ = writeln!(
                buf,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#111111\"/>",
                dx,
                bounds.cy(mid + 0.85),
                r
            );
            count += 4;
        }
        BarlineStyle::RepeatEnd | BarlineStyle::RepeatBoth => {
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
                bounds.cx(bx - 1.0),
                yt,
                bounds.cx(bx - 1.0),
                yb
            );
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.78\"/>",
                bx, yt, bx, yb
            );
            let r = sp_to_mm(REPEAT_DOT_RADIUS);
            let dx = bounds.cx(bx - 2.0);
            let _ = writeln!(
                buf,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#111111\"/>",
                dx,
                bounds.cy(mid - 0.85),
                r
            );
            let _ = writeln!(
                buf,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#111111\"/>",
                dx,
                bounds.cy(mid + 0.85),
                r
            );
            count += 4;
        }
    }
    count
}

fn draw_multi_measure_rest(
    buf: &mut String,
    x_left: f32,
    x_right: f32,
    mid_y: f32,
    rest_count: u32,
    bounds: &SafeBounds,
) -> usize {
    let lx = bounds.cx(x_left + 1.8);
    let rx = bounds.cx(x_right - 1.8);
    let my = bounds.cy(mid_y);
    let bar_h = 1.6;
    let tick_h = 3.2;
    let mut count = 0usize;
    if rx > lx {
        let _ = writeln!(
            buf,
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"#111111\"/>",
            lx,
            bounds.cy(my - bar_h * 0.5),
            rx - lx,
            bar_h
        );
        let _ = writeln!(
            buf,
            "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.35\"/>",
            lx,
            bounds.cy(my - tick_h * 0.5),
            lx,
            bounds.cy(my + tick_h * 0.5)
        );
        let _ = writeln!(
            buf,
            "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.35\"/>",
            rx,
            bounds.cy(my - tick_h * 0.5),
            rx,
            bounds.cy(my + tick_h * 0.5)
        );
        count += 3;
    }
    let _ = writeln!(
        buf,
        "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.4\" font-family=\"sans-serif\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#111111\">{}</text>",
        bounds.cx((lx + rx) * 0.5),
        bounds.cy(my - 2.6),
        rest_count
    );
    count + 1
}

fn draw_key_signature(
    buf: &mut String,
    start_x: f32,
    top_y: f32,
    fifths: i8,
    bounds: &SafeBounds,
) -> usize {
    if fifths == 0 {
        return 0;
    }
    let (kind, offsets): (AccidentalKind, &[f32]) = if fifths > 0 {
        (AccidentalKind::Sharp, &[0.0, 1.5, -0.5, 1.0, 2.5, 0.5, 2.0])
    } else {
        (AccidentalKind::Flat, &[2.0, 0.5, 2.5, 1.0, 3.0, 1.5, 3.5])
    };
    let path = accidental_path(kind);
    let n = fifths.unsigned_abs().min(7) as usize;
    for (idx, off) in offsets.iter().take(n).enumerate() {
        let gx = bounds.cx(start_x + sp_to_mm(idx as f32 * 0.95));
        let gy = bounds.cy(top_y + sp_to_mm(*off));
        let _ = writeln!(
            buf,
            "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.18\"/></g>",
            gx, gy, MM_PER_STAFF_SPACE, path
        );
    }
    n
}

fn draw_measure_staff(
    buf: &mut String,
    measure: &EngravedMeasure,
    rest_runs: &BTreeMap<u32, MultiMeasureRestRun>,
    bounds: &SafeBounds,
) -> usize {
    let mut count = 0usize;
    let m_left = bounds.cx(sp_to_mm(measure.barline_left_x));
    let m_right = bounds.cx(sp_to_mm(measure.barline_right_x));
    let m_top = bounds.cy(sp_to_mm(measure.rect.y));
    let m_bot = bounds.cy(sp_to_mm(measure.rect.y + 4.0));

    count += draw_barline(buf, m_left, m_top, m_bot, measure.barline_left, bounds);
    count += draw_barline(buf, m_right, m_top, m_bot, measure.barline_right, bounds);

    if let Some(run) = rest_runs.get(&measure.bar_index) {
        count += draw_multi_measure_rest(
            buf,
            m_left,
            m_right,
            (m_top + m_bot) * 0.5,
            run.count,
            bounds,
        );
        return count;
    }

    for ledger in &measure.ledger_lines {
        let _ = writeln!(
            buf,
            "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"{:.3}\"/>",
            bounds.cx(sp_to_mm(ledger.x_start)),
            bounds.cy(sp_to_mm(ledger.y)),
            bounds.cx(sp_to_mm(ledger.x_end)),
            bounds.cy(sp_to_mm(ledger.y)),
            sp_to_mm(ledger.thickness).max(0.18)
        );
        count += 1;
    }

    for acc in &measure.accidentals {
        let gx = bounds.cx(sp_to_mm(acc.x));
        let gy = bounds.cy(sp_to_mm(acc.y));
        let _ = writeln!(
            buf,
            "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.16\"/></g>",
            gx,
            gy,
            MM_PER_STAFF_SPACE,
            accidental_path(acc.kind)
        );
        count += 1;
    }

    for stem in &measure.stems {
        let sx = bounds.cx(sp_to_mm(stem.x));
        let _ = writeln!(
            buf,
            "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"{:.3}\"/>",
            sx,
            bounds.cy(sp_to_mm(stem.y_start)),
            sx,
            bounds.cy(sp_to_mm(stem.y_end)),
            sp_to_mm(stem.thickness).max(0.18)
        );
        count += 1;
    }

    for beam in &measure.beams {
        let x1 = bounds.cx(sp_to_mm(beam.x_start));
        let y1 = bounds.cy(sp_to_mm(beam.y_start));
        let x2 = bounds.cx(sp_to_mm(beam.x_end));
        let y2 = bounds.cy(sp_to_mm(beam.y_end));
        let t = sp_to_mm(beam.thickness).max(0.45);
        let _ = writeln!(
            buf,
            "<polygon points=\"{:.3},{:.3} {:.3},{:.3} {:.3},{:.3} {:.3},{:.3}\" fill=\"#111111\"/>",
            x1,
            bounds.cy(y1 - t * 0.5),
            x2,
            bounds.cy(y2 - t * 0.5),
            x2,
            bounds.cy(y2 + t * 0.5),
            x1,
            bounds.cy(y1 + t * 0.5)
        );
        count += 1;
    }

    let beamed_events: BTreeSet<u64> = measure
        .beams
        .iter()
        .flat_map(|b| b.event_ids.iter().copied())
        .collect();

    for head in &measure.noteheads {
        let hx = bounds.cx(sp_to_mm(head.x));
        let hy = bounds.cy(sp_to_mm(head.y));
        let (path, fill) = match head.duration_kind {
            DurationKind::Whole => (NOTEHEAD_WHOLE_PATH, "#111111"),
            DurationKind::Half => (NOTEHEAD_HALF_PATH, "#111111"),
            _ => (NOTEHEAD_SOLID_PATH, "#111111"),
        };
        let _ = writeln!(
            buf,
            "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"{}\"/></g>",
            hx, hy, MM_PER_STAFF_SPACE, path, fill
        );
        count += 1;

        if !beamed_events.contains(&head.event_id)
            && let Some(stem) = measure.stems.iter().find(|s| s.event_id == head.event_id)
            && let Some(fp) = flag_path(head.duration_kind, stem.direction == StemDirection::Up)
        {
            let fx = bounds.cx(sp_to_mm(stem.x));
            let fy = bounds.cy(sp_to_mm(stem.y_end));
            let _ = writeln!(
                buf,
                "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.22\"/></g>",
                fx, fy, MM_PER_STAFF_SPACE, fp
            );
            count += 1;
        }

        for art in &head.articulations {
            let ay = bounds.cy(if head.stem_direction == StemDirection::Up {
                hy + 2.4
            } else {
                hy - 2.4
            });
            match art {
                ArticulationKind::Staccato => {
                    let _ = writeln!(
                        buf,
                        "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#111111\"/>",
                        hx,
                        ay,
                        sp_to_mm(STACCATO_RADIUS)
                    );
                }
                ArticulationKind::Accent => {
                    let _ = writeln!(
                        buf,
                        "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.18\"/></g>",
                        hx, ay, MM_PER_STAFF_SPACE, ACCENT_PATH
                    );
                }
                ArticulationKind::Tenuto => {
                    let _ = writeln!(
                        buf,
                        "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.18\"/></g>",
                        hx, ay, MM_PER_STAFF_SPACE, TENUTO_PATH
                    );
                }
                ArticulationKind::Fermata => {
                    let _ = writeln!(
                        buf,
                        "<path d=\"M {:.3} {:.3} Q {:.3} {:.3} {:.3} {:.3}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
                        bounds.cx(hx - 1.5),
                        bounds.cy(m_top - 1.2),
                        hx,
                        bounds.cy(m_top - 3.0),
                        bounds.cx(hx + 1.5),
                        bounds.cy(m_top - 1.2)
                    );
                }
            }
            count += 1;
        }
    }

    for dot in &measure.dots {
        let _ = writeln!(
            buf,
            "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#111111\"/>",
            bounds.cx(sp_to_mm(dot.x)),
            bounds.cy(sp_to_mm(dot.y)),
            sp_to_mm(dot.radius).max(0.25)
        );
        count += 1;
    }

    for rest in &measure.rests {
        let rx = bounds.cx(sp_to_mm(rest.rect.center_x()));
        let ry = bounds.cy(sp_to_mm(rest.rect.center_y()));
        let _ = writeln!(
            buf,
            "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"#111111\" stroke=\"#111111\" stroke-width=\"0.10\"/></g>",
            rx,
            ry,
            MM_PER_STAFF_SPACE,
            rest_path(rest.duration_kind)
        );
        count += 1;
    }

    for tie in &measure.ties {
        let x1 = bounds.cx(sp_to_mm(tie.x_start));
        let y1 = bounds.cy(sp_to_mm(tie.y_start));
        let x2 = bounds.cx(sp_to_mm(tie.x_end));
        let y2 = bounds.cy(sp_to_mm(tie.y_end));
        let ctrl_y = bounds.cy((y1 + y2) * 0.5 + if tie.arch_up { -2.2 } else { 2.2 });
        let _ = writeln!(
            buf,
            "<path d=\"M {:.3} {:.3} Q {:.3} {:.3} {:.3} {:.3}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
            x1,
            y1,
            (x1 + x2) * 0.5,
            ctrl_y,
            x2,
            y2
        );
        count += 1;
    }

    for dyn_mark in &measure.dynamics {
        let paths = dynamic_glyph_paths(dyn_mark.marking);
        let dx0 = sp_to_mm(dyn_mark.x);
        let dy = bounds.cy(sp_to_mm(dyn_mark.y));
        for (i, p) in paths.iter().enumerate() {
            let _ = writeln!(
                buf,
                "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.18\"/></g>",
                bounds.cx(dx0 + i as f32 * 1.4),
                dy,
                MM_PER_STAFF_SPACE,
                p
            );
            count += 1;
        }
    }

    count
}

fn draw_measure_jianpu(
    buf: &mut String,
    measure: &EngravedMeasure,
    row_y: f32,
    tonic_pitch_class: u8,
    rest_runs: &BTreeMap<u32, MultiMeasureRestRun>,
    bounds: &SafeBounds,
) -> usize {
    let mut count = 0usize;
    let m_left = bounds.cx(sp_to_mm(measure.barline_left_x));
    let m_right = bounds.cx(sp_to_mm(measure.barline_right_x));
    let ry = bounds.cy(row_y);

    count += draw_barline(
        buf,
        m_left,
        ry - 2.6,
        ry + 2.6,
        measure.barline_left,
        bounds,
    );
    count += draw_barline(
        buf,
        m_right,
        ry - 2.6,
        ry + 2.6,
        measure.barline_right,
        bounds,
    );

    if let Some(run) = rest_runs.get(&measure.bar_index) {
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.0\" font-family=\"sans-serif\" text-anchor=\"middle\" fill=\"#111111\">[休止 {} 小节]</text>",
            bounds.cx((m_left + m_right) * 0.5),
            ry + 1.0,
            run.count
        );
        return count + 1;
    }

    for head in &measure.noteheads {
        let hx = bounds.cx(sp_to_mm(head.x));
        let (digit, acc_opt, oct_dots) =
            jianpu_degree_from_midi(head.pitch.written_midi, tonic_pitch_class);
        let _ = writeln!(
            buf,
            "<g transform=\"translate({:.3},{:.3}) scale(2.0)\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.20\"/></g>",
            hx,
            ry,
            jianpu_digit_path(digit)
        );
        count += 1;

        if let Some(acc) = acc_opt {
            let _ = writeln!(
                buf,
                "<g transform=\"translate({:.3},{:.3}) scale(1.0)\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.20\"/></g>",
                bounds.cx(hx - 1.3),
                bounds.cy(ry - 1.0),
                accidental_path(acc)
            );
            count += 1;
        }

        let dot_count = oct_dots.unsigned_abs().min(2);
        for d in 0..dot_count {
            let dy = if oct_dots > 0 {
                ry - 2.0 - d as f32 * 0.7
            } else {
                ry + 2.0 + d as f32 * 0.7
            };
            let _ = writeln!(
                buf,
                "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"0.28\" fill=\"#111111\"/>",
                hx,
                bounds.cy(dy)
            );
            count += 1;
        }

        let underlines = jianpu_underline_count(head.duration_kind);
        for u in 0..underlines {
            let uy = bounds.cy(ry + 1.65 + u as f32 * 0.52);
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.20\"/>",
                bounds.cx(hx - 1.1),
                uy,
                bounds.cx(hx + 1.1),
                uy
            );
            count += 1;
        }

        let dashes = jianpu_dash_count(head.duration_kind);
        for d in 0..dashes {
            let dx = bounds.cx(hx + 2.1 + d as f32 * 2.0);
            let _ = writeln!(
                buf,
                "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#111111\" stroke-width=\"0.24\"/>",
                dx,
                ry,
                bounds.cx(dx + 1.1),
                ry
            );
            count += 1;
        }
    }

    for rest in &measure.rests {
        let rx = bounds.cx(sp_to_mm(rest.rect.center_x()));
        let _ = writeln!(
            buf,
            "<g transform=\"translate({:.3},{:.3}) scale(2.0)\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.20\"/></g>",
            rx,
            ry,
            jianpu_digit_path(0)
        );
        count += 1;
    }

    count
}

fn draw_lyrics_and_chords(
    buf: &mut String,
    measure: &EngravedMeasure,
    chord_y: f32,
    lyric_y: f32,
    bounds: &SafeBounds,
) -> usize {
    let mut count = 0usize;
    for chord in &measure.chords {
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"2.9\" font-family=\"sans-serif\" font-weight=\"bold\" fill=\"#111111\">{}</text>",
            bounds.cx(sp_to_mm(chord.anchor_x)),
            bounds.cy(chord_y),
            escape_xml_text(&chord.label)
        );
        count += 1;
    }
    for lyric in &measure.lyrics {
        let text = if lyric.hyphen_to_next {
            format!("{}-", lyric.text)
        } else {
            lyric.text.clone()
        };
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"2.8\" font-family=\"sans-serif\" text-anchor=\"middle\" fill=\"#222222\">{}</text>",
            bounds.cx(sp_to_mm(lyric.anchor_x)),
            bounds.cy(lyric_y),
            escape_xml_text(&text)
        );
        count += 1;
    }
    count
}

fn render_system(
    buf: &mut String,
    system: &EngravedSystem,
    options: &SvgExportOptions,
    rest_runs: &BTreeMap<u32, MultiMeasureRestRun>,
    bounds: &SafeBounds,
) -> usize {
    let mut count = 0usize;
    let sys_top = bounds.cy(sp_to_mm(system.rect.y));
    let sys_bot = bounds.cy(sp_to_mm(system.rect.bottom()));

    if options.template != TemplateKind::JianpuOnly {
        for staff in &system.staff_lines {
            let x1 = bounds.cx(sp_to_mm(staff.x_start));
            let x2 = bounds.cx(sp_to_mm(staff.x_end));
            for i in 0..5 {
                let ly = bounds.cy(sp_to_mm(staff.top_y + i as f32 * staff.line_spacing));
                let _ = writeln!(
                    buf,
                    "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#222222\" stroke-width=\"0.20\"/>",
                    x1, ly, x2, ly
                );
                count += 1;
            }
            if staff.show_clef {
                let _ = writeln!(
                    buf,
                    "<g transform=\"translate({:.3},{:.3}) scale({:.3})\"><path d=\"{}\" fill=\"none\" stroke=\"#111111\" stroke-width=\"0.20\"/></g>",
                    bounds.cx(x1 + 1.2),
                    bounds.cy(sp_to_mm(staff.top_y)),
                    MM_PER_STAFF_SPACE,
                    clef_path(staff.clef)
                );
                count += 1;
            }
            if staff.show_key_signature {
                count += draw_key_signature(
                    buf,
                    x1 + 5.0,
                    sp_to_mm(staff.top_y),
                    staff.key_fifths,
                    bounds,
                );
            }
            if staff.show_time_signature {
                let tx = bounds
                    .cx(x1 + 5.0 + sp_to_mm(staff.key_fifths.unsigned_abs() as f32 * 0.95) + 1.6);
                let _ = writeln!(
                    buf,
                    "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.0\" font-family=\"sans-serif\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#111111\">{}</text>",
                    tx,
                    bounds.cy(sp_to_mm(staff.top_y + 1.7)),
                    staff.time_signature.numerator
                );
                let _ = writeln!(
                    buf,
                    "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.0\" font-family=\"sans-serif\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#111111\">{}</text>",
                    tx,
                    bounds.cy(sp_to_mm(staff.top_y + 3.7)),
                    staff.time_signature.denominator
                );
                count += 2;
            }
        }
    }

    if options.template == TemplateKind::LeadSheetWithChords
        && options.chord_diagram != ChordDiagramKind::None
    {
        let mut unique_chords: Vec<String> = Vec::new();
        for m in &system.measures {
            for ch in &m.chords {
                if !unique_chords.contains(&ch.label) {
                    unique_chords.push(ch.label.clone());
                }
            }
        }
        let max_diagrams = 6usize;
        let card_w = 13.5f32;
        let card_h = 11.5f32;
        let card_gap = 2.5f32;
        let strip_y = bounds.cy(sys_top - card_h - 1.5);
        for (i, label) in unique_chords.iter().take(max_diagrams).enumerate() {
            let cx = bounds.min_x + i as f32 * (card_w + card_gap);
            if cx + card_w > bounds.max_x {
                break;
            }
            match options.chord_diagram {
                ChordDiagramKind::Guitar => {
                    if let Some(shape) = lookup_guitar_chord(label) {
                        count +=
                            render_guitar_chord_svg(buf, cx, strip_y, card_w, card_h, label, shape);
                    }
                }
                ChordDiagramKind::Piano => {
                    let pcs = lookup_piano_chord_pitch_classes(label);
                    if !pcs.is_empty() {
                        count +=
                            render_piano_chord_svg(buf, cx, strip_y, card_w, card_h, label, &pcs);
                    }
                }
                ChordDiagramKind::None => {}
            }
        }
    }

    let jianpu_y = bounds.cy(match options.template {
        TemplateKind::JianpuOnly => (sys_top + sys_bot) * 0.5,
        _ => sys_bot + 5.8,
    });
    let chord_y = bounds.cy(sys_top - 1.8);
    let lyric_y = bounds.cy(match options.template {
        TemplateKind::DualStaffJianpu => jianpu_y + 4.8,
        TemplateKind::JianpuOnly => jianpu_y + 5.2,
        _ => sys_bot + 4.5,
    });

    for measure in &system.measures {
        match options.template {
            TemplateKind::StaffOnly => {
                count += draw_measure_staff(buf, measure, rest_runs, bounds);
                count += draw_lyrics_and_chords(buf, measure, chord_y, lyric_y, bounds);
            }
            TemplateKind::JianpuOnly => {
                count += draw_measure_jianpu(
                    buf,
                    measure,
                    jianpu_y,
                    options.tonic_pitch_class,
                    rest_runs,
                    bounds,
                );
                count += draw_lyrics_and_chords(buf, measure, chord_y, lyric_y, bounds);
            }
            TemplateKind::DualStaffJianpu => {
                count += draw_measure_staff(buf, measure, rest_runs, bounds);
                count += draw_measure_jianpu(
                    buf,
                    measure,
                    jianpu_y,
                    options.tonic_pitch_class,
                    rest_runs,
                    bounds,
                );
                count += draw_lyrics_and_chords(buf, measure, chord_y, lyric_y, bounds);
            }
            TemplateKind::LeadSheetWithChords => {
                count += draw_measure_staff(buf, measure, rest_runs, bounds);
                count += draw_lyrics_and_chords(buf, measure, chord_y, lyric_y, bounds);
            }
        }
    }

    count
}

fn render_header_and_footer(
    buf: &mut String,
    doc: &NotationDocument,
    part_label: &str,
    options: &SvgExportOptions,
    page_index: usize,
    total_pages: usize,
    bounds: &SafeBounds,
) -> usize {
    let mut count = 0usize;
    let center_x = bounds.min_x + bounds.width() * 0.5;
    if page_index == 0 {
        let title_y = bounds.cy(bounds.min_y + 8.0);
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"6.4\" font-family=\"sans-serif\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#111111\">{}</text>",
            center_x,
            title_y,
            escape_xml_text(&doc.title)
        );
        count += 1;

        if !options.subtitle.trim().is_empty() {
            let _ = writeln!(
                buf,
                "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.4\" font-family=\"sans-serif\" text-anchor=\"middle\" fill=\"#444444\">{}</text>",
                center_x,
                bounds.cy(title_y + 5.0),
                escape_xml_text(&options.subtitle)
            );
            count += 1;
        }

        let meta_y = bounds.cy(bounds.min_y + 18.5);
        let left_meta = format!("{}  {}", options.key_label, options.tempo_label);
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.0\" font-family=\"sans-serif\" text-anchor=\"start\" fill=\"#222222\">{}</text>",
            bounds.min_x,
            meta_y,
            escape_xml_text(left_meta.trim())
        );
        let right_meta = format!("曲: {} / 词: {}", doc.composer, doc.lyricist);
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.0\" font-family=\"sans-serif\" text-anchor=\"end\" fill=\"#222222\">{}</text>",
            bounds.max_x,
            meta_y,
            escape_xml_text(&right_meta)
        );
        count += 2;
    } else {
        let hdr_y = bounds.cy(bounds.min_y + 5.0);
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.0\" font-family=\"sans-serif\" text-anchor=\"start\" fill=\"#333333\">{}</text>",
            bounds.min_x,
            hdr_y,
            escape_xml_text(&doc.title)
        );
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"3.0\" font-family=\"sans-serif\" text-anchor=\"end\" fill=\"#333333\">{}</text>",
            bounds.max_x,
            hdr_y,
            escape_xml_text(part_label)
        );
        count += 2;
    }

    let footer_y = bounds.cy(bounds.max_y - 2.0);
    let page_text = format!("第 {} 页 / 共 {} 页", page_index + 1, total_pages);
    let _ = writeln!(
        buf,
        "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"2.8\" font-family=\"sans-serif\" text-anchor=\"middle\" fill=\"#444444\">{}</text>",
        center_x,
        footer_y,
        escape_xml_text(&page_text)
    );
    count += 1;

    if !options.copyright.trim().is_empty() {
        let _ = writeln!(
            buf,
            "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"2.4\" font-family=\"sans-serif\" text-anchor=\"start\" fill=\"#666666\">{}</text>",
            bounds.min_x,
            footer_y,
            escape_xml_text(&options.copyright)
        );
        count += 1;
    }

    count
}

pub fn render_score_to_bundle(
    doc: &NotationDocument,
    score: &EngravedScore,
    part_label: &str,
    rest_runs: &BTreeMap<u32, MultiMeasureRestRun>,
    consolidated_groups: usize,
    consolidated_bars: u32,
    options: &SvgExportOptions,
) -> Result<SvgExportBundle, SvgExportError> {
    options.page_setup.validate()?;
    let page_w = options.page_setup.width_mm();
    let page_h = options.page_setup.height_mm();
    let (sx, sy, sw, sh) = options.page_setup.safe_rect_mm();
    let bounds = SafeBounds {
        min_x: sx,
        max_x: sx + sw,
        min_y: sy,
        max_y: sy + sh,
    };

    let total_pages = score.pages.len().max(1);
    let mut pages = Vec::with_capacity(total_pages);
    let mut estimated_bytes = 0usize;

    for page_idx in 0..total_pages {
        let mut svg = String::with_capacity(2048);
        let _ = writeln!(
            svg,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{:.3}mm\" height=\"{:.3}mm\" viewBox=\"0 0 {:.3} {:.3}\">",
            page_w, page_h, page_w, page_h
        );
        let _ = writeln!(
            svg,
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"#ffffff\"/>",
            bounds.min_x,
            bounds.min_y,
            bounds.width(),
            (bounds.max_y - bounds.min_y).max(0.0)
        );
        let mut element_count = 1usize;

        element_count += render_header_and_footer(
            &mut svg,
            doc,
            part_label,
            options,
            page_idx,
            total_pages,
            &bounds,
        );

        let mut system_count = 0usize;
        let mut min_bar = u32::MAX;
        let mut max_bar = 0u32;

        if let Some(page) = score.pages.get(page_idx) {
            for &sys_idx in &page.system_indices {
                if let Some(system) = score.systems.get(sys_idx) {
                    system_count += 1;
                    for &b in &system.bar_indices {
                        min_bar = min_bar.min(b);
                        max_bar = max_bar.max(b);
                    }
                    element_count += render_system(&mut svg, system, options, rest_runs, &bounds);
                }
            }
        }

        svg.push_str("</svg>\n");
        let byte_len = svg.len();
        estimated_bytes += byte_len;
        let measure_range = if min_bar <= max_bar {
            (min_bar, max_bar)
        } else {
            (0, 0)
        };
        pages.push(SvgPageArtifact {
            page_index: page_idx,
            svg,
            thumbnail: SvgPageThumbnailMeta {
                page_index: page_idx,
                page_number: page_idx + 1,
                total_pages,
                width_mm: page_w,
                height_mm: page_h,
                system_count,
                measure_range,
                byte_len,
                element_count,
            },
        });
    }

    Ok(SvgExportBundle {
        pages,
        total_pages,
        part_label: part_label.to_string(),
        estimated_bytes,
        consolidated_rest_groups: consolidated_groups,
        consolidated_rest_bars: consolidated_bars,
    })
}
