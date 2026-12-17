use crate::telemetry::TelemetrySnapshot;
use crate::theme::{S5Palette, SpringNeedle};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Rounding, Stroke, Vec2};
use std::f32::consts::PI;

pub struct ClusterState {
    pub tach_needle: SpringNeedle,
    pub speed_needle: SpringNeedle,
    pub boost_needle: SpringNeedle,
    pub cpu_needle: SpringNeedle,
    pub ram_needle: SpringNeedle,
    pub volt_needle: SpringNeedle,
    pub startup_elapsed: f32,
    pub compact_mode: bool,
    pub always_on_top: bool,
    pub tach_max_kbps: f32,
    pub odo_offset_bytes: u64,
}

impl Default for ClusterState {
    fn default() -> Self {
        Self {
            tach_needle: SpringNeedle::new(0.0),
            speed_needle: SpringNeedle::new(0.0),
            boost_needle: SpringNeedle::new(0.0),
            cpu_needle: SpringNeedle::new(0.0),
            ram_needle: SpringNeedle::new(0.0),
            volt_needle: SpringNeedle::new(0.0),
            startup_elapsed: 0.0,
            compact_mode: false,
            always_on_top: false,
            tach_max_kbps: 9000.0,
            odo_offset_bytes: 0,
        }
    }
}

/// 1.4s JDM startup needle sweep: 0 -> 1.0 -> 0
fn sweep_curve(t: f32) -> f32 {
    if t < 0.7 {
        let p = t / 0.7;
        p * p * (3.0 - 2.0 * p)
    } else if t < 1.4 {
        let p = (t - 0.7) / 0.7;
        1.0 - (p * p * (3.0 - 2.0 * p))
    } else {
        0.0
    }
}

pub fn render_cluster(
    ui: &mut egui::Ui,
    state: &mut ClusterState,
    snap: &TelemetrySnapshot,
    dt: f32,
) {
    if ui
        .ctx()
        .memory_mut(|m| m.data.get_temp::<bool>(egui::Id::new("replay_sweep")).unwrap_or(false))
    {
        state.startup_elapsed = 0.0;
        ui.ctx()
            .memory_mut(|m| m.data.insert_temp(egui::Id::new("replay_sweep"), false));
    }

    state.startup_elapsed += dt;
    let in_sweep = state.startup_elapsed < 1.4;

    let scale_max = state.tach_max_kbps.max(1.0);
    let tach_target = (snap.rx_kbps / scale_max).clamp(0.0, 1.0);
    let speed_target = (snap.ping_ms / 200.0).clamp(0.0, 1.0);
    let boost_target = (snap.tx_kbps / 2000.0).clamp(0.0, 1.0);
    let cpu_target = (snap.cpu_pct / 100.0).clamp(0.0, 1.0);
    let ram_target = (snap.ram_pct / 100.0).clamp(0.0, 1.0);
    let volt_target = if snap.link_ok {
        (1.0 - (snap.jitter_ms / 50.0)).clamp(0.0, 1.0)
    } else {
        0.0
    };

    if in_sweep {
        let s = sweep_curve(state.startup_elapsed);
        state.tach_needle.snap(s);
        state.speed_needle.snap(s);
        state.boost_needle.snap(s);
        state.cpu_needle.snap(s);
        state.ram_needle.snap(s);
        state.volt_needle.snap(s);
    } else {
        state.tach_needle.update(tach_target, dt);
        state.speed_needle.update(speed_target, dt);
        state.boost_needle.update(boost_target, dt);
        state.cpu_needle.update(cpu_target, dt);
        state.ram_needle.update(ram_target, dt);
        state.volt_needle.update(volt_target, dt);
    }

    let rect = ui.available_rect_before_wrap();
    let painter = ui.painter_at(rect);

    // S5 binnacle housing & subtle top hood shading
    painter.rect_filled(rect, Rounding::same(14.0), S5Palette::HOUSING_BG);
    let hood_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 4.0, rect.top() + 3.0),
        Vec2::new((rect.width() - 8.0).max(10.0), (rect.height() * 0.16).clamp(18.0, 56.0)),
    );
    painter.rect_filled(
        hood_rect,
        Rounding {
            nw: 11.0,
            ne: 11.0,
            sw: 4.0,
            se: 4.0,
        },
        Color32::from_rgb(0x09, 0x0A, 0x0D),
    );
    painter.rect_stroke(
        rect.shrink(1.0),
        Rounding::same(14.0),
        Stroke::new(2.0_f32, S5Palette::BEZEL_RING),
    );
    // Subtle low-contrast S5 housing mark in bottom-left corner
    painter.text(
        Pos2::new(rect.left() + 18.0, rect.bottom() - 12.0),
        Align2::LEFT_BOTTOM,
        "FC3S · S5",
        FontId::monospace(9.5),
        Color32::from_rgb(0x46, 0x4B, 0x56),
    );

    let w = rect.width();
    let h = rect.height();
    let side_pad = (w * 0.032).max(14.0);
    let usable_w = (w - side_pad * 2.0).max(200.0);

    // 1. Tighter S5 Center Warning Bar ("Idiot Lights")
    let lights_h = (h * 0.085).clamp(20.0, 32.0);
    let lights_w = (usable_w * 0.36).clamp(200.0, 360.0);
    let lights_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 8.0 + lights_h * 0.5),
        Vec2::new(lights_w, lights_h),
    );
    draw_s5_warning_strip(&painter, lights_rect, snap, scale_max, in_sweep);

    // Recessed cluster cavity framing the gauges
    let stage_top = lights_rect.bottom() + (h * 0.022).max(6.0);
    let stage_bottom = rect.bottom() - side_pad * 0.75;
    let stage_h = (stage_bottom - stage_top).max(120.0);
    let stage_cy = stage_top + stage_h * 0.52;

    let cavity_rect = Rect::from_min_max(
        Pos2::new(rect.left() + side_pad * 0.65, stage_top - 2.0),
        Pos2::new(rect.right() - side_pad * 0.65, rect.bottom() - side_pad * 0.45),
    );
    painter.rect_filled(cavity_rect, Rounding::same(10.0), Color32::from_rgb(0x0B, 0x0C, 0x0F));
    painter.rect_stroke(
        cavity_rect,
        Rounding::same(10.0),
        Stroke::new(1.0, Color32::from_rgb(0x1C, 0x1F, 0x26)),
    );

    // 2. Oversized Center Tachometer (Download RX)
    let tach_r = (stage_h * 0.45).min(usable_w * 0.185).max(48.0);
    let tach_center = Pos2::new(rect.center().x, stage_cy);
    draw_tachometer(&painter, tach_center, tach_r, state.tach_needle.value, snap.rx_kbps);

    let left_zone_center_x =
        rect.left() + side_pad + (tach_center.x - tach_r - (rect.left() + side_pad)) * 0.5;
    let right_zone_center_x =
        (tach_center.x + tach_r) + ((rect.right() - side_pad) - (tach_center.x + tach_r)) * 0.5;
    let side_avail_w = ((rect.center().x - tach_r) - (rect.left() + side_pad)).max(80.0);

    // 3. Right-Side Speedometer (Ping ms + Mechanical Odometer)
    let speed_r = (stage_h * 0.36)
        .min(side_avail_w * 0.44)
        .min(tach_r * 0.80)
        .max(38.0);
    let speed_center = Pos2::new(right_zone_center_x, stage_cy + tach_r * 0.04);
    let session_bytes = snap.total_session_bytes.saturating_sub(state.odo_offset_bytes);
    draw_speedometer(
        &painter,
        speed_center,
        speed_r,
        state.speed_needle.value,
        snap.ping_ms,
        session_bytes,
    );

    // 4. Left 2x2 Auxiliary Gauges
    let aux_gap_x = (side_avail_w * 0.46).clamp(56.0, tach_r * 0.92);
    let aux_gap_y = (stage_h * 0.44).clamp(54.0, tach_r * 0.92);
    let aux_r = (aux_gap_x * 0.43)
        .min(aux_gap_y * 0.43)
        .min(tach_r * 0.38)
        .max(24.0);

    let tl = Pos2::new(left_zone_center_x - aux_gap_x * 0.5, stage_cy - aux_gap_y * 0.5);
    let tr = Pos2::new(left_zone_center_x + aux_gap_x * 0.5, stage_cy - aux_gap_y * 0.5);
    let bl = Pos2::new(left_zone_center_x - aux_gap_x * 0.5, stage_cy + aux_gap_y * 0.5);
    let br = Pos2::new(left_zone_center_x + aux_gap_x * 0.5, stage_cy + aux_gap_y * 0.5);

    let tx_buf = format!("{:.0}K", snap.tx_kbps);
    let cpu_buf = format!("{:.0}%", snap.cpu_pct);
    let ram_buf = format!("{:.0}%", snap.ram_pct);
    let jitter_buf = format!("{:.1}ms", snap.jitter_ms);
    let link_label = if snap.link_ok {
        jitter_buf.as_str()
    } else {
        "ERR"
    };

    draw_aux_gauge(&painter, tl, aux_r, "BOOST", &tx_buf, state.boost_needle.value, false);
    draw_aux_gauge(
        &painter,
        tr,
        aux_r,
        "CPU",
        &cpu_buf,
        state.cpu_needle.value,
        snap.cpu_pct > 85.0,
    );
    draw_aux_gauge(
        &painter,
        bl,
        aux_r,
        "RAM",
        &ram_buf,
        state.ram_needle.value,
        snap.ram_pct > 88.0,
    );
    draw_aux_gauge(
        &painter,
        br,
        aux_r,
        "LINK",
        link_label,
        state.volt_needle.value,
        !snap.link_ok || snap.jitter_ms > 25.0,
    );
}

fn draw_s5_warning_strip(
    painter: &Painter,
    rect: Rect,
    snap: &TelemetrySnapshot,
    scale_max: f32,
    test_all: bool,
) {
    // S5 telltale strip housing
    painter.rect_filled(rect, Rounding::same(2.0), Color32::from_rgb(0x07, 0x08, 0x0A));
    painter.rect_stroke(
        rect,
        Rounding::same(2.0),
        Stroke::new(1.2, S5Palette::BEZEL_RING),
    );

    let lights = [
        ("REDLINE", test_all || snap.rx_kbps >= scale_max * (7.0 / 9.0), S5Palette::REDLINE),
        ("HIGH PING", test_all || snap.ping_ms >= 100.0, S5Palette::AMBER_GLOW),
        ("CPU LOAD", test_all || snap.cpu_pct >= 85.0, S5Palette::AMBER_GLOW),
        ("MEM FULL", test_all || snap.ram_pct >= 88.0, S5Palette::REDLINE),
    ];

    let count = lights.len() as f32;
    let pad = 2.0;
    let gap = 2.0;
    let cell_w = ((rect.width() - pad * 2.0 - gap * (count - 1.0)) / count).max(18.0);
    let cell_h = (rect.height() - pad * 2.0).max(12.0);
    let font_sz = (cell_h * 0.42).clamp(8.0, 11.5);

    for (i, (label, active, color)) in lights.iter().enumerate() {
        let x0 = rect.left() + pad + i as f32 * (cell_w + gap);
        let box_rect = Rect::from_min_size(Pos2::new(x0, rect.top() + pad), Vec2::new(cell_w, cell_h));

        if *active {
            painter.rect_filled(box_rect, Rounding::same(1.5), color.linear_multiply(0.32));
            painter.rect_stroke(box_rect, Rounding::same(1.5), Stroke::new(1.2, *color));
            painter.text(
                box_rect.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::monospace(font_sz),
                *color,
            );
        } else {
            painter.rect_filled(box_rect, Rounding::same(1.5), S5Palette::LIGHT_OFF_BG);
            painter.rect_stroke(
                box_rect,
                Rounding::same(1.5),
                Stroke::new(0.8, Color32::from_rgb(0x22, 0x25, 0x2C)),
            );
            painter.text(
                box_rect.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::monospace(font_sz),
                S5Palette::LIGHT_OFF_TXT,
            );
        }
    }
}

fn draw_tachometer(painter: &Painter, center: Pos2, radius: f32, norm_val: f32, rx_kbps: f32) {
    // Stepped S5 bezel & recessed dial face
    painter.circle_filled(center, radius + 7.0, Color32::from_rgb(0x05, 0x06, 0x08));
    painter.circle_stroke(center, radius + 6.0, Stroke::new(2.2, S5Palette::BEZEL_RING));
    painter.circle_filled(center, radius, S5Palette::DIAL_FACE);
    painter.circle_stroke(center, radius * 0.93, Stroke::new(1.0, Color32::from_rgb(0x1E, 0x21, 0x27)));
    painter.circle_stroke(center, radius * 0.46, Stroke::new(1.0, S5Palette::DIAL_INNER_RING));

    let start_angle = 135.0_f32.to_radians();
    let sweep_angle = 270.0_f32.to_radians();

    // Redline arc (7,000 -> 9,000 RPM)
    let red_start = start_angle + sweep_angle * (7.0 / 9.0);
    let red_end = start_angle + sweep_angle;
    let arc_steps = 32;
    for i in 0..arc_steps {
        let a0 = red_start + (red_end - red_start) * (i as f32 / arc_steps as f32);
        let a1 = red_start + (red_end - red_start) * ((i + 1) as f32 / arc_steps as f32);
        let p0 = Pos2::new(center.x + a0.cos() * (radius * 0.91), center.y + a0.sin() * (radius * 0.91));
        let p1 = Pos2::new(center.x + a1.cos() * (radius * 0.91), center.y + a1.sin() * (radius * 0.91));
        painter.line_segment(
            [p0, p1],
            Stroke::new((radius * 0.048).clamp(3.0, 6.0), S5Palette::REDLINE),
        );
    }

    // Fine S5 subdivisions: 45 steps (2 sub-intervals per 1,000 RPM)
    let total_steps = 45;
    for i in 0..=total_steps {
        let frac = i as f32 / total_steps as f32;
        let angle = start_angle + sweep_angle * frac;
        let is_major = i % 5 == 0;
        let is_mid = i % 5 == 2 || i % 5 == 3;
        let rpm_pos = frac * 9.0;
        let is_red = rpm_pos >= 7.0 - 1e-4;

        let inner = radius
            * if is_major {
                0.78
            } else if is_mid {
                0.835
            } else {
                0.86
            };
        let outer = radius * 0.90;
        let p0 = Pos2::new(center.x + angle.cos() * inner, center.y + angle.sin() * inner);
        let p1 = Pos2::new(center.x + angle.cos() * outer, center.y + angle.sin() * outer);

        let color = if is_red {
            S5Palette::REDLINE
        } else if is_major {
            S5Palette::MAJOR_TICK
        } else {
            S5Palette::AMBER_GLOW
        };
        let width = if is_major {
            2.4_f32
        } else if is_mid {
            1.4_f32
        } else {
            0.9_f32
        };
        painter.line_segment([p0, p1], Stroke::new(width, color));

        if is_major {
            let rpm_num = (i / 5) as u32;
            let txt_r = radius * 0.56;
            let tp = Pos2::new(center.x + angle.cos() * txt_r, center.y + angle.sin() * txt_r);
            painter.text(
                tp,
                Align2::CENTER_CENTER,
                format!("{}", rpm_num),
                FontId::proportional((radius * 0.125).clamp(11.0, 23.0)),
                if is_red {
                    S5Palette::REDLINE
                } else {
                    S5Palette::MAJOR_TICK
                },
            );
        }
    }

    // Labels spaced cleanly away from hub cap & lower readout
    painter.text(
        Pos2::new(center.x, center.y - radius * 0.30),
        Align2::CENTER_CENTER,
        "x1000 r/min",
        FontId::monospace((radius * 0.076).clamp(8.5, 13.5)),
        S5Palette::AMBER_GLOW,
    );

    let rx_text = if rx_kbps >= 1024.0 {
        format!("{:.2} MB/s", rx_kbps / 1024.0)
    } else {
        format!("{:.0} KB/s", rx_kbps)
    };
    painter.text(
        Pos2::new(center.x, center.y + radius * 0.37),
        Align2::CENTER_CENTER,
        rx_text,
        FontId::monospace((radius * 0.11).clamp(10.0, 19.0)),
        S5Palette::AMBER_GLOW,
    );
    painter.text(
        Pos2::new(center.x, center.y + radius * 0.52),
        Align2::CENTER_CENTER,
        "RX DOWNLOAD",
        FontId::monospace((radius * 0.065).clamp(8.0, 11.5)),
        S5Palette::SUB_LABEL,
    );
    painter.text(
        Pos2::new(center.x, center.y + radius * 0.65),
        Align2::CENTER_CENTER,
        "13B",
        FontId::monospace((radius * 0.062).clamp(7.5, 10.5)),
        Color32::from_rgb(0x52, 0x57, 0x63),
    );

    let needle_angle = start_angle + sweep_angle * norm_val;
    draw_tapered_needle(painter, center, needle_angle, radius * 0.87, S5Palette::AMBER_GLOW);

    // Click center hub to replay startup sweep
    let hub_hit = Rect::from_center_size(center, Vec2::splat(radius * 0.30));
    if painter.ctx().input(|i| i.pointer.primary_clicked())
        && painter
            .ctx()
            .input(|i| i.pointer.interact_pos().map_or(false, |pos| hub_hit.contains(pos)))
    {
        painter
            .ctx()
            .memory_mut(|m| m.data.insert_temp(egui::Id::new("replay_sweep"), true));
    }
}

fn draw_speedometer(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    norm_val: f32,
    ping_ms: f32,
    total_bytes: u64,
) {
    painter.circle_filled(center, radius + 6.0, Color32::from_rgb(0x05, 0x06, 0x08));
    painter.circle_stroke(center, radius + 5.0, Stroke::new(1.9, S5Palette::BEZEL_RING));
    painter.circle_filled(center, radius, S5Palette::DIAL_FACE);
    painter.circle_stroke(center, radius * 0.92, Stroke::new(0.9_f32, Color32::from_rgb(0x1E, 0x21, 0x27)));
    painter.circle_stroke(center, radius * 0.44, Stroke::new(0.9_f32, S5Palette::DIAL_INNER_RING));

    let start_angle = 135.0_f32.to_radians();
    let sweep_angle = 270.0_f32.to_radians();

    // Finer Ping subdivisions: 40 steps (5 ms per tick across 0..200 ms)
    let total_steps = 40;
    for i in 0..=total_steps {
        let frac = i as f32 / total_steps as f32;
        let angle = start_angle + sweep_angle * frac;
        let is_major = i % 8 == 0; // every 40 ms
        let is_mid = i % 4 == 0;   // every 20 ms

        let inner = radius
            * if is_major {
                0.79
            } else if is_mid {
                0.835
            } else {
                0.865
            };
        let outer = radius * 0.90;

        let p0 = Pos2::new(center.x + angle.cos() * inner, center.y + angle.sin() * inner);
        let p1 = Pos2::new(center.x + angle.cos() * outer, center.y + angle.sin() * outer);
        let color = if is_major {
            S5Palette::MAJOR_TICK
        } else {
            S5Palette::AMBER_GLOW
        };
        let width = if is_major {
            2.0_f32
        } else if is_mid {
            1.2_f32
        } else {
            0.85_f32
        };
        painter.line_segment([p0, p1], Stroke::new(width, color));

        if is_major {
            let val_num = (i / 8) * 40;
            let txt_r = radius * 0.54;
            let tp = Pos2::new(center.x + angle.cos() * txt_r, center.y + angle.sin() * txt_r);
            painter.text(
                tp,
                Align2::CENTER_CENTER,
                format!("{}", val_num),
                FontId::proportional((radius * 0.11).clamp(9.0, 17.0)),
                S5Palette::MAJOR_TICK,
            );
        }
    }

    painter.text(
        Pos2::new(center.x, center.y - radius * 0.27),
        Align2::CENTER_CENTER,
        "PING ms",
        FontId::monospace((radius * 0.084).clamp(8.0, 12.5)),
        S5Palette::AMBER_GLOW,
    );

    // Mechanical odometer drum positioned clear of numbers and lower readout
    let odo_rect = Rect::from_center_size(
        Pos2::new(center.x, center.y + radius * 0.21),
        Vec2::new(radius * 0.88, radius * 0.18),
    );
    painter.rect_filled(odo_rect, Rounding::same(2.0), S5Palette::ODO_BG);
    painter.rect_stroke(
        odo_rect,
        Rounding::same(2.0),
        Stroke::new(1.2, S5Palette::BEZEL_RING),
    );

    let total_mb = total_bytes as f64 / (1024.0 * 1024.0);
    let (digits_str, unit_str) = if total_mb >= 1024.0 {
        (format!("{:06.2}", total_mb / 1024.0), "GB")
    } else {
        (format!("{:06.1}", total_mb), "MB")
    };
    let chars: Vec<char> = digits_str.chars().collect();
    let slot_w = odo_rect.width() / (chars.len() as f32 + 1.4);
    let drum_font = FontId::monospace((odo_rect.height() * 0.62).clamp(8.0, 13.5));

    for (idx, ch) in chars.iter().enumerate() {
        let sx = odo_rect.left() + (idx as f32 + 0.5) * slot_w;
        let cell_center = Pos2::new(sx, odo_rect.center().y);
        if idx > 0 {
            let sep_x = odo_rect.left() + idx as f32 * slot_w;
            painter.line_segment(
                [
                    Pos2::new(sep_x, odo_rect.top() + 2.0),
                    Pos2::new(sep_x, odo_rect.bottom() - 2.0),
                ],
                Stroke::new(1.0, S5Palette::ODO_DRUM_SEP),
            );
        }
        painter.text(
            cell_center,
            Align2::CENTER_CENTER,
            ch.to_string(),
            drum_font.clone(),
            S5Palette::AMBER_GLOW,
        );
    }
    painter.text(
        Pos2::new(odo_rect.right() - slot_w * 0.7, odo_rect.center().y),
        Align2::CENTER_CENTER,
        unit_str,
        FontId::monospace((odo_rect.height() * 0.46).clamp(7.5, 11.0)),
        S5Palette::SUB_LABEL,
    );

    painter.text(
        Pos2::new(center.x, center.y + radius * 0.55),
        Align2::CENTER_CENTER,
        format!("{:.0} ms", ping_ms.min(999.0)),
        FontId::monospace((radius * 0.092).clamp(8.5, 13.5)),
        S5Palette::MAJOR_TICK,
    );

    let needle_angle = start_angle + sweep_angle * norm_val;
    draw_tapered_needle(painter, center, needle_angle, radius * 0.85, S5Palette::AMBER_GLOW);
}

fn draw_aux_gauge(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    label: &str,
    readout: &str,
    norm_val: f32,
    warn: bool,
) {
    painter.circle_filled(center, radius + 3.5, Color32::from_rgb(0x05, 0x06, 0x08));
    painter.circle_stroke(center, radius + 3.0, Stroke::new(1.6_f32, S5Palette::BEZEL_RING));
    painter.circle_filled(center, radius, S5Palette::DIAL_FACE);
    painter.circle_stroke(center, radius * 0.42, Stroke::new(0.8_f32, S5Palette::DIAL_INNER_RING));

    let start_angle = 140.0_f32.to_radians();
    let sweep_angle = 260.0_f32.to_radians();

    for i in 0..=8 {
        let frac = i as f32 / 8.0;
        let angle = start_angle + sweep_angle * frac;
        let is_major = i % 2 == 0;
        let inner = radius * if is_major { 0.75 } else { 0.82 };
        let outer = radius * 0.89;
        let p0 = Pos2::new(center.x + angle.cos() * inner, center.y + angle.sin() * inner);
        let p1 = Pos2::new(center.x + angle.cos() * outer, center.y + angle.sin() * outer);
        let col = if i == 8 && warn {
            S5Palette::REDLINE
        } else if is_major {
            S5Palette::MAJOR_TICK
        } else {
            S5Palette::AMBER_GLOW
        };
        painter.line_segment(
            [p0, p1],
            Stroke::new(if is_major { 1.5_f32 } else { 0.9_f32 }, col),
        );
    }

    painter.text(
        Pos2::new(center.x, center.y - radius * 0.22),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace((radius * 0.20).clamp(8.0, 12.0)),
        if warn {
            S5Palette::REDLINE
        } else {
            S5Palette::MAJOR_TICK
        },
    );
    painter.text(
        Pos2::new(center.x, center.y + radius * 0.43),
        Align2::CENTER_CENTER,
        readout,
        FontId::monospace((radius * 0.185).clamp(8.0, 11.5)),
        if warn {
            S5Palette::REDLINE
        } else {
            S5Palette::AMBER_GLOW
        },
    );

    let needle_angle = start_angle + sweep_angle * norm_val;
    draw_tapered_needle(
        painter,
        center,
        needle_angle,
        radius * 0.81,
        if warn {
            S5Palette::REDLINE
        } else {
            S5Palette::AMBER_GLOW
        },
    );
}

/// Draws a tapered analog pointer with counterweight tail, slim tip, and hub cap.
fn draw_tapered_needle(
    painter: &Painter,
    center: Pos2,
    angle: f32,
    length: f32,
    color: Color32,
) {
    let dir_x = angle.cos();
    let dir_y = angle.sin();
    let perp_x = -dir_y;
    let perp_y = dir_x;

    let tip_len = length;
    let tail_len = length * 0.22;
    let base_half_w = (length * 0.042).clamp(2.2, 5.2);
    let tail_half_w = (length * 0.056).clamp(2.8, 6.5);
    let tip_half_w = 0.65_f32;

    // Soft glow polygon slightly wider
    let glow_points = vec![
        Pos2::new(
            center.x - dir_x * tail_len + perp_x * (tail_half_w + 1.8),
            center.y - dir_y * tail_len + perp_y * (tail_half_w + 1.8),
        ),
        Pos2::new(
            center.x + dir_x * (tip_len * 0.12) + perp_x * (base_half_w + 1.8),
            center.y + dir_y * (tip_len * 0.12) + perp_y * (base_half_w + 1.8),
        ),
        Pos2::new(
            center.x + dir_x * tip_len + perp_x * (tip_half_w + 1.2),
            center.y + dir_y * tip_len + perp_y * (tip_half_w + 1.2),
        ),
        Pos2::new(
            center.x + dir_x * tip_len - perp_x * (tip_half_w + 1.2),
            center.y + dir_y * tip_len - perp_y * (tip_half_w + 1.2),
        ),
        Pos2::new(
            center.x + dir_x * (tip_len * 0.12) - perp_x * (base_half_w + 1.8),
            center.y + dir_y * (tip_len * 0.12) - perp_y * (base_half_w + 1.8),
        ),
        Pos2::new(
            center.x - dir_x * tail_len - perp_x * (tail_half_w + 1.8),
            center.y - dir_y * tail_len - perp_y * (tail_half_w + 1.8),
        ),
    ];
    painter.add(egui::Shape::convex_polygon(
        glow_points,
        color.linear_multiply(0.24),
        Stroke::NONE,
    ));

    // Tapered needle body (counterweight tail -> shoulder -> slim tip)
    let body_points = vec![
        Pos2::new(
            center.x - dir_x * tail_len + perp_x * tail_half_w,
            center.y - dir_y * tail_len + perp_y * tail_half_w,
        ),
        Pos2::new(
            center.x + dir_x * (tip_len * 0.12) + perp_x * base_half_w,
            center.y + dir_y * (tip_len * 0.12) + perp_y * base_half_w,
        ),
        Pos2::new(
            center.x + dir_x * tip_len + perp_x * tip_half_w,
            center.y + dir_y * tip_len + perp_y * tip_half_w,
        ),
        Pos2::new(
            center.x + dir_x * tip_len - perp_x * tip_half_w,
            center.y + dir_y * tip_len - perp_y * tip_half_w,
        ),
        Pos2::new(
            center.x + dir_x * (tip_len * 0.12) - perp_x * base_half_w,
            center.y + dir_y * (tip_len * 0.12) - perp_y * base_half_w,
        ),
        Pos2::new(
            center.x - dir_x * tail_len - perp_x * tail_half_w,
            center.y - dir_y * tail_len - perp_y * tail_half_w,
        ),
    ];
    painter.add(egui::Shape::convex_polygon(body_points, color, Stroke::NONE));

    // Center hub cap
    let cap_r = (length * 0.082).clamp(4.0, 8.5);
    painter.circle_filled(center, cap_r, S5Palette::BEZEL_INNER);
    painter.circle_stroke(center, cap_r, Stroke::new(1.5, S5Palette::BEZEL_RING));
    painter.circle_filled(center, (cap_r * 0.35).max(1.5), Color32::from_rgb(0x3A, 0x3F, 0x49));
}
