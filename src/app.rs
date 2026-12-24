use crate::model::{
    get_guides, load_default_souvenirs, load_history, save_history, save_souvenirs,
    save_window_config, HistoryLogEntry, HistorySnapshot, PersistedHistory, SouvenirEntry,
    WindowConfig,
};
use crate::slicer::GRID_COLS;
use crate::textures::TextureCache;
use egui::{pos2, Color32, Margin, Pos2, RichText, Rounding, Sense, Stroke, Vec2};
use std::path::PathBuf;

const BG_COLOR: Color32 = Color32::from_rgb(0x1b, 0x22, 0x2c);
const SIDEBAR_BG: Color32 = Color32::from_rgb(0x15, 0x1b, 0x23);
const MAX_HISTORY: usize = 50;

#[derive(Clone)]
enum ConfirmAction {
    Reset,
    ClearHistory,
    RevertHistory(usize),
}

struct EditState {
    canonical_index: usize,
    name: String,
    hero_source: String,
    custom_icon: String,
}

struct GuideState {
    souvenir_id: Option<String>,
    souvenir_name: Option<String>,
    available_heroes: Vec<String>,
    selected_hero: String,
    is_support: bool,
}

pub struct SouvenirApp {
    souvenirs: Vec<SouvenirEntry>,
    hero_filter: String,
    show_heroes_view: bool,
    undo_stack: Vec<HistorySnapshot>,
    redo_stack: Vec<HistorySnapshot>,
    history_log: Vec<HistoryLogEntry>,
    show_history: bool,
    confirm_action: Option<ConfirmAction>,
    guide: Option<GuideState>,
    #[cfg(feature = "demo_capture")]
    demo_start: Option<std::time::Instant>,
    #[cfg(feature = "demo_capture")]
    demo_stage: usize,
    save_path: PathBuf,
    history_path: PathBuf,
    window_cfg_path: PathBuf,
    last_window_cfg: Option<WindowConfig>,
    textures: TextureCache,
    preloaded: bool,
    edit: Option<EditState>,
}

impl SouvenirApp {
    pub fn new(
        mut souvenirs: Vec<SouvenirEntry>,
        save_path: PathBuf,
        history_path: PathBuf,
        window_cfg_path: PathBuf,
        initial_window_cfg: Option<WindowConfig>,
    ) -> Self {
        sort_like_dota(&mut souvenirs);
        let persisted_hist = load_history(&history_path);
        Self {
            souvenirs,
            hero_filter: String::new(),
            show_heroes_view: false,
            undo_stack: persisted_hist.undo_stack,
            redo_stack: persisted_hist.redo_stack,
            history_log: persisted_hist.history_log,
            show_history: false,
            confirm_action: None,
            guide: None,
            #[cfg(feature = "demo_capture")]
            demo_start: None,
            #[cfg(feature = "demo_capture")]
            demo_stage: 0,
            save_path,
            history_path,
            window_cfg_path,
            last_window_cfg: initial_window_cfg,
            textures: TextureCache::new(),
            preloaded: false,
            edit: None,
        }
    }

    fn record_action(&mut self, label: String) {
        self.undo_stack.push(HistorySnapshot {
            souvenirs: self.souvenirs.clone(),
            label: label.clone(),
        });
        if self.undo_stack.len() > MAX_HISTORY {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.history_log.push(HistoryLogEntry {
            label,
            snapshot: self.souvenirs.clone(),
        });
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            let current = self.souvenirs.clone();
            self.redo_stack.push(HistorySnapshot {
                souvenirs: current,
                label: prev.label.clone(),
            });
            self.souvenirs = prev.souvenirs;
            sort_like_dota(&mut self.souvenirs);
            self.history_log.push(HistoryLogEntry {
                label: format!("Undo: {}", prev.label),
                snapshot: self.souvenirs.clone(),
            });
            self.persist();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            let current = self.souvenirs.clone();
            self.undo_stack.push(HistorySnapshot {
                souvenirs: current,
                label: next.label.clone(),
            });
            self.souvenirs = next.souvenirs;
            sort_like_dota(&mut self.souvenirs);
            self.history_log.push(HistoryLogEntry {
                label: format!("Redo: {}", next.label),
                snapshot: self.souvenirs.clone(),
            });
            self.persist();
        }
    }

    fn reset_to_default(&mut self) {
        if let Ok(mut defaults) = load_default_souvenirs() {
            self.record_action("Reset to default (0 / 184)".to_string());
            sort_like_dota(&mut defaults);
            self.souvenirs = defaults;
            self.textures = TextureCache::new();
            self.preloaded = false;
            self.persist();
        }
    }

    fn persist(&self) {
        let _ = save_souvenirs(&self.save_path, &self.souvenirs);
        save_history(
            &self.history_path,
            &PersistedHistory {
                undo_stack: self.undo_stack.clone(),
                redo_stack: self.redo_stack.clone(),
                history_log: self.history_log.clone(),
            },
        );
    }

    fn sync_window_config(&mut self, ctx: &egui::Context) {
        let cfg = ctx.input(|i| {
            let vp = i.viewport();
            match (vp.outer_rect, vp.inner_rect) {
                (Some(outer), Some(inner)) => Some(WindowConfig {
                    x: outer.min.x,
                    y: outer.min.y,
                    width: inner.width(),
                    height: inner.height(),
                }),
                _ => None,
            }
        });
        if let Some(new_cfg) = cfg {
            let changed = self.last_window_cfg.map_or(true, |prev| {
                (prev.x - new_cfg.x).abs() > 1.0
                    || (prev.y - new_cfg.y).abs() > 1.0
                    || (prev.width - new_cfg.width).abs() > 1.0
                    || (prev.height - new_cfg.height).abs() > 1.0
            });
            if changed {
                self.last_window_cfg = Some(new_cfg);
                save_window_config(&self.window_cfg_path, &new_cfg);
            }
        }
    }
}

fn sort_like_dota(souvenirs: &mut [SouvenirEntry]) {
    souvenirs.sort_by_key(|s| (!s.obtained, s.index));
}

fn draw_item_tile(
    ui: &mut egui::Ui,
    raw_label: &str,
    item_index: &std::collections::HashMap<String, usize>,
    item_recipes: &std::collections::HashMap<String, String>,
    item_atlas: Option<(egui::TextureId, usize)>,
    is_antique: bool,
) {
    let clean_name = raw_label
        .split(" (")
        .next()
        .unwrap_or(raw_label)
        .trim();
    let size = Vec2::new(40.0, 29.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());

    if let (Some((tex_id, rows)), Some(&idx)) = (item_atlas, item_index.get(clean_name)) {
        let col = idx % 12;
        let row = idx / 12;
        let u0 = col as f32 / 12.0;
        let u1 = (col + 1) as f32 / 12.0;
        let v0 = row as f32 / rows as f32;
        let v1 = (row + 1) as f32 / rows as f32;
        ui.painter().image(
            tex_id,
            rect,
            egui::Rect::from_min_max(pos2(u0, v0), pos2(u1, v1)),
            Color32::WHITE,
        );
    } else {
        ui.painter()
            .rect_filled(rect, Rounding::same(3.0), Color32::from_rgb(0x25, 0x2d, 0x3a));
    }

    let border_col = if resp.hovered() {
        Color32::from_rgb(225, 200, 130)
    } else if is_antique {
        Color32::from_rgb(135, 105, 175)
    } else {
        Color32::from_rgb(58, 68, 82)
    };
    ui.painter()
        .rect_stroke(rect, Rounding::same(3.0), Stroke::new(1.2_f32, border_col));

    let recipe = item_recipes.get(clean_name);
    resp.on_hover_ui(|ui| {
        ui.set_max_width(260.0);
        ui.label(RichText::new(raw_label).strong().size(12.5));
        if let Some(rec) = recipe {
            ui.label(
                RichText::new(rec)
                    .size(11.0)
                    .color(Color32::from_rgb(175, 185, 195)),
            );
        }
    });
}

#[derive(Clone, Copy)]
enum ToolbarIcon {
    Undo,
    Redo,
    Reset,
    History,
    Heroes,
}

fn draw_icon_button(
    ui: &mut egui::Ui,
    kind: ToolbarIcon,
    enabled: bool,
    active: bool,
    tooltip: &str,
) -> bool {
    let size = Vec2::splat(24.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    let bg = if active {
        Color32::from_rgb(0x2c, 0x37, 0x47)
    } else if resp.hovered() && enabled {
        Color32::from_rgb(0x25, 0x2e, 0x3b)
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Rounding::same(4.0), bg);
    }

    let color = if !enabled {
        Color32::from_rgb(78, 86, 96)
    } else if active || resp.hovered() {
        Color32::from_rgb(230, 236, 242)
    } else {
        Color32::from_rgb(165, 176, 188)
    };
    let stroke = Stroke::new(1.6_f32, color);
    let c = rect.center();
    let p = ui.painter();

    match kind {
        ToolbarIcon::Undo => {
            let pts = [
                pos2(c.x - 4.0, c.y - 2.0),
                pos2(c.x + 1.5, c.y - 2.0),
                pos2(c.x + 4.5, c.y - 0.5),
                pos2(c.x + 5.5, c.y + 2.0),
                pos2(c.x + 4.5, c.y + 4.5),
                pos2(c.x + 1.5, c.y + 5.5),
                pos2(c.x - 2.0, c.y + 5.5),
            ];
            p.add(egui::Shape::line(pts.to_vec(), stroke));
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x - 7.0, c.y - 2.0),
                    pos2(c.x - 2.5, c.y - 5.5),
                    pos2(c.x - 2.5, c.y + 1.5),
                ],
                color,
                Stroke::NONE,
            ));
        }
        ToolbarIcon::Redo => {
            let pts = [
                pos2(c.x + 4.0, c.y - 2.0),
                pos2(c.x - 1.5, c.y - 2.0),
                pos2(c.x - 4.5, c.y - 0.5),
                pos2(c.x - 5.5, c.y + 2.0),
                pos2(c.x - 4.5, c.y + 4.5),
                pos2(c.x - 1.5, c.y + 5.5),
                pos2(c.x + 2.0, c.y + 5.5),
            ];
            p.add(egui::Shape::line(pts.to_vec(), stroke));
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x + 7.0, c.y - 2.0),
                    pos2(c.x + 2.5, c.y - 5.5),
                    pos2(c.x + 2.5, c.y + 1.5),
                ],
                color,
                Stroke::NONE,
            ));
        }
        ToolbarIcon::Reset => {
            draw_arc(p, c, 5.8, 0.35, std::f32::consts::TAU - 0.75, stroke);
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x + 6.2, c.y - 1.8),
                    pos2(c.x + 5.4, c.y - 6.4),
                    pos2(c.x + 1.6, c.y - 3.6),
                ],
                color,
                Stroke::NONE,
            ));
        }
        ToolbarIcon::History => {
            p.circle_stroke(c, 6.2, stroke);
            p.line_segment([c, pos2(c.x, c.y - 3.6)], stroke);
            p.line_segment([c, pos2(c.x + 3.0, c.y)], stroke);
        }
        ToolbarIcon::Heroes => {
            // Simple person/hero silhouette icon: head circle + shoulders arc
            p.circle_stroke(pos2(c.x, c.y - 3.2), 2.8, stroke);
            draw_arc(
                p,
                pos2(c.x, c.y + 6.2),
                5.8,
                std::f32::consts::PI * 1.15,
                std::f32::consts::PI * 1.85,
                stroke,
            );
        }
    }

    let clicked = enabled && resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}

fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    stroke: Stroke,
) {
    let steps = 16;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start_angle + (end_angle - start_angle) * t;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    painter.add(egui::Shape::line(pts, stroke));
}

impl eframe::App for SouvenirApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.preloaded {
            ctx.style_mut(|style| {
                style.interaction.tooltip_delay = 0.0;
                style.interaction.show_tooltips_only_when_still = false;
            });
            self.textures.preload_all(ctx, &self.souvenirs);
            self.preloaded = true;
        }

        #[cfg(feature = "demo_capture")]
        self.step_demo(ctx);

        // Keyboard shortcuts: Ctrl+Z (Undo), Ctrl+Y or Ctrl+Shift+Z (Redo)
        let (do_undo, do_redo) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl;
            let shift = i.modifiers.shift;
            let undo = ctrl && !shift && i.key_pressed(egui::Key::Z);
            let redo = (ctrl && i.key_pressed(egui::Key::Y))
                || (ctrl && shift && i.key_pressed(egui::Key::Z));
            (undo, redo)
        });
        if do_undo {
            self.undo();
        }
        if do_redo {
            self.redo();
        }

        self.sync_window_config(ctx);

        let frame = egui::Frame::central_panel(&ctx.style())
            .fill(BG_COLOR)
            .inner_margin(Margin::symmetric(16.0, 12.0));

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            let obtained_count = self.souvenirs.iter().filter(|s| s.obtained).count();
            let total = self.souvenirs.len();

            ui.label(
                RichText::new("Collect every souvenir")
                    .size(16.0)
                    .strong()
                    .color(Color32::from_rgb(220, 226, 232)),
            );
            ui.label(
                RichText::new("(Requires defeating the first boss to count)")
                    .size(11.5)
                    .color(Color32::from_rgb(160, 170, 180)),
            );
            ui.add_space(4.0);

            let filter_lower = self.hero_filter.trim().to_lowercase();
            let visible_indices: Vec<usize> = self
                .souvenirs
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    filter_lower.is_empty()
                        || s.name.to_lowercase().contains(&filter_lower)
                        || s.hero_source.to_lowercase().contains(&filter_lower)
                })
                .map(|(pos, _)| pos)
                .collect();

            ui.horizontal(|ui| {
                let progress_text = if filter_lower.is_empty() {
                    format!("Progress {obtained_count} / {total}")
                } else {
                    format!(
                        "Progress {obtained_count} / {total} ({} shown)",
                        visible_indices.len()
                    )
                };
                ui.label(
                    RichText::new(progress_text)
                        .size(14.0)
                        .strong()
                        .color(Color32::from_rgb(138, 152, 166)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if draw_icon_button(
                        ui,
                        ToolbarIcon::History,
                        true,
                        self.show_history,
                        "Toggle History Log",
                    ) {
                        self.show_history = !self.show_history;
                    }
                    if draw_icon_button(
                        ui,
                        ToolbarIcon::Heroes,
                        true,
                        self.show_heroes_view,
                        "Heroes to Play (Track by Hero)",
                    ) {
                        self.show_heroes_view = !self.show_heroes_view;
                    }
                    if draw_icon_button(
                        ui,
                        ToolbarIcon::Reset,
                        true,
                        false,
                        "Reset to default (0 / 184)",
                    ) {
                        self.confirm_action = Some(ConfirmAction::Reset);
                    }
                    if draw_icon_button(
                        ui,
                        ToolbarIcon::Redo,
                        !self.redo_stack.is_empty(),
                        false,
                        "Redo (Ctrl+Y / Ctrl+Shift+Z)",
                    ) {
                        self.redo();
                    }
                    if draw_icon_button(
                        ui,
                        ToolbarIcon::Undo,
                        !self.undo_stack.is_empty(),
                        false,
                        "Undo (Ctrl+Z)",
                    ) {
                        self.undo();
                    }
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.hero_filter)
                            .id(egui::Id::new("hero_search_input"))
                            .desired_width(130.0)
                            .hint_text("Search hero..."),
                    );
                });
            });
            ui.add_space(8.0);

            if self.show_heroes_view {
                self.render_heroes_view(ui, ctx, &filter_lower);
                return;
            }

            let spacing = 5.0_f32;
            let total_rows = ((self.souvenirs.len() + GRID_COLS - 1) / GRID_COLS).max(1);
            let avail_w = ui.available_width();
            let avail_h = (ui.available_height() - 4.0).max(100.0);
            let max_by_w = (avail_w - (GRID_COLS as f32 - 1.0) * spacing) / GRID_COLS as f32;
            let max_by_h = (avail_h - (total_rows as f32 - 1.0) * spacing) / total_rows as f32;
            let icon_dim = max_by_w.min(max_by_h).clamp(32.0, 96.0).floor();

            let grid_w = GRID_COLS as f32 * icon_dim + (GRID_COLS as f32 - 1.0) * spacing;
            ui.spacing_mut().item_spacing = Vec2::splat(spacing);

            let mut clicked_toggle_canonical: Option<usize> = None;
            let mut clicked_edit_canonical: Option<usize> = None;
            let hover_ring_id = self.textures.hover_ring_id(ctx);

            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let inner_w = ui.available_width();
                    let left_pad = ((inner_w - grid_w) * 0.5).max(0.0).floor();

                    egui::Frame::none()
                        .inner_margin(Margin {
                            left: left_pad,
                            right: 0.0,
                            top: 0.0,
                            bottom: 0.0,
                        })
                        .show(ui, |ui| {
                            for row_chunk in visible_indices.chunks(GRID_COLS) {
                                ui.horizontal(|ui| {
                                    for &pos in row_chunk {
                                        let entry = &self.souvenirs[pos];
                                        let tex_pair = self.textures.get_or_load(ctx, entry);
                                        let tex_id = if entry.obtained {
                                            tex_pair.color.id()
                                        } else {
                                            tex_pair.gray.id()
                                        };

                                        let size = Vec2::splat(icon_dim);
                                        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                                        let uv = egui::Rect::from_min_max(
                                            egui::pos2(0.0, 0.0),
                                            egui::pos2(1.0, 1.0),
                                        );
                                        ui.painter().image(tex_id, rect, uv, Color32::WHITE);

                                        if resp.hovered() {
                                            ui.painter().image(
                                                hover_ring_id,
                                                rect,
                                                uv,
                                                Color32::WHITE,
                                            );
                                        }

                                        let name = &entry.name;
                                        let heroes = &entry.hero_source;
                                        resp.clone().on_hover_ui(|ui| {
                                            ui.set_max_width(300.0);
                                            ui.label(RichText::new(name).strong().size(13.0));
                                            ui.label(
                                                RichText::new(heroes)
                                                    .size(11.5)
                                                    .color(Color32::from_rgb(175, 185, 195)),
                                            );
                                        });

                                        if resp.clicked() {
                                            clicked_toggle_canonical = Some(entry.index);
                                        }
                                        if resp.secondary_clicked() {
                                            clicked_edit_canonical = Some(entry.index);
                                        }
                                    }
                                });
                            }
                        });
                });

            if let Some(cidx) = clicked_toggle_canonical {
                if let Some(item) = self.souvenirs.iter().find(|s| s.index == cidx).cloned() {
                    let action = if item.obtained {
                        format!("Unobtained {}", item.name)
                    } else {
                        format!("Obtained {}", item.name)
                    };
                    self.record_action(action);
                    if let Some(m) = self.souvenirs.iter_mut().find(|s| s.index == cidx) {
                        m.obtained = !m.obtained;
                    }
                    sort_like_dota(&mut self.souvenirs);
                    self.persist();
                }
            }
            if let Some(cidx) = clicked_edit_canonical {
                if let Some(item) = self.souvenirs.iter().find(|s| s.index == cidx) {
                    self.edit = Some(EditState {
                        canonical_index: item.index,
                        name: item.name.clone(),
                        hero_source: item.hero_source.clone(),
                        custom_icon: item.custom_icon.clone().unwrap_or_default(),
                    });
                }
            }
        });

        self.render_history_drawer(ctx);
        self.render_edit_popup(ctx);
        self.render_guide_modal(ctx);
        self.render_confirm_dialog(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(cfg) = &self.last_window_cfg {
            save_window_config(&self.window_cfg_path, cfg);
        }
    }
}

impl SouvenirApp {
    #[cfg(feature = "demo_capture")]
    fn step_demo(&mut self, ctx: &egui::Context) {
        let start = *self.demo_start.get_or_insert_with(std::time::Instant::now);
        let t = start.elapsed().as_secs_f32();
        ctx.request_repaint();

        let move_ptr = |ctx: &egui::Context, p: Pos2| {
            ctx.input_mut(|i| i.events.push(egui::Event::PointerMoved(p)));
        };

        if self.demo_stage == 0 && t >= 0.6 {
            self.demo_stage = 1;
            move_ptr(ctx, pos2(106.0, 100.0)); // Hover Adept's Talon
        } else if self.demo_stage == 1 && t >= 2.0 {
            self.demo_stage = 2;
            move_ptr(ctx, pos2(143.0, 544.0)); // Hover Admiral's Cutlass
        } else if self.demo_stage == 2 && t >= 3.4 {
            self.demo_stage = 3;
            if let Some(m) = self.souvenirs.iter_mut().find(|s| s.index == 145) {
                let name = m.name.clone();
                m.obtained = true;
                self.record_action(format!("Obtained {name}"));
                sort_like_dota(&mut self.souvenirs);
            }
        } else if self.demo_stage == 3 && t >= 4.7 {
            self.demo_stage = 4;
            self.undo();
        } else if self.demo_stage == 4 && t >= 5.9 {
            self.demo_stage = 5;
            self.redo();
        } else if self.demo_stage == 5 && t >= 7.1 {
            self.demo_stage = 6;
            self.hero_filter = "kez".to_string();
        } else if self.demo_stage == 6 && t >= 8.5 {
            self.demo_stage = 7;
            self.hero_filter = "resonant uchigatana".to_string();
        } else if self.demo_stage == 7 && t >= 9.9 {
            self.demo_stage = 8;
            self.hero_filter.clear();
            self.show_heroes_view = true;
        } else if self.demo_stage == 8 && t >= 11.6 {
            self.demo_stage = 9;
            self.guide = Some(GuideState {
                souvenir_id: None,
                souvenir_name: None,
                available_heroes: vec!["Kez".to_string()],
                selected_hero: "Kez".to_string(),
                is_support: false,
            });
        } else if self.demo_stage == 9 && t >= 12.8 {
            self.demo_stage = 10;
            move_ptr(ctx, pos2(102.0, 265.0)); // Hover Carry item recipe
        } else if self.demo_stage == 10 && t >= 14.4 {
            self.demo_stage = 11;
            if let Some(g) = &mut self.guide {
                g.is_support = true;
            }
            move_ptr(ctx, pos2(252.0, 355.0)); // Hover Lvl 6 skill
        } else if self.demo_stage == 11 && t >= 16.2 {
            self.demo_stage = 12;
            self.guide = None;
            self.show_heroes_view = false;
            self.show_history = true;
            move_ptr(ctx, pos2(10.0, 10.0));
        } else if self.demo_stage == 12 && t >= 17.6 {
            self.demo_stage = 13;
            if self.history_log.len() >= 2 {
                self.confirm_action = Some(ConfirmAction::RevertHistory(1));
            }
        } else if self.demo_stage == 13 && t >= 19.0 {
            self.demo_stage = 14;
            if let Some(ConfirmAction::RevertHistory(idx)) = self.confirm_action.take() {
                if let Some(entry) = self.history_log.get(idx).cloned() {
                    self.record_action(format!("Reverted: {}", entry.label));
                    self.souvenirs = entry.snapshot;
                    sort_like_dota(&mut self.souvenirs);
                }
            }
        } else if self.demo_stage == 14 && t >= 20.2 {
            self.demo_stage = 15;
            self.show_history = false;
        } else if self.demo_stage == 15 && t >= 21.5 {
            self.demo_stage = 16;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn render_heroes_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, filter_lower: &str) {
        use std::cmp::Reverse;
        use std::collections::BTreeMap;

        struct HeroStats {
            obtained: usize,
            total: usize,
            missing_canonical: Vec<usize>,
        }

        let mut map: BTreeMap<String, HeroStats> = BTreeMap::new();
        for s in &self.souvenirs {
            for raw in s.hero_source.split([',', '|']) {
                let hero = raw
                    .trim()
                    .trim_start_matches("Core:")
                    .trim_start_matches("Flex:")
                    .trim();
                if hero.is_empty() {
                    continue;
                }
                let entry = map.entry(hero.to_string()).or_insert_with(|| HeroStats {
                    obtained: 0,
                    total: 0,
                    missing_canonical: Vec::new(),
                });
                entry.total += 1;
                if s.obtained {
                    entry.obtained += 1;
                } else {
                    entry.missing_canonical.push(s.index);
                }
            }
        }

        let mut heroes: Vec<(String, HeroStats)> = map
            .into_iter()
            .filter(|(name, _)| filter_lower.is_empty() || name.to_lowercase().contains(filter_lower))
            .collect();

        // Sort: heroes with most missing souvenirs first, completed heroes at bottom.
        heroes.sort_by_key(|(name, st)| (st.missing_canonical.is_empty(), Reverse(st.missing_canonical.len()), name.clone()));

        let need_count = heroes.iter().filter(|(_, st)| !st.missing_canonical.is_empty()).count();
        ui.label(
            RichText::new(format!("Heroes with missing souvenirs: {need_count} / {}", heroes.len()))
                .size(12.0)
                .color(Color32::from_rgb(160, 172, 184)),
        );
        ui.add_space(6.0);

        let mut clicked_toggle_canonical: Option<usize> = None;
        let mut clicked_filter_hero: Option<String> = None;
        let mut clicked_guide_hero: Option<String> = None;
        let hover_ring_id = self.textures.hover_ring_id(ctx);
        let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (hero_name, st) in &heroes {
                    let missing = st.missing_canonical.len();
                    let card_bg = if missing > 0 {
                        Color32::from_rgb(0x21, 0x29, 0x35)
                    } else {
                        Color32::from_rgb(0x18, 0x1e, 0x27)
                    };

                    egui::Frame::none()
                        .fill(card_bg)
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(10.0, 7.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let title_color = if missing > 0 {
                                    Color32::from_rgb(228, 234, 240)
                                } else {
                                    Color32::from_rgb(115, 125, 136)
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(hero_name)
                                                .strong()
                                                .size(13.0)
                                                .color(title_color),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("View in souvenir grid")
                                    .clicked()
                                {
                                    clicked_filter_hero = Some(hero_name.clone());
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Guide")
                                                        .size(11.0)
                                                        .color(Color32::from_rgb(130, 185, 235)),
                                                )
                                                .frame(false),
                                            )
                                            .on_hover_text("Carry & Support item/skill build")
                                            .clicked()
                                        {
                                            clicked_guide_hero = Some(hero_name.clone());
                                        }
                                        ui.add_space(6.0);
                                        let status_text = if missing > 0 {
                                            format!("{missing} needed ({}/{})", st.obtained, st.total)
                                        } else {
                                            format!("Complete ({}/{})", st.obtained, st.total)
                                        };
                                        let status_color = if missing > 0 {
                                            Color32::from_rgb(225, 195, 115)
                                        } else {
                                            Color32::from_rgb(105, 155, 120)
                                        };
                                        ui.label(
                                            RichText::new(status_text)
                                                .size(11.5)
                                                .color(status_color),
                                        );
                                    },
                                );
                            });

                            if !st.missing_canonical.is_empty() {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                                    for &cidx in &st.missing_canonical {
                                        if let Some(entry) =
                                            self.souvenirs.iter().find(|s| s.index == cidx)
                                        {
                                            let tex_pair = self.textures.get_or_load(ctx, entry);
                                            let size = Vec2::splat(30.0);
                                            let (rect, resp) =
                                                ui.allocate_exact_size(size, Sense::click());
                                            ui.painter().image(
                                                tex_pair.gray.id(),
                                                rect,
                                                uv,
                                                Color32::WHITE,
                                            );
                                            if resp.hovered() {
                                                ui.painter().image(
                                                    hover_ring_id,
                                                    rect,
                                                    uv,
                                                    Color32::WHITE,
                                                );
                                            }
                                            let sname = &entry.name;
                                            let sheroes = &entry.hero_source;
                                            resp.clone().on_hover_ui(|ui| {
                                                ui.set_max_width(280.0);
                                                ui.label(RichText::new(sname).strong().size(12.5));
                                                ui.label(
                                                    RichText::new(sheroes)
                                                        .size(11.0)
                                                        .color(Color32::from_rgb(175, 185, 195)),
                                                );
                                            });
                                            if resp.clicked() {
                                                clicked_toggle_canonical = Some(cidx);
                                            }
                                        }
                                    }
                                });
                            }
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(cidx) = clicked_toggle_canonical {
            if let Some(item) = self.souvenirs.iter().find(|s| s.index == cidx).cloned() {
                self.record_action(format!("Obtained {}", item.name));
                if let Some(m) = self.souvenirs.iter_mut().find(|s| s.index == cidx) {
                    m.obtained = true;
                }
                sort_like_dota(&mut self.souvenirs);
                self.persist();
            }
        }
        if let Some(hero) = clicked_filter_hero {
            self.hero_filter = hero;
            self.show_heroes_view = false;
        }
        if let Some(hero) = clicked_guide_hero {
            self.guide = Some(GuideState {
                souvenir_id: None,
                souvenir_name: None,
                available_heroes: vec![hero.clone()],
                selected_hero: hero,
                is_support: false,
            });
        }
    }

    fn render_guide_modal(&mut self, ctx: &egui::Context) {
        let Some(mut gs) = self.guide.take() else {
            return;
        };
        let guides = get_guides();
        let item_atlas = self.textures.item_atlas_id(ctx);
        let mut keep_open = true;

        let title = match &gs.souvenir_name {
            Some(name) => name.clone(),
            None => gs.selected_hero.clone(),
        };

        let dialog_w = (ctx.screen_rect().width() - 28.0).clamp(320.0, 480.0);

        egui::Window::new(title)
            .open(&mut keep_open)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(dialog_w, 0.0))
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(Color32::from_rgb(0x1b, 0x22, 0x2c))
                    .rounding(Rounding::same(6.0)),
            )
            .show(ctx, |ui| {
                if let Some(sid) = &gs.souvenir_id {
                    if let Some(sg) = guides.souvenirs.get(sid) {
                        ui.label(
                            RichText::new(&sg.role)
                                .strong()
                                .size(11.5)
                                .color(Color32::from_rgb(225, 195, 115)),
                        );
                        ui.label(
                            RichText::new(&sg.effect)
                                .size(11.0)
                                .color(Color32::from_rgb(168, 178, 190)),
                        );
                        ui.add_space(6.0);
                    }
                }

                if gs.available_heroes.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                        for h in &gs.available_heroes {
                            if ui
                                .selectable_label(*h == gs.selected_hero, RichText::new(h).size(11.0))
                                .clicked()
                            {
                                gs.selected_hero = h.clone();
                            }
                        }
                    });
                    ui.add_space(6.0);
                }

                if let Some(hg) = guides.heroes.get(&gs.selected_hero) {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} ({})", gs.selected_hero, hg.winrate))
                                .strong()
                                .size(13.0)
                                .color(Color32::from_rgb(225, 232, 238)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .selectable_label(gs.is_support, RichText::new("Support").size(11.5))
                                .clicked()
                            {
                                gs.is_support = true;
                            }
                            if ui
                                .selectable_label(!gs.is_support, RichText::new("Carry").size(11.5))
                                .clicked()
                            {
                                gs.is_support = false;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    let build = if gs.is_support { &hg.support } else { &hg.carry };

                    // Single combined row: items + antiques (sorted by winrate) + Shard & Scepter
                    let parse_wr = |label: &str| -> f32 {
                        label
                            .rsplit_once('(')
                            .and_then(|(_, rest)| rest.split('%').next())
                            .and_then(|num| num.trim().parse::<f32>().ok())
                            .unwrap_or(0.0)
                    };
                    let mut combined: Vec<(&str, bool, f32)> = Vec::new();
                    for raw in &build.items {
                        combined.push((raw.as_str(), false, parse_wr(raw)));
                    }
                    for raw in &build.antiques {
                        combined.push((raw.as_str(), true, parse_wr(raw)));
                    }
                    combined.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
                    combined.push((hg.shard.as_str(), false, 0.0));
                    combined.push((hg.scepter.as_str(), false, 0.0));

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(3.5);
                        for (raw, is_antique, _) in combined {
                            draw_item_tile(
                                ui,
                                raw,
                                &guides.item_index,
                                &guides.item_recipes,
                                item_atlas,
                                is_antique,
                            );
                        }
                    });
                    ui.add_space(6.0);

                    // Lvl 1-30 Skill Build Sequence (2 rows x 15 cols: 1-15, 16-30)
                    let cell_w = ((ui.available_width() - 14.0 * 2.5) / 15.0).clamp(20.0, 32.0);
                    for row_idx in 0..2 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(2.5);
                            for col_idx in 0..15 {
                                let lvl = row_idx * 15 + col_idx;
                                if let Some([code, full_name]) = build.skill_seq.get(lvl) {
                                    let bg = match code.as_str() {
                                        "Q" => Color32::from_rgb(0x28, 0x42, 0x5c),
                                        "W" => Color32::from_rgb(0x28, 0x4e, 0x44),
                                        "E" => Color32::from_rgb(0x4a, 0x3b, 0x26),
                                        "R" => Color32::from_rgb(0x5a, 0x2b, 0x38),
                                        _ => Color32::from_rgb(0x25, 0x2c, 0x36),
                                    };
                                    let cell_sz = Vec2::new(cell_w, 22.0);
                                    let (rect, resp) = ui.allocate_exact_size(cell_sz, Sense::hover());
                                    ui.painter().rect_filled(rect, Rounding::same(3.0), bg);
                                    ui.painter().text(
                                        pos2(rect.center().x, rect.min.y + 5.5),
                                        egui::Align2::CENTER_CENTER,
                                        format!("{}", lvl + 1),
                                        egui::FontId::proportional(7.5),
                                        Color32::from_rgb(150, 162, 175),
                                    );
                                    ui.painter().text(
                                        pos2(rect.center().x, rect.max.y - 6.5),
                                        egui::Align2::CENTER_CENTER,
                                        code,
                                        egui::FontId::proportional(10.0),
                                        Color32::from_rgb(232, 238, 244),
                                    );
                                    resp.on_hover_text(format!("Lvl {}: {}", lvl + 1, full_name));
                                }
                            }
                        });
                    }
                } else {
                    ui.label("No guide data found.");
                }
            });

        if keep_open {
            self.guide = Some(gs);
        }
    }

    fn render_history_drawer(&mut self, ctx: &egui::Context) {
        if !self.show_history {
            return;
        }
        let screen_rect = ctx.screen_rect();
        let drawer_w = 220.0_f32.min(screen_rect.width() * 0.7);
        let top_offset = 66.0_f32;
        let drawer_h = (screen_rect.height() - top_offset - 8.0).max(160.0);

        egui::Area::new(egui::Id::new("history_drawer"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(screen_rect.max.x - drawer_w - 8.0, top_offset))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .fill(SIDEBAR_BG)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2e, 0x39, 0x48)))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width(drawer_w - 24.0);
                        ui.set_height(drawer_h - 24.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("History")
                                    .size(14.0)
                                    .strong()
                                    .color(Color32::from_rgb(215, 222, 230)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×")
                                                .size(14.0)
                                                .color(Color32::from_rgb(160, 170, 180)),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    self.show_history = false;
                                }
                                if !self.history_log.is_empty()
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Clear")
                                                    .size(11.0)
                                                    .color(Color32::from_rgb(140, 150, 162)),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                {
                                    self.confirm_action = Some(ConfirmAction::ClearHistory);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);

                        if self.history_log.is_empty() {
                            ui.label(
                                RichText::new("No changes yet.")
                                    .size(12.0)
                                    .color(Color32::from_rgb(110, 120, 132)),
                            );
                        } else {
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                for (i, entry) in self.history_log.iter().enumerate().rev() {
                                    let resp = ui.add(
                                        egui::Button::new(
                                            RichText::new(format!("{}. {}", i + 1, entry.label))
                                                .size(11.5)
                                                .color(Color32::from_rgb(180, 190, 200)),
                                        )
                                        .frame(false),
                                    );
                                    if resp
                                        .on_hover_text("Click to revert to this state")
                                        .clicked()
                                    {
                                        self.confirm_action = Some(ConfirmAction::RevertHistory(i));
                                    }
                                    ui.add_space(2.0);
                                }
                            });
                        }
                    });
            });
    }

    fn render_confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(action) = self.confirm_action.clone() else {
            return;
        };

        let (title, message) = match action {
            ConfirmAction::Reset => (
                "Confirm Reset",
                "Reset all souvenirs to default (0 / 184)?",
            ),
            ConfirmAction::ClearHistory => (
                "Confirm Clear History",
                "Clear the history log? This cannot be undone.",
            ),
            ConfirmAction::RevertHistory(_) => (
                "Confirm Revert",
                "Revert souvenirs to this history state?",
            ),
        };

        let mut close = false;
        let mut confirmed = false;

        egui::Window::new(title)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(Color32::from_rgb(0x22, 0x2a, 0x36))
                    .rounding(Rounding::same(6.0)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(260.0);
                ui.label(RichText::new(message).size(13.0));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Confirm").clicked() {
                        confirmed = true;
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });

        if confirmed {
            match action {
                ConfirmAction::Reset => self.reset_to_default(),
                ConfirmAction::ClearHistory => {
                    self.history_log.clear();
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.persist();
                }
                ConfirmAction::RevertHistory(idx) => {
                    if let Some(entry) = self.history_log.get(idx).cloned() {
                        self.record_action(format!("Reverted: {}", entry.label));
                        self.souvenirs = entry.snapshot;
                        sort_like_dota(&mut self.souvenirs);
                        self.persist();
                    }
                }
            }
        }
        if close {
            self.confirm_action = None;
        }
    }

    fn render_edit_popup(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.edit.take() else {
            return;
        };

        let mut keep_open = true;
        let mut save_changes = false;

        egui::Window::new(format!("Edit Souvenir #{}", edit.canonical_index + 1))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(Color32::from_rgb(0x22, 0x2a, 0x36))
                    .rounding(Rounding::same(6.0)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(320.0);
                ui.label("Name:");
                ui.text_edit_singleline(&mut edit.name);
                ui.add_space(6.0);

                ui.label("Heroes (comma-separated):");
                ui.text_edit_singleline(&mut edit.hero_source);
                ui.add_space(6.0);

                ui.label("Custom Icon Path or URL (optional):");
                ui.text_edit_singleline(&mut edit.custom_icon);
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        save_changes = true;
                        keep_open = false;
                    }
                    if ui.button("Build Guide").clicked() {
                        if let Some(item) = self
                            .souvenirs
                            .iter()
                            .find(|s| s.index == edit.canonical_index)
                        {
                            let heroes: Vec<String> = item
                                .hero_source
                                .split([',', '|'])
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            let first = heroes.first().cloned().unwrap_or_default();
                            self.guide = Some(GuideState {
                                souvenir_id: Some(item.id.clone()),
                                souvenir_name: Some(item.name.clone()),
                                available_heroes: heroes,
                                selected_hero: first,
                                is_support: false,
                            });
                            keep_open = false;
                        }
                    }
                    if ui.button("Clear Custom Icon").clicked() {
                        edit.custom_icon.clear();
                    }
                    if ui.button("Cancel").clicked() {
                        keep_open = false;
                    }
                });
            });

        if save_changes {
            self.record_action(format!("Edited {}", edit.name));
            if let Some(item) = self
                .souvenirs
                .iter_mut()
                .find(|s| s.index == edit.canonical_index)
            {
                item.name = edit.name;
                item.hero_source = edit.hero_source;
                let trimmed = edit.custom_icon.trim().to_string();
                item.custom_icon = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                };
                self.textures.invalidate(edit.canonical_index);
                self.persist();
            }
        } else if keep_open {
            self.edit = Some(edit);
        }
    }
}
