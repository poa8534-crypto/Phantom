mod output;

use deck_core::{Event, Job, Registry, Tool, process};
use eframe::egui::{self, Color32, Key, Modifiers, RichText};
use output::Output;

const ACCENT: Color32 = Color32::from_rgb(0x3d, 0xd6, 0xa3);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CTFDeck")
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    process::stop_children_on_signals();
    let result =
        eframe::run_native("ctfdeck", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))));
    // Nothing started from the window outlives it.
    process::kill_all();
    result
}

struct App {
    registry: Registry,
    categories: Vec<String>,
    category: Option<String>,
    query: String,
    matches: Vec<usize>,
    selected: Option<usize>,
    args: String,
    job: Option<Job>,
    output: Output,
    status: String,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|style| {
            style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.35);
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(10.0, 5.0);
            style.animation_time = 0.12;
        });
        let registry = Registry::load_system();
        let mut app = Self {
            categories: registry.categories(),
            matches: registry.search("", None),
            registry,
            category: None,
            query: String::new(),
            selected: None,
            args: String::new(),
            job: None,
            output: Output::default(),
            status: "Ready".into(),
        };
        app.select(app.matches.first().copied());
        app.preselect(std::env::args().skip(1).collect());
        app
    }

    /// `--tool NAME [--args TEXT]`, used by the main window to show a suggestion.
    fn preselect(&mut self, argv: Vec<String>) {
        let value = |flag: &str| {
            argv.iter().position(|a| a == flag).and_then(|i| argv.get(i + 1)).cloned()
        };
        let Some(tool) = value("--tool") else { return };
        self.query = tool.rsplit('/').next().unwrap_or(&tool).to_string();
        self.refilter();
        let exact = self.matches.iter().copied().find(|&i| {
            let t = &self.registry.tools[i];
            t.name.eq_ignore_ascii_case(&self.query) || t.program == tool
        });
        // Never fill arguments into a different tool that merely looks similar.
        self.select(exact);
        if exact.is_some()
            && let Some(args) = value("--args")
        {
            self.args = args;
        }
    }

    fn refilter(&mut self) {
        self.matches = self.registry.search(&self.query, self.category.as_deref());
        if !self.selected.is_some_and(|s| self.matches.contains(&s)) {
            self.select(self.matches.first().copied());
        }
    }

    fn select(&mut self, index: Option<usize>) {
        if index != self.selected {
            self.selected = index;
            self.args = index.map(|i| self.registry.tools[i].args.clone()).unwrap_or_default();
        }
    }

    fn tool(&self) -> Option<&Tool> {
        self.selected.map(|i| &self.registry.tools[i])
    }

    fn run(&mut self, ctx: &egui::Context, in_terminal: bool) {
        let Some(tool) = self.tool().cloned() else { return };
        let args = match shell_words::split(&self.args) {
            Ok(args) => args,
            Err(e) => {
                self.status = format!("Check the arguments: {e}");
                return;
            }
        };
        if in_terminal {
            self.status = match open_terminal(&tool, &args) {
                Ok(()) => format!("Opened {} in a terminal", tool.name),
                Err(e) => format!("Could not open a terminal: {e}"),
            };
            return;
        }
        self.output.clear();
        self.output.push(&format!("$ {} {}\n", tool.program, self.args));
        let wake = ctx.clone();
        match Job::spawn(&tool.program, &args, move || wake.request_repaint()) {
            Ok(job) => {
                self.job = Some(job);
                self.status = format!("Running {}", tool.name);
            }
            Err(e) => self.status = format!("Could not start {}: {e}", tool.program),
        }
    }

    /// Take a limited amount of output per frame so the window never stalls.
    fn drain(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        for _ in 0..64 {
            match job.events.try_recv() {
                Ok(Event::Output(text)) => self.output.push(&text),
                Ok(Event::Finished(code)) => {
                    self.status = match code {
                        Some(code) => format!("Finished with exit code {code}"),
                        None => "Stopped".into(),
                    };
                    self.job = None;
                    return;
                }
                Err(_) => return,
            }
        }
        ctx.request_repaint();
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("CTFDeck").color(ACCENT));
        ui.label(RichText::new(format!("{} tools and programs", self.registry.tools.len())).weak());
        ui.separator();
        if !self.registry.problems.is_empty() {
            ui.colored_label(Color32::YELLOW, "Some tool files failed to load")
                .on_hover_text(self.registry.problems.join("\n"));
        }
        let mut picked = None;
        egui::ScrollArea::vertical().id_salt("categories").auto_shrink(false).show(ui, |ui| {
            if ui.selectable_label(self.category.is_none(), "All tools").clicked() {
                picked = Some(None);
            }
            for c in &self.categories {
                let on = self.category.as_ref() == Some(c);
                if ui.selectable_label(on, c.replace('-', " ")).clicked() {
                    picked = Some(Some(c.clone()));
                }
            }
        });
        if let Some(category) = picked {
            self.category = category;
            self.refilter();
        }
    }

    fn tool_list(&mut self, ui: &mut egui::Ui) {
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text("Search tools  (Ctrl+K)")
                .desired_width(f32::INFINITY),
        );
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            search.request_focus();
        }
        if search.changed() {
            self.refilter();
        }
        let row = ui.spacing().interact_size.y;
        let mut picked = None;
        egui::ScrollArea::vertical().id_salt("tools").auto_shrink(false).show_rows(
            ui,
            row,
            self.matches.len(),
            |ui, range| {
                for &i in &self.matches[range] {
                    let on = self.selected == Some(i);
                    if ui.selectable_label(on, &self.registry.tools[i].name).clicked() {
                        picked = Some(i);
                    }
                }
            },
        );
        if picked.is_some() {
            self.select(picked);
        }
    }

    fn workbench(&mut self, ui: &mut egui::Ui) {
        let Some(tool) = self.tool().cloned() else {
            ui.centered_and_justified(|ui| ui.label("No tool matches your search."));
            return;
        };
        ui.heading(&tool.name);
        ui.label(&tool.description);
        ui.label(RichText::new(&tool.program).monospace().weak());

        let field = ui.add(
            egui::TextEdit::singleline(&mut self.args)
                .hint_text("arguments")
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let running = self.job.is_some();
        ui.horizontal_wrapped(|ui| {
            // Root and interactive tools only run in a terminal.
            let can_run = !tool.root && !tool.terminal && !running;
            let run = ui
                .add_enabled(can_run, egui::Button::new("Run here"))
                .on_disabled_hover_text("Root and interactive tools run in a terminal; one job runs at a time.");
            if run.clicked() || (entered && can_run) {
                self.run(ui.ctx(), false);
            }
            let label = if tool.root { "Open in terminal (sudo)" } else { "Open in terminal" };
            if ui.button(label).clicked() {
                self.run(ui.ctx(), true);
            }
            if ui.add_enabled(running, egui::Button::new("Stop")).clicked()
                && let Some(job) = &self.job
            {
                job.stop();
            }
            if ui.button("Copy output").clicked() {
                ui.ctx().copy_text(self.output.text());
            }
            if running {
                ui.spinner();
            }
        });
        ui.label(RichText::new(&self.status).weak());
        ui.separator();

        let row = ui.text_style_height(&egui::TextStyle::Monospace);
        egui::ScrollArea::both().id_salt("output").auto_shrink(false).stick_to_bottom(true).show_rows(
            ui,
            row,
            self.output.lines.len(),
            |ui, range| {
                for line in self.output.lines.range(range) {
                    ui.add(egui::Label::new(RichText::new(line).monospace()).extend());
                }
            },
        );
    }
}

/// Run a tool in the system terminal and keep a shell open afterwards.
fn open_terminal(tool: &Tool, args: &[String]) -> deck_core::Result<()> {
    let mut words = Vec::new();
    if tool.root {
        words.push("sudo");
    }
    words.push(&tool.program);
    words.extend(args.iter().map(String::as_str));
    let folder = deck_core::deck::Paths::system()?.data;
    Ok(process::open_terminal(&folder, &words)?)
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("categories").default_size(210.0).show(ui, |ui| self.sidebar(ui));
        egui::Panel::left("tools").default_size(250.0).show(ui, |ui| self.tool_list(ui));
        egui::CentralPanel::default().show(ui, |ui| self.workbench(ui));
    }
}
