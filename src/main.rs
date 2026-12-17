#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod cluster_ui;
mod telemetry;
mod theme;

use cluster_ui::{render_cluster, ClusterState};
use eframe::egui::{self, Pos2, Rect, Vec2, ViewportBuilder, ViewportCommand};
use telemetry::TelemetryHandle;
use theme::S5Palette;

struct Fc3sApp {
    telemetry: TelemetryHandle,
    state: ClusterState,
}

impl Fc3sApp {
    fn new() -> Self {
        Self {
            telemetry: TelemetryHandle::spawn(),
            state: ClusterState::default(),
        }
    }
}

impl eframe::App for Fc3sApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.05);
        let snap = self.telemetry.snapshot();

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(S5Palette::HOUSING_BG).inner_margin(6.0))
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                render_cluster(ui, &mut self.state, &snap, dt);

                let ctrl_w = 248.0;
                let ctrl_rect = Rect::from_min_size(
                    Pos2::new(
                        (full_rect.right() - ctrl_w - 6.0).max(full_rect.left() + 6.0),
                        full_rect.top() + 8.0,
                    ),
                    Vec2::new(ctrl_w, 22.0),
                );
                let hover_pos = ui.input(|i| i.pointer.hover_pos());
                let near_top_right = hover_pos
                    .map(|p| {
                        ctrl_rect
                            .expand2(Vec2::new(18.0, 14.0))
                            .contains(p)
                    })
                    .unwrap_or(false);
                let show_controls = !self.state.compact_mode || near_top_right;

                if show_controls {
                    ui.put(ctrl_rect, |ui: &mut egui::Ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let scale_lbl = if self.state.tach_max_kbps < 20_000.0 {
                                "Scale: 9M"
                            } else if self.state.tach_max_kbps < 200_000.0 {
                                "Scale: 125M"
                            } else {
                                "Scale: 1G"
                            };
                            if ui.small_button(scale_lbl).clicked() {
                                self.state.tach_max_kbps = if self.state.tach_max_kbps < 20_000.0 {
                                    128_000.0
                                } else if self.state.tach_max_kbps < 200_000.0 {
                                    1_024_000.0
                                } else {
                                    9000.0
                                };
                            }
                            if ui.small_button("RST").clicked() {
                                self.state.odo_offset_bytes = snap.total_session_bytes;
                            }
                            if ui
                                .small_button(if self.state.compact_mode {
                                    "Frame: OFF"
                                } else {
                                    "Frame: ON"
                                })
                                .clicked()
                            {
                                self.state.compact_mode = !self.state.compact_mode;
                                ctx.send_viewport_cmd(ViewportCommand::Decorations(
                                    !self.state.compact_mode,
                                ));
                            }
                            if ui
                                .small_button(if self.state.always_on_top {
                                    "Pin: ON"
                                } else {
                                    "Pin: OFF"
                                })
                                .clicked()
                            {
                                self.state.always_on_top = !self.state.always_on_top;
                                let level = if self.state.always_on_top {
                                    egui::WindowLevel::AlwaysOnTop
                                } else {
                                    egui::WindowLevel::Normal
                                };
                                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
                            }
                        })
                        .response
                    });
                }

                if self.state.compact_mode
                    && !ctrl_rect.contains(hover_pos.unwrap_or_default())
                    && ui.input(|i| i.pointer.primary_down())
                {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            });

        ctx.request_repaint();
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("FC3S-Tach")
            .with_inner_size([960.0, 380.0])
            .with_min_inner_size([680.0, 280.0])
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "FC3S-Tach",
        options,
        Box::new(|_cc| Ok(Box::new(Fc3sApp::new()))),
    )
}
