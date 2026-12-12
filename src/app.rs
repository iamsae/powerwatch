use crate::model::{group_by_app, sort_apps, sort_procs, AppRow, Filters, ProcRow, SortKey};
use crate::sampler::{Shared, Snapshot};
use crate::settings::Settings;
use crate::tray::{Tray, TrayCmd};
use eframe::egui::{self, Align, Align2, Color32, FontId, Layout, RichText, Sense, Shape, Stroke, ViewportBuilder, ViewportCommand, ViewportId};
use egui_extras::{Column, TableBuilder};
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Processes,
    Power,
    Settings,
}

pub struct App {
    shared: Arc<Shared>,
    settings: Settings,
    tray: Option<Tray>,
    tray_rx: Receiver<TrayCmd>,

    basic_visible: bool,
    show_advanced: bool,
    quitting: bool,
    ui_visible_sent: bool,

    tab: Tab,
    basic_search: String,
    filters: Filters,
    sort_key: SortKey,
    sort_desc: bool,
    group_apps: bool,
    selected_key: String,
    selected_pids: Vec<u32>,
    gpu_filter: Option<usize>,

    history: VecDeque<f32>,
    last_seq: u64,
    notice: Option<String>,
    theme_dark: Option<bool>,
}

impl App {
    pub fn new(shared: Arc<Shared>, settings: Settings, tray: Option<Tray>, tray_rx: Receiver<TrayCmd>) -> Self {
        let basic_visible = !settings.start_hidden || tray.is_none();
        Self {
            shared,
            settings,
            tray,
            tray_rx,
            basic_visible,
            show_advanced: false,
            quitting: false,
            ui_visible_sent: false,
            tab: Tab::Processes,
            basic_search: String::new(),
            filters: Filters::default(),
            sort_key: SortKey::Watts,
            sort_desc: true,
            group_apps: false,
            selected_key: String::new(),
            selected_pids: Vec::new(),
            gpu_filter: None,
            history: VecDeque::with_capacity(160),
            last_seq: 0,
            notice: None,
            theme_dark: None,
        }
    }

    /// Start with the Advanced window open (`--advanced`, `--advanced=power`, `--advanced=settings`).
    pub fn open_advanced(&mut self, tab: &str) {
        self.show_advanced = true;
        self.tab = match tab {
            "power" => Tab::Power,
            "settings" => Tab::Settings,
            _ => Tab::Processes,
        };
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        while let Ok(cmd) = self.tray_rx.try_recv() {
            match cmd {
                TrayCmd::ShowBasic => {
                    self.basic_visible = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayCmd::ShowAdvanced => self.show_advanced = true,
                TrayCmd::Quit => self.quit(ctx),
            }
        }
    }

    fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        self.shared.shutdown();
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        if self.theme_dark != Some(self.settings.dark_mode) {
            ctx.set_visuals(if self.settings.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() });
            self.theme_dark = Some(self.settings.dark_mode);
        }
    }

    fn settings_changed(&mut self, old: &Settings) {
        if *old != self.settings {
            self.settings = self.settings.clone().sanitized();
            self.shared.apply_settings(&self.settings);
            self.settings.save();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray(ctx);
        self.apply_theme(ctx);

        // Closing the main window sends the app to the tray instead of quitting.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.tray.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                self.basic_visible = false;
            } else {
                self.quit(ctx);
            }
        }

        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        let any_visible = (self.basic_visible && !minimized) || self.show_advanced;
        if any_visible != self.ui_visible_sent {
            self.shared.set_ui_visible(any_visible);
            self.ui_visible_sent = any_visible;
        }

        let snap = self.shared.snapshot();
        if let Some(n) = self.shared.take_notice() {
            self.notice = Some(n);
        }
        if snap.seq != self.last_seq {
            self.last_seq = snap.seq;
            if any_visible {
                if let Some(w) = snap.tray_watts {
                    if self.history.len() == 150 {
                        self.history.pop_front();
                    }
                    self.history.push_back(w);
                }
            }
        }
        if let Some(tray) = &mut self.tray {
            if self.settings.tray_enabled {
                tray.set_watts(snap.tray_watts, snap.tray_source);
            } else {
                tray.set_watts(None, "tray wattage off");
            }
        }

        if self.basic_visible && !minimized {
            self.basic_window(ctx, &snap);
        }
        if self.show_advanced {
            self.advanced_window(ctx, &snap);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shared.shutdown();
    }
}

// ---------------------------------------------------------------- shared widgets

fn fmt_w(w: Option<f32>) -> String {
    w.map_or("--".into(), |w| format!("{w:.2}"))
}

fn fmt_dur(secs: u64) -> String {
    match secs {
        s if s < 60 => format!("{s}s"),
        s if s < 3600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h {}m", s / 3600, (s % 3600) / 60),
        s => format!("{}d {}h", s / 86_400, (s % 86_400) / 3600),
    }
}

fn summary_line(snap: &Snapshot) -> String {
    let mut parts = Vec::new();
    match snap.tray_watts {
        Some(w) => parts.push(format!("{w:.1} W ({})", snap.tray_source)),
        None => parts.push("No live wattage on this device".to_string()),
    }
    if let Some(p) = snap.power.battery_pct {
        let state = if snap.power.charging { "charging" } else if snap.power.discharging { "on battery" } else { "plugged in" };
        parts.push(format!("battery {p:.0}% ({state})"));
    }
    parts.push(format!("CPU {:.0}%", snap.cpu_total));
    parts.push(format!("RAM {:.1}/{:.1} GB", snap.ram_used_mb / 1024.0, snap.ram_total_mb / 1024.0));
    parts.join("  ·  ")
}

fn sort_header(ui: &mut egui::Ui, label: &str, key: SortKey, cur: &mut SortKey, desc: &mut bool) {
    let arrow = if *cur == key { if *desc { " ⏷" } else { " ⏶" } } else { "" };
    if ui.add(egui::Button::new(RichText::new(format!("{label}{arrow}")).strong()).frame(false)).clicked() {
        if *cur == key {
            *desc = !*desc;
        } else {
            *cur = key;
            *desc = key != SortKey::Name;
        }
    }
}

fn sparkline(ui: &mut egui::Ui, data: &VecDeque<f32>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 90.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    if data.len() < 2 {
        painter.text(rect.center(), Align2::CENTER_CENTER, "collecting…", FontId::proportional(12.0), ui.visuals().weak_text_color());
        return;
    }
    let peak = data.iter().cloned().fold(1.0f32, f32::max);
    let top = peak * 1.1;
    let n = (data.len() - 1) as f32;
    let pts: Vec<_> = data
        .iter()
        .enumerate()
        .map(|(i, v)| egui::pos2(rect.left() + rect.width() * i as f32 / n, rect.bottom() - 4.0 - (rect.height() - 8.0) * v / top))
        .collect();
    painter.add(Shape::line(pts, Stroke::new(1.5_f32, ui.visuals().selection.bg_fill)));
    painter.text(rect.left_top() + egui::vec2(6.0, 4.0), Align2::LEFT_TOP, format!("peak {peak:.0} W"), FontId::proportional(11.0), ui.visuals().weak_text_color());
}

// ---------------------------------------------------------------- Basic window

impl App {
    fn basic_window(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        egui::TopBottomPanel::top("basic_top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("PowerWatch");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Advanced").clicked() {
                        self.show_advanced = true;
                    }
                    if ui.button("⚙").on_hover_text("Settings").clicked() {
                        self.show_advanced = true;
                        self.tab = Tab::Settings;
                    }
                });
            });
            ui.label(RichText::new(summary_line(snap)).small());
            ui.add_space(2.0);
            ui.add(egui::TextEdit::singleline(&mut self.basic_search).hint_text("Search programs").desired_width(f32::INFINITY));
            ui.add_space(4.0);
        });

        if let Some(n) = self.notice.clone() {
            egui::TopBottomPanel::bottom("basic_notice").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(n);
                    if ui.small_button("✕").clicked() {
                        self.notice = None;
                    }
                });
            });
        }

        let filters = Filters { text: self.basic_search.clone(), ..Default::default() };
        let mut apps: Vec<AppRow> = group_by_app(&snap.procs, true)
            .into_iter()
            .filter(|a| (a.cpu >= 0.1 || a.ram_mb >= 50.0) && filters.matches_app(a))
            .collect();
        let have_watts = snap.procs.iter().any(|p| p.watts.is_some());
        sort_apps(&mut apps, if have_watts { SortKey::Watts } else { SortKey::Cpu }, true);
        apps.truncate(30);

        let mut kill: Option<Vec<u32>> = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            if snap.procs.is_empty() {
                ui.label("Reading processes…");
                return;
            }
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::remainder().at_least(120.0).clip(true))
                .column(Column::exact(60.0))
                .column(Column::exact(80.0))
                .column(Column::exact(60.0))
                .column(Column::exact(100.0))
                .header(22.0, |mut h| {
                    for t in ["Program", "CPU %", "RAM MB", "Est. W", ""] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|body| {
                    body.rows(24.0, apps.len(), |mut row| {
                        let a = &apps[row.index()];
                        row.col(|ui| {
                            let label = if a.pids.len() > 1 { format!("{} ({})", a.name, a.pids.len()) } else { a.name.clone() };
                            ui.label(label);
                        });
                        row.col(|ui| {
                            ui.label(format!("{:.1}", a.cpu));
                        });
                        row.col(|ui| {
                            ui.label(format!("{:.0}", a.ram_mb));
                        });
                        row.col(|ui| {
                            ui.label(fmt_w(a.watts));
                        });
                        row.col(|ui| {
                            if ui.button("Kill Program").clicked() {
                                kill = Some(a.pids.clone());
                            }
                        });
                    });
                });
        });
        if let Some(pids) = kill {
            self.shared.kill(pids);
        }
    }
}

// ---------------------------------------------------------------- Advanced window

impl App {
    fn advanced_window(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        let builder = ViewportBuilder::default().with_title("PowerWatch Advanced").with_inner_size([860.0, 600.0]).with_min_inner_size([620.0, 360.0]);
        ctx.show_viewport_immediate(ViewportId::from_hash_of("powerwatch_advanced"), builder, |ctx, _class| {
            if ctx.input(|i| i.viewport().close_requested()) {
                self.show_advanced = false;
                return;
            }
            let old = self.settings.clone();

            egui::TopBottomPanel::top("adv_top").show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tab, Tab::Processes, "Processes");
                    ui.selectable_value(&mut self.tab, Tab::Power, "Power");
                    ui.selectable_value(&mut self.tab, Tab::Settings, "Settings");
                });
                ui.label(RichText::new(summary_line(snap)).small());
                ui.add_space(2.0);
            });

            if let Some(n) = self.notice.clone() {
                egui::TopBottomPanel::bottom("adv_notice").show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(n);
                        if ui.small_button("✕").clicked() {
                            self.notice = None;
                        }
                    });
                });
            }

            egui::CentralPanel::default().show(ctx, |ui| match self.tab {
                Tab::Processes => self.processes_tab(ui, snap),
                Tab::Power => self.power_tab(ui, snap),
                Tab::Settings => self.settings_tab(ui),
            });

            self.settings_changed(&old);
        });
    }

    fn processes_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        // ---- filters
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.filters.text).hint_text("Search name or PID").desired_width(180.0));
            ui.checkbox(&mut self.group_apps, "Group by program");
            if ui.add_enabled(self.filters.is_active(), egui::Button::new("Clear filters")).clicked() {
                self.filters = Filters::default();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Slider::new(&mut self.filters.min_cpu, 0.0..=100.0).fixed_decimals(0).text("min CPU %"));
            ui.add(egui::Slider::new(&mut self.filters.min_ram_mb, 0.0..=8192.0).logarithmic(true).fixed_decimals(0).text("min RAM MB"));
            ui.add(egui::Slider::new(&mut self.filters.min_watts, 0.0..=50.0).text("min est. W"));
        });

        // ---- rows
        let mut sort_key = self.sort_key;
        let mut sort_desc = self.sort_desc;
        let mut clicked: Option<(String, Vec<u32>)> = None;
        let mut kill: Option<Vec<u32>> = None;
        let selected = self.selected_key.clone();

        struct Row<'a> {
            key: String,
            name: String,
            count_or_pid: String,
            cpu: f32,
            ram: f32,
            watts: Option<f32>,
            uptime: String,
            status: &'a str,
            pids: Vec<u32>,
        }

        let rows: Vec<Row> = if self.group_apps {
            let mut apps: Vec<AppRow> = group_by_app(&snap.procs, false).into_iter().filter(|a| self.filters.matches_app(a)).collect();
            sort_apps(&mut apps, sort_key, sort_desc);
            apps.into_iter()
                .map(|a| Row { key: a.name.clone(), count_or_pid: format!("×{}", a.pids.len()), name: a.name, cpu: a.cpu, ram: a.ram_mb, watts: a.watts, uptime: String::new(), status: "", pids: a.pids })
                .collect()
        } else {
            let mut procs: Vec<&ProcRow> = snap.procs.iter().filter(|p| self.filters.matches_proc(p)).collect();
            sort_procs(&mut procs, sort_key, sort_desc);
            procs
                .into_iter()
                .map(|p| Row { key: p.pid.to_string(), name: p.name.clone(), count_or_pid: p.pid.to_string(), cpu: p.cpu, ram: p.ram_mb, watts: p.watts, uptime: fmt_dur(p.runtime_secs), status: p.status.as_str(), pids: vec![p.pid] })
                .collect()
        };

        ui.horizontal(|ui| {
            ui.label(format!("{} of {} {}", rows.len(), if self.group_apps { group_by_app(&snap.procs, false).len() } else { snap.procs.len() }, if self.group_apps { "programs" } else { "processes" }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can_kill = !self.selected_pids.is_empty();
                let label = if can_kill { format!("Kill Program ({})", self.selected_key) } else { "Kill Program".to_string() };
                if ui.add_enabled(can_kill, egui::Button::new(label)).clicked() {
                    kill = Some(self.selected_pids.clone());
                }
            });
        });
        ui.separator();

        if snap.procs.is_empty() {
            ui.label("Reading processes…");
            return;
        }

        let group = self.group_apps;
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(140.0).clip(true))
            .column(Column::exact(64.0))
            .column(Column::exact(70.0))
            .column(Column::exact(86.0))
            .column(Column::exact(76.0))
            .column(Column::exact(70.0))
            .column(Column::exact(70.0))
            .column(Column::exact(100.0))
            .header(22.0, |mut h| {
                h.col(|ui| sort_header(ui, "Name", SortKey::Name, &mut sort_key, &mut sort_desc));
                h.col(|ui| sort_header(ui, if group { "Count" } else { "PID" }, SortKey::Pid, &mut sort_key, &mut sort_desc));
                h.col(|ui| sort_header(ui, "CPU %", SortKey::Cpu, &mut sort_key, &mut sort_desc));
                h.col(|ui| sort_header(ui, "RAM MB", SortKey::Ram, &mut sort_key, &mut sort_desc));
                h.col(|ui| sort_header(ui, "Est. W", SortKey::Watts, &mut sort_key, &mut sort_desc));
                h.col(|ui| {
                    ui.strong("Uptime");
                });
                h.col(|ui| {
                    ui.strong("Status");
                });
                h.col(|_| {});
            })
            .body(|body| {
                body.rows(24.0, rows.len(), |mut row| {
                    let r = &rows[row.index()];
                    row.set_selected(selected == r.key);
                    row.col(|ui| {
                        ui.label(&r.name);
                    });
                    row.col(|ui| {
                        ui.label(&r.count_or_pid);
                    });
                    row.col(|ui| {
                        ui.label(format!("{:.1}", r.cpu));
                    });
                    row.col(|ui| {
                        ui.label(format!("{:.0}", r.ram));
                    });
                    row.col(|ui| {
                        ui.label(fmt_w(r.watts));
                    });
                    row.col(|ui| {
                        ui.label(&r.uptime);
                    });
                    row.col(|ui| {
                        ui.label(r.status);
                    });
                    row.col(|ui| {
                        if ui.button("Kill Program").clicked() {
                            kill = Some(r.pids.clone());
                        }
                    });
                    if row.response().clicked() {
                        clicked = Some((r.key.clone(), r.pids.clone()));
                    }
                });
            });

        self.sort_key = sort_key;
        self.sort_desc = sort_desc;
        if let Some((k, p)) = clicked {
            self.selected_key = k;
            self.selected_pids = p;
        }
        if let Some(pids) = kill {
            if pids == self.selected_pids {
                self.selected_key.clear();
                self.selected_pids.clear();
            }
            self.shared.kill(pids);
        }
    }

    fn power_tab(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let gpus: Vec<usize> = snap.components.iter().filter_map(|c| c.gpu_index).collect();
        if self.gpu_filter.is_some_and(|g| !gpus.contains(&g)) {
            self.gpu_filter = None;
        }

        ui.horizontal(|ui| {
            ui.label("Show GPU:");
            egui::ComboBox::from_id_salt("gpu_filter")
                .selected_text(self.gpu_filter.map_or("All GPUs".to_string(), |g| format!("GPU {g}")))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.gpu_filter, None, "All GPUs");
                    for g in &gpus {
                        ui.selectable_value(&mut self.gpu_filter, Some(*g), format!("GPU {g}"));
                    }
                });
        });
        ui.add_space(6.0);

        let max_w = snap.components.iter().filter_map(|c| c.watts).fold(1.0f32, f32::max);
        egui::Grid::new("power_grid").num_columns(4).spacing([16.0, 8.0]).striped(true).show(ui, |ui| {
            for h in ["Component", "Watts", "", "Source"] {
                ui.strong(h);
            }
            ui.end_row();
            for c in &snap.components {
                if let (Some(want), Some(have)) = (self.gpu_filter, c.gpu_index) {
                    if want != have {
                        continue;
                    }
                }
                if self.gpu_filter.is_some() && c.gpu_index.is_none() {
                    continue;
                }
                ui.label(&c.label);
                match c.watts {
                    Some(w) => ui.label(RichText::new(format!("{}{w:.1} W", if c.measured { "" } else { "≈ " })).monospace()),
                    None => ui.label("n/a"),
                };
                let frac = c.watts.map_or(0.0, |w| w / max_w);
                let colour = if c.measured { Color32::from_rgb(60, 160, 100) } else { Color32::from_rgb(200, 150, 50) };
                ui.add(egui::ProgressBar::new(frac).desired_width(160.0).fill(colour));
                let kind = if c.watts.is_none() { "unavailable" } else if c.measured { "measured" } else { "estimated" };
                ui.label(RichText::new(format!("{kind} · {}", c.detail)).small());
                ui.end_row();
            }
        });

        if gpus.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("No GPU power data: NVIDIA's NVML library was not found. AMD and Intel GPUs are not read yet.").weak());
        }

        ui.add_space(12.0);
        ui.strong("Total power over time");
        sparkline(ui, &self.history);
        ui.label(RichText::new("Measured = read from a hardware counter. ≈ Estimated = derived from battery draw and memory size. Per-program watts on the Processes tab are always estimates (battery draw split by CPU share).").small().weak());
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        egui::Grid::new("settings_grid").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
            ui.label("Window refresh rate");
            ui.add(egui::Slider::new(&mut s.ui_refresh_secs, 0.5..=10.0).suffix(" s"));
            ui.end_row();

            ui.label("Tray wattage");
            ui.checkbox(&mut s.tray_enabled, "Show live wattage in the tray icon");
            ui.end_row();

            ui.label("Tray refresh rate");
            ui.add_enabled(s.tray_enabled, egui::Slider::new(&mut s.tray_refresh_secs, 0.5..=60.0).suffix(" s"));
            ui.end_row();

            ui.label("Tray GPU power");
            ui.add_enabled(s.tray_enabled, egui::Checkbox::new(&mut s.tray_include_gpu, "Include GPU power when plugged in"))
                .on_hover_text("Reading a sleeping laptop GPU can wake it. This is never done on battery.");
            ui.end_row();

            ui.label("System reserve");
            ui.add(egui::Slider::new(&mut s.system_reserve_pct, 0.0..=90.0).suffix(" %"))
                .on_hover_text("Share of battery draw assumed to go to display, drives and fans when estimating per-program watts.");
            ui.end_row();

            ui.label("Theme");
            ui.checkbox(&mut s.dark_mode, "Dark mode");
            ui.end_row();

            ui.label("Startup");
            ui.checkbox(&mut s.start_hidden, "Start in the tray");
            ui.end_row();
        });
        ui.add_space(10.0);
        ui.label(RichText::new("With every window closed and tray wattage off, PowerWatch does no background work at all. With tray wattage on, it reads only the battery / power sensors once per tray refresh.").small().weak());
    }
}
