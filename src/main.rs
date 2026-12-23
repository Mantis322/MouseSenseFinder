#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod calc;

use calc::*;
use eframe::egui::{self, Color32, Event, Key, Pos2, Rect, Stroke, ViewportCommand, pos2, vec2};
use std::time::Instant;

const WARMUP: usize = 3;
const COUNTED: usize = 12;
const MISS_PENALTY: f64 = 0.25;
const FOV_Y: f64 = 70.5;

fn main() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 820.0]),
        ..Default::default()
    };
    options.wgpu_options.surface.present_mode = eframe::wgpu::PresentMode::AutoNoVsync;
    eframe::run_native("Sens Bulucu", options, Box::new(|_| Ok(Box::new(App::new()))))
}

struct Run {
    /// Camera (yaw, pitch) in degrees.
    aim: (f64, f64),
    target: (f64, f64),
    dist: f64,
    spawned: Instant,
    hits: usize,
    misses: u32,
    sum_id: f64,
    sum_time: f64,
    /// Only used by the tracking test, where `spawned` is the block start.
    track: Tracking,
}

impl Run {
    fn spawn(&mut self, rng: &mut Rng, now: Instant) {
        self.target = next_target(rng, self.aim, self.hits.is_multiple_of(2));
        self.dist = angle_between(self.aim, self.target);
        self.spawned = now;
        self.misses = 0;
    }
}

struct Test {
    game: usize,
    base: f64,
    dpi: f64,
    order: [usize; BLOCKS],
    /// Target path seed per round for the tracking test, None for flick.
    paths: Option<[u64; 2]>,
    /// One entry per finished block.
    scores: Vec<f64>,
    /// None on the "click when ready" screen.
    run: Option<Run>,
}

#[derive(PartialEq, Debug)]
enum Flow {
    Continue,
    Cancel,
    Done,
}

impl Test {
    fn new(game: usize, base: f64, dpi: f64, rng: &mut Rng) -> Self {
        let order = block_order(rng);
        Test { game, base, dpi, order, paths: None, scores: Vec::new(), run: None }
    }

    /// One frame: the input events in order, then whatever depends only on time.
    fn frame(&mut self, events: &[Event], rng: &mut Rng, now: Instant) -> Flow {
        for event in events {
            let flow = self.handle(event, rng, now);
            if flow != Flow::Continue {
                return flow;
            }
        }
        self.tick(now)
    }

    fn tick(&mut self, now: Instant) -> Flow {
        let block = self.scores.len();
        let (Some(paths), Some(run)) = (self.paths, &mut self.run) else {
            return Flow::Continue;
        };
        let secs = now.duration_since(run.spawned).as_secs_f64();
        // Blocks 1, 3, 5... as numbered on screen are mirrored.
        let mirrored = block.is_multiple_of(2);
        run.target = track_position(paths[block / CANDIDATES], secs, mirrored);
        match run.track.add(secs, angle_between(run.aim, run.target)) {
            Some(score) => self.finish_block(score),
            None => Flow::Continue,
        }
    }

    fn finish_block(&mut self, score: f64) -> Flow {
        self.scores.push(score);
        self.run = None;
        if self.scores.len() == BLOCKS { Flow::Done } else { Flow::Continue }
    }

    fn handle(&mut self, event: &Event, rng: &mut Rng, now: Instant) -> Flow {
        match *event {
            Event::Key { key: Key::Escape, pressed: true, .. } => return Flow::Cancel,
            Event::WindowFocused(false) => self.run = None,
            Event::MouseMoved(delta) => {
                let sens = sens_at(self.base, candidate_x(self.order[self.scores.len()]));
                let step = sens * GAMES[self.game].yaw;
                if let Some(run) = &mut self.run {
                    run.aim.0 += delta.x as f64 * step;
                    run.aim.1 = (run.aim.1 - delta.y as f64 * step).clamp(-89.0, 89.0);
                }
            }
            Event::PointerButton { button: egui::PointerButton::Primary, pressed: true, .. } => {
                return self.click(rng, now);
            }
            _ => {}
        }
        Flow::Continue
    }

    fn click(&mut self, rng: &mut Rng, now: Instant) -> Flow {
        let Some(run) = &mut self.run else {
            let mut run = Run {
                aim: (0.0, 0.0),
                target: (0.0, 0.0),
                dist: 0.0,
                spawned: now,
                hits: 0,
                misses: 0,
                sum_id: 0.0,
                sum_time: 0.0,
                track: Tracking::default(),
            };
            // The tracked target starts under the crosshair, at (0, 0).
            if self.paths.is_none() {
                run.spawn(rng, now);
            }
            self.run = Some(run);
            return Flow::Continue;
        };
        if self.paths.is_some() {
            return Flow::Continue;
        }
        if angle_between(run.aim, run.target) > TARGET_DEG / 2.0 {
            run.misses += 1;
            return Flow::Continue;
        }
        if run.hits >= WARMUP {
            run.sum_id += difficulty(run.dist);
            run.sum_time +=
                now.duration_since(run.spawned).as_secs_f64() + MISS_PENALTY * run.misses as f64;
        }
        run.hits += 1;
        if run.hits < WARMUP + COUNTED {
            run.spawn(rng, now);
            return Flow::Continue;
        }
        // The floor only guards against dividing by zero.
        let score = run.sum_id / run.sum_time.max(1e-3);
        self.finish_block(score)
    }
}

#[derive(Default)]
struct Measure {
    /// Horizontal counts of the drag in progress.
    dx: Option<f64>,
    error: Option<&'static str>,
}

#[derive(PartialEq, Debug)]
enum Measured {
    Continue,
    Cancel,
    Done(u32),
}

impl Measure {
    fn handle(&mut self, event: &Event) -> Measured {
        match *event {
            Event::Key { key: Key::Escape, pressed: true, .. } | Event::WindowFocused(false) => {
                return Measured::Cancel;
            }
            Event::MouseMoved(delta) => {
                if let Some(dx) = &mut self.dx {
                    *dx += delta.x as f64;
                }
            }
            Event::PointerButton { button: egui::PointerButton::Primary, pressed, .. } => {
                if pressed {
                    *self = Measure { dx: Some(0.0), error: None };
                } else if let Some(dx) = self.dx.take() {
                    match dpi_from_counts(dx) {
                        Ok(dpi) => return Measured::Done(dpi),
                        Err(why) => self.error = Some(why),
                    }
                }
            }
            _ => {}
        }
        Measured::Continue
    }
}

struct Outcome {
    tracking: bool,
    game: usize,
    base: f64,
    dpi: f64,
    points: Vec<(f64, f64)>,
    analysis: Analysis,
}

enum Screen {
    Setup,
    Measure(Measure),
    Test(Test),
    Result(Outcome),
}

struct App {
    rng: Rng,
    game: usize,
    tracking: bool,
    sens: String,
    dpi: String,
    screen: Screen,
    grabbed: bool,
}

impl App {
    fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        App {
            rng: Rng(seed),
            game: 0,
            tracking: GAMES[0].tracking,
            sens: "1.0".into(),
            dpi: "800".into(),
            screen: Screen::Setup,
            grabbed: false,
        }
    }

    /// The cursor is grabbed exactly while measuring DPI or running a block.
    fn sync_cursor(&mut self, ctx: &egui::Context) {
        let want = match &self.screen {
            Screen::Measure(_) => true,
            Screen::Test(t) => t.run.is_some(),
            _ => false,
        };
        if want == self.grabbed {
            return;
        }
        self.grabbed = want;
        if want {
            // If Locked is unsupported it fails and Confined stays in effect.
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(egui::CursorGrab::Confined));
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(egui::CursorGrab::Locked));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(egui::CursorGrab::None));
        }
    }

    fn setup(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sens Bulucu");
        ui.add_space(8.0);
        egui::Grid::new("setup").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("Oyun");
            let previous = self.game;
            egui::ComboBox::from_id_salt("game")
                .selected_text(GAMES[self.game].name)
                .show_ui(ui, |ui| {
                    for (i, game) in GAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.game, i, game.name);
                    }
                });
            if self.game != previous {
                self.tracking = GAMES[self.game].tracking;
            }
            ui.end_row();
            ui.label("Test türü");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.tracking, false, "Flick");
                ui.radio_value(&mut self.tracking, true, "Takip");
            });
            ui.end_row();
            let label = ui.label("Mevcut sens");
            ui.text_edit_singleline(&mut self.sens).labelled_by(label.id);
            ui.end_row();
            let label = ui.label("Mouse DPI");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.dpi).labelled_by(label.id);
                if ui.button("DPI ölç").clicked() {
                    self.screen = Screen::Measure(Measure::default());
                }
            });
            ui.end_row();
        });
        match GAMES[self.game].name {
            "Fortnite" => _ = ui.label("Fortnite için yüzde değerini gir (ör. 7,0)."),
            "Rainbow Six Siege" => _ = ui.label("Varsayılan sens çarpanı kabul edilir."),
            _ => {}
        }
        ui.small(
            "DPI yalnızca cm/360 ve eDPI gösterimini etkiler; \
             önerilen oyun içi sens DPI'dan bağımsızdır.",
        );
        ui.add_space(8.0);

        let (sens, dpi) = (parse_positive(&self.sens), parse_positive(&self.dpi));
        for (name, value) in [("Sens", sens), ("DPI", dpi)] {
            if let Err(why) = value {
                ui.colored_label(ui.visuals().error_fg_color, format!("{name}: {why}."));
            }
        }
        let valid = sens.ok().zip(dpi.ok());
        if let Some((sens, dpi)) = valid {
            let cm = cm360(sens, GAMES[self.game].yaw, dpi);
            ui.label(format!("cm/360: {cm:.2}    eDPI: {:.0}", sens * dpi));
        }
        ui.add_space(8.0);
        if ui.add_enabled(valid.is_some(), egui::Button::new("Başla")).clicked()
            && let Some((sens, dpi)) = valid
        {
            let mut test = Test::new(self.game, sens, dpi, &mut self.rng);
            if self.tracking {
                test.paths = Some([self.rng.next_u64(), self.rng.next_u64()]);
            }
            self.screen = Screen::Test(test);
            ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }
        ui.add_space(12.0);
        let task = if self.tracking {
            "nişangahı hareket eden hedefin üstünde tut, tıklamana gerek yok"
        } else {
            "hedefe nişan al ve sol tıkla"
        };
        ui.label(format!(
            "Test tam ekranda 14 kısa bloktan oluşur: {task}. \
             Denenen hassasiyetler gizlidir. Esc testi iptal eder."
        ));
    }

    fn measure(&mut self, ui: &mut egui::Ui) {
        let Screen::Measure(measure) = &mut self.screen else { return };
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        for event in ui.input(|i| i.events.clone()) {
            match measure.handle(&event) {
                Measured::Continue => continue,
                Measured::Done(dpi) => self.dpi = dpi.to_string(),
                Measured::Cancel => {}
            }
            self.screen = Screen::Setup;
            ui.ctx().request_repaint();
            return;
        }
        ui.heading("DPI ölçümü");
        ui.add_space(8.0);
        ui.label(
            "Sol tuşu basılı tut, mouse'u bir banka kartının uzun kenarı (8,56 cm) boyunca \
             düz ve yatay kaydır, sonra tuşu bırak.",
        );
        ui.label("Esc: iptal");
        ui.add_space(8.0);
        if measure.dx.is_some() {
            ui.strong("Ölçülüyor…");
        } else if let Some(why) = measure.error {
            ui.colored_label(ui.visuals().error_fg_color, why);
        }
    }

    fn test(&mut self, ui: &mut egui::Ui) {
        let Screen::Test(test) = &mut self.screen else { return };
        let now = Instant::now();
        let events = ui.input(|i| i.events.clone());
        match test.frame(&events, &mut self.rng, now) {
            Flow::Continue => {
                draw_test(ui, test);
                ui.ctx().request_repaint();
                return;
            }
            Flow::Cancel => self.screen = Screen::Setup,
            Flow::Done => {
                let points = normalized_points(&test.order, &test.scores);
                let analysis = analyze(&points, &mut self.rng);
                let Test { game, base, dpi, paths, .. } = *test;
                let tracking = paths.is_some();
                self.screen =
                    Screen::Result(Outcome { tracking, game, base, dpi, points, analysis });
            }
        }
        ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(false));
        ui.ctx().request_repaint();
    }

    fn result(&mut self, ui: &mut egui::Ui) {
        let Screen::Result(out) = &self.screen else { return };
        let a = &out.analysis;
        let game = &GAMES[out.game];
        let sens = sens_at(out.base, a.x);
        let cm = |s: f64| cm360(s, game.yaw, out.dpi);

        let kind = if out.tracking { "Takip" } else { "Flick" };
        ui.label(format!("{kind} testi: önerilen {} hassasiyeti", game.name));
        ui.label(egui::RichText::new(format!("{sens:.3}")).size(48.0).strong());
        ui.label(format!("cm/360: {:.2}", cm(sens)));
        if let Some((lo, hi)) = a.interval {
            let (lo, hi) = (sens_at(out.base, lo), sens_at(out.base, hi));
            ui.label(format!(
                "İyi aralık: {lo:.3} – {hi:.3}  ({:.2} – {:.2} cm/360)",
                cm(hi),
                cm(lo)
            ));
        }
        ui.add_space(6.0);
        let status = match a.verdict {
            Verdict::Peak => match a.interval {
                Some((lo, hi)) if lo <= 0.0 && 0.0 <= hi => {
                    "Net bir tepe bulundu; mevcut sensin zaten iyi aralıkta."
                }
                _ => "Net bir tepe bulundu.",
            },
            Verdict::Edge(dir) if dir > 0.0 => {
                "En iyi değer test aralığının dışında (daha yüksek) olabilir. \
                 Bu değerle yeniden test et."
            }
            Verdict::Edge(_) => {
                "En iyi değer test aralığının dışında (daha düşük) olabilir. \
                 Bu değerle yeniden test et."
            }
            Verdict::Flat => "Belirgin fark yok, mevcut sensinde kal.",
        };
        ui.strong(status);
        ui.add_space(10.0);
        plot(ui, out);
        ui.add_space(10.0);
        ui.label("Diğer oyunlardaki karşılığı:");
        egui::Grid::new("games").striped(true).spacing([24.0, 4.0]).show(ui, |ui| {
            for g in &GAMES {
                ui.label(g.name);
                ui.label(format!("{:.3}", convert(sens, game.yaw, g.yaw)));
                ui.end_row();
            }
        });
        ui.add_space(10.0);
        if ui.button("Yeniden test et").clicked() {
            self.game = out.game;
            self.tracking = out.tracking;
            self.sens = format!("{sens:.3}");
            // Three decimals would round a tiny sensitivity to an invalid zero.
            if parse_positive(&self.sens).is_err() {
                self.sens = sens.to_string();
            }
            self.dpi = out.dpi.to_string();
            self.screen = Screen::Setup;
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // eframe drops input events while minimized, so also check the focus state itself.
        if ctx.input(|i| i.viewport().focused == Some(false)) {
            match &mut self.screen {
                Screen::Test(test) => test.run = None,
                Screen::Measure(_) => self.screen = Screen::Setup,
                _ => {}
            }
            self.sync_cursor(ctx);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if matches!(self.screen, Screen::Test(_)) {
            self.test(ui);
        } else {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    match self.screen {
                        Screen::Setup => self.setup(ui),
                        Screen::Measure(_) => self.measure(ui),
                        _ => self.result(ui),
                    }
                });
            });
        }
        self.sync_cursor(ui.ctx());
    }
}

/// World point to camera space (right, up, forward).
fn to_camera(p: [f64; 3], (yaw, pitch): (f64, f64)) -> [f64; 3] {
    let dot = |a: [f64; 3]| a[0] * p[0] + a[1] * p[1] + a[2] * p[2];
    [
        dot(direction((yaw + 90.0, 0.0))),
        dot(direction((yaw, pitch + 90.0))),
        dot(direction((yaw, pitch))),
    ]
}

const NEAR: f64 = 0.1;

fn project(c: [f64; 3], screen: Rect) -> Pos2 {
    let focal = screen.height() as f64 / 2.0 / (FOV_Y / 2.0).to_radians().tan();
    screen.center() + vec2((c[0] / c[2] * focal) as f32, (-c[1] / c[2] * focal) as f32)
}

fn draw_line(
    painter: &egui::Painter,
    screen: Rect,
    aim: (f64, f64),
    from: [f64; 3],
    to: [f64; 3],
) {
    let (mut a, mut b) = (to_camera(from, aim), to_camera(to, aim));
    if a[2] < NEAR && b[2] < NEAR {
        return;
    }
    if a[2] > b[2] {
        std::mem::swap(&mut a, &mut b);
    }
    if a[2] < NEAR {
        let t = (NEAR - a[2]) / (b[2] - a[2]);
        a = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    }
    let stroke = Stroke::new(1.0, Color32::from_gray(70));
    painter.line_segment([project(a, screen), project(b, screen)], stroke);
}

fn draw_test(ui: &egui::Ui, test: &Test) {
    let screen = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(screen, 0.0, Color32::from_gray(25));
    let text = |y: f32, size: f32, s: &str| {
        painter.text(
            pos2(screen.center().x, y),
            egui::Align2::CENTER_CENTER,
            s,
            egui::FontId::proportional(size),
            Color32::WHITE,
        );
    };
    let progress = format!("{}/{BLOCKS}", test.scores.len() + 1);
    let Some(run) = &test.run else {
        let y = screen.center().y;
        text(y - 30.0, 36.0, "Hazırsan tıkla");
        text(y + 15.0, 24.0, &progress);
        text(y + 55.0, 16.0, "Esc: testi iptal et");
        if test.paths.is_some() {
            text(y + 85.0, 16.0, "Nişangahı hedefin üstünde tut, tıklama");
        }
        return;
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);

    // Floor grid and far wall, to give a sense of direction.
    for i in -10..=10 {
        let v = 2.0 * i as f64;
        draw_line(painter, screen, run.aim, [v, -4.0, -20.0], [v, -4.0, 20.0]);
        draw_line(painter, screen, run.aim, [-20.0, -4.0, v], [20.0, -4.0, v]);
        draw_line(painter, screen, run.aim, [v, -4.0, 20.0], [v, 8.0, 20.0]);
    }
    for i in -2..=4 {
        let h = 2.0 * i as f64;
        draw_line(painter, screen, run.aim, [-20.0, h, 20.0], [20.0, h, 20.0]);
    }

    // Outline of the hit cone itself, so what is drawn is exactly what can be hit.
    let outline: Vec<[f64; 3]> = (0..32)
        .map(|k| {
            let edge = offset(run.target, TARGET_DEG / 2.0, k as f64 * 360.0 / 32.0);
            to_camera(direction(edge), run.aim)
        })
        .collect();
    if outline.iter().all(|c| c[2] > NEAR) {
        let points = outline.iter().map(|&c| project(c, screen)).collect();
        let color = Color32::from_rgb(255, 90, 60);
        painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    }

    let c = screen.center();
    let stroke = Stroke::new(2.0, Color32::from_rgb(0, 255, 120));
    for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
        painter.line_segment([c + d * 3.0, c + d * 8.0], stroke);
    }
    text(screen.top() + 24.0, 16.0, &progress);
}

fn plot(ui: &mut egui::Ui, out: &Outcome) {
    ui.label("Performans (tur ortalamasına göre) ve hassasiyet:");
    let width = ui.available_width().min(640.0);
    let (response, painter) = ui.allocate_painter(vec2(width, 260.0), egui::Sense::hover());
    let area = response.rect.shrink2(vec2(36.0, 22.0));
    let a = &out.analysis;
    let curve_points: Vec<(f64, f64)> = (0..=100)
        .map(|i| {
            let x = i as f64 / 50.0 - 1.0;
            (x, curve(a.coeffs, x))
        })
        .collect();
    let ys = out.points.iter().chain(&curve_points).map(|p| p.1);
    let lo = ys.clone().fold(f64::INFINITY, f64::min);
    let hi = ys.fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(0.05);
    let at = |(x, y): (f64, f64)| {
        pos2(
            area.left() + area.width() * ((x + 1.0) / 2.0) as f32,
            area.bottom() - area.height() * ((y - lo) / span) as f32,
        )
    };
    let weak = ui.visuals().weak_text_color();
    let color = ui.visuals().text_color();
    let font = egui::FontId::proportional(12.0);

    painter.line_segment([area.left_bottom(), area.right_bottom()], Stroke::new(1.0, weak));
    painter.line_segment([area.left_top(), area.left_bottom()], Stroke::new(1.0, weak));
    for x in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        painter.text(
            at((x, lo)) + vec2(0.0, 6.0),
            egui::Align2::CENTER_TOP,
            format!("{:.3}", sens_at(out.base, x)),
            font.clone(),
            color,
        );
    }
    for y in [lo, lo + span] {
        painter.text(
            at((-1.0, y)) - vec2(6.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            format!("{y:.2}"),
            font.clone(),
            color,
        );
    }
    let best = Stroke::new(1.0, Color32::from_rgb(0, 170, 90));
    painter.line_segment([at((a.x, lo)), at((a.x, lo + span))], best);
    let line = curve_points.iter().map(|&p| at(p)).collect();
    painter.add(egui::Shape::line(line, Stroke::new(2.0, Color32::from_rgb(70, 140, 255))));
    for &p in &out.points {
        painter.circle_filled(at(p), 4.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn click() -> Event {
        Event::PointerButton {
            pos: Pos2::ZERO,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }
    }

    fn started() -> (Test, Rng, Instant) {
        let mut rng = Rng(1);
        let mut test = Test::new(0, 1.0, 800.0, &mut rng);
        let now = Instant::now();
        test.handle(&click(), &mut rng, now);
        (test, rng, now)
    }

    /// Mouse motion that puts the crosshair on the current target.
    fn aim_at_target(test: &Test) -> Event {
        let run = test.run.as_ref().unwrap();
        let x = candidate_x(test.order[test.scores.len()]);
        let step = sens_at(test.base, x) * GAMES[test.game].yaw;
        Event::MouseMoved(vec2(
            ((run.target.0 - run.aim.0) / step) as f32,
            ((run.aim.1 - run.target.1) / step) as f32,
        ))
    }

    #[test]
    fn start_click_is_not_a_shot_and_starts_the_timer() {
        let (test, _, now) = started();
        let run = test.run.unwrap();
        assert_eq!((run.hits, run.misses, run.aim), (0, 0, (0.0, 0.0)));
        assert_eq!(run.spawned, now);
    }

    #[test]
    fn motion_before_click_counts_and_click_before_motion_misses() {
        let (mut test, mut rng, now) = started();
        let motion = aim_at_target(&test);
        test.handle(&click(), &mut rng, now);
        test.handle(&motion, &mut rng, now);
        assert_eq!(test.run.as_ref().unwrap().misses, 1);
        assert_eq!(test.run.as_ref().unwrap().hits, 0);
        test.handle(&click(), &mut rng, now);
        assert_eq!(test.run.as_ref().unwrap().hits, 1);
    }

    #[test]
    fn full_test_scores_only_counted_targets_with_miss_penalty() {
        let (mut test, mut rng, mut now) = started();
        let mut flow = Flow::Continue;
        for block in 0..BLOCKS {
            if block > 0 {
                test.handle(&click(), &mut rng, now);
            }
            let mut id = 0.0;
            for i in 0..WARMUP + COUNTED {
                // Warmup is slow on purpose: it must not show up in the score.
                now += Duration::from_secs(if i < WARMUP { 100 } else { 1 });
                if i >= WARMUP {
                    id += difficulty(test.run.as_ref().unwrap().dist);
                    test.handle(&click(), &mut rng, now);
                }
                let motion = aim_at_target(&test);
                test.handle(&motion, &mut rng, now);
                flow = test.handle(&click(), &mut rng, now);
            }
            let expected = id / (COUNTED as f64 * (1.0 + MISS_PENALTY));
            assert!((test.scores[block] - expected).abs() < 1e-9);
            assert!(test.run.is_none());
        }
        assert_eq!(flow, Flow::Done);
    }

    #[test]
    fn focus_loss_restarts_the_block_and_escape_cancels() {
        let (mut test, mut rng, now) = started();
        let motion = aim_at_target(&test);
        test.handle(&motion, &mut rng, now);
        test.handle(&click(), &mut rng, now);
        test.handle(&Event::WindowFocused(false), &mut rng, now);
        assert!(test.run.is_none() && test.scores.is_empty());
        test.handle(&click(), &mut rng, now);
        assert_eq!(test.run.as_ref().unwrap().hits, 0);

        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        assert_eq!(test.handle(&escape, &mut rng, now), Flow::Cancel);
        test.run = None;
        assert_eq!(test.handle(&escape, &mut rng, now), Flow::Cancel);
    }

    #[test]
    fn dpi_measurement_counts_only_the_drag() {
        let release = Event::PointerButton {
            pos: Pos2::ZERO,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        };
        let motion = |x| Event::MouseMoved(vec2(x, 7.0));
        let mut m = Measure::default();
        // A release left over from opening the screen, and motion without the button.
        assert_eq!(m.handle(&release), Measured::Continue);
        m.handle(&motion(5000.0));
        m.handle(&click());
        m.handle(&motion(100.0));
        assert_eq!(m.handle(&release), Measured::Continue);
        assert!(m.error.is_some());
        m.handle(&click());
        m.handle(&motion(2696.0));
        assert_eq!(m.handle(&release), Measured::Done(800));
        assert_eq!(m.handle(&Event::WindowFocused(false)), Measured::Cancel);
    }

    fn started_tracking() -> (Test, Rng, Instant) {
        let mut rng = Rng(1);
        let mut test = Test::new(0, 1.0, 800.0, &mut rng);
        test.paths = Some([rng.next_u64(), rng.next_u64()]);
        let now = Instant::now();
        test.frame(&[click()], &mut rng, now);
        (test, rng, now)
    }

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    fn escape() -> Event {
        Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn tracking_blocks_end_by_time_alone_and_share_a_path_per_round() {
        let (mut test, mut rng, mut now) = started_tracking();
        let mut targets = Vec::new();
        let mut flow = Flow::Continue;
        for block in 0..BLOCKS {
            if block > 0 {
                test.frame(&[click()], &mut rng, now);
            }
            assert_eq!(test.run.as_ref().unwrap().target, (0.0, 0.0));
            test.frame(&[], &mut rng, now + secs(5.0));
            let (yaw, pitch) = test.run.as_ref().unwrap().target;
            targets.push((if block % 2 == 0 { -yaw } else { yaw }, pitch));
            now += secs(TRACK_END);
            flow = test.frame(&[], &mut rng, now);
            assert!(test.run.is_none());
            assert_eq!(test.scores.len(), block + 1);
        }
        assert_eq!(flow, Flow::Done);
        assert!(targets[..CANDIDATES].iter().all(|&t| t == targets[0]));
        assert!(targets[CANDIDATES..].iter().all(|&t| t == targets[CANDIDATES]));
        assert_ne!(targets[0], targets[CANDIDATES]);
    }

    #[test]
    fn frame_rate_changes_neither_the_path_nor_the_score() {
        let play = |fps: u32| {
            let (mut test, mut rng, now) = started_tracking();
            let mut halfway = (0.0, 0.0);
            for frame in 1..=12 * fps {
                test.frame(&[], &mut rng, now + secs(frame as f64 / fps as f64));
                if frame == 6 * fps {
                    halfway = test.run.as_ref().unwrap().target;
                }
            }
            (halfway, test.scores[0])
        };
        let (slow, fast) = (play(30), play(1000));
        assert_eq!(slow.0, fast.0);
        assert!((slow.1 / fast.1 - 1.0).abs() < 0.01, "{} {}", slow.1, fast.1);
    }

    #[test]
    fn perfect_tracking_scores_the_maximum() {
        let (mut test, mut rng, now) = started_tracking();
        for frame in 1..=1200 {
            let t = now + secs(frame as f64 / 100.0);
            // The motion lands on where the target will be once this frame advances it.
            let run = test.run.as_ref().unwrap();
            let seed = test.paths.unwrap()[0];
            let goal = track_position(seed, t.duration_since(run.spawned).as_secs_f64(), true);
            let step = sens_at(test.base, candidate_x(test.order[0])) * GAMES[test.game].yaw;
            let motion = Event::MouseMoved(vec2(
                ((goal.0 - run.aim.0) / step) as f32,
                ((run.aim.1 - goal.1) / step) as f32,
            ));
            test.frame(&[motion], &mut rng, t);
        }
        assert!((test.scores[0] - 1.0 / 0.8).abs() < 1e-3, "{}", test.scores[0]);
    }

    #[test]
    fn clicks_do_nothing_while_tracking_and_focus_loss_restarts_the_block() {
        let (mut test, mut rng, now) = started_tracking();
        test.frame(&[], &mut rng, now + secs(3.0));
        let target = test.run.as_ref().unwrap().target;
        test.frame(&[click(), click()], &mut rng, now + secs(3.0));
        let run = test.run.as_ref().unwrap();
        assert_eq!((run.target, run.spawned, run.misses), (target, now, 0));
        assert!(test.scores.is_empty());

        test.frame(&[Event::WindowFocused(false)], &mut rng, now + secs(20.0));
        assert!(test.run.is_none() && test.scores.is_empty());
        let later = now + secs(30.0);
        test.frame(&[click()], &mut rng, later);
        test.frame(&[], &mut rng, later + secs(3.0));
        assert_eq!(test.run.as_ref().unwrap().target, target);

        assert_eq!(test.frame(&[escape()], &mut rng, later + secs(40.0)), Flow::Cancel);
        test.run = None;
        assert_eq!(test.frame(&[escape()], &mut rng, later), Flow::Cancel);
    }

    #[test]
    fn last_tracking_block_leaves_fullscreen_and_releases_the_cursor() {
        let (mut test, _, _) = started_tracking();
        test.scores = vec![1.0; BLOCKS - 1];
        test.run.as_mut().unwrap().spawned = Instant::now() - secs(TRACK_END);
        let mut app = App::new();
        app.screen = Screen::Test(test);
        app.grabbed = true;
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |ui| {
            app.test(ui);
            app.sync_cursor(ui.ctx());
        });
        let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&ViewportCommand::Fullscreen(false)));
        assert!(commands.contains(&ViewportCommand::CursorGrab(egui::CursorGrab::None)));
        assert!(matches!(&app.screen, Screen::Result(out) if out.tracking));
        output.drop_without_applying_deltas();
    }

    #[test]
    fn camera_projection_matches_valorant_fov() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
        let aim = (37.0, 20.0);
        let ahead = project(to_camera(direction(aim), aim), screen);
        assert!((ahead - screen.center()).length() < 1e-3);
        // Half of the 103° horizontal FOV lands on the right edge.
        let side = project(to_camera(direction((51.5, 0.0)), (0.0, 0.0)), screen);
        assert!((side.x - 1600.0).abs() < 2.0, "{}", side.x);
    }

    #[test]
    fn default_fonts_have_turkish_glyphs() {
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
        ctx.fonts_mut(|fonts| {
            let font = egui::FontId::proportional(14.0);
            assert!(fonts.has_glyphs(&font, "çÇğĞıİöÖşŞüÜ°²–…"));
        });
    }
}
