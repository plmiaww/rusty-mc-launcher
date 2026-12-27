use eframe::egui;
use rusty_launcher::{
    config::Config,
    launcher::{Loader, ProgressReporter},
    mojang::{build_command, ensure_installed, fetch_manifest, load_client_json, LaunchOptions, ManifestVersion},
    modrinth::{search_mods, ModHit},
    util::{offline_uuid, validate_username},
    Result,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::runtime::Runtime;

const APP_TITLE: &str = "Rusty Launcher";
const APP_VERSION: &str = "1.0.0";
const GAME_DIR_NAME: &str = "minecraft_data";
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 170, 255);
const ACCENT_HOVER: egui::Color32 = egui::Color32::from_rgb(30, 190, 255);
const CARD_BG: egui::Color32 = egui::Color32::from_rgb(28, 28, 38);
const PANEL_BG: egui::Color32 = egui::Color32::from_rgb(22, 22, 30);
const TEXT_MUTED: egui::Color32 = egui::Color32::from_gray(150);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 850.0])
            .with_min_inner_size([1100.0, 700.0])
            .with_icon(load_icon()),
        ..Default::default()
    };
    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(|_cc| {
            _cc.egui_ctx.set_visuals(dawn_visuals());
            Ok(Box::new(LauncherApp::new()))
        }),
    )
}

fn load_icon() -> eframe::egui::IconData {
    let mut pixels = Vec::new();
    for _ in 0..32 * 32 {
        pixels.extend_from_slice(&[0x2d, 0x2d, 0x2d, 0xff]);
    }
    for y in 10..22 {
        for x in 11..21 {
            if x == 11 || x == 20 || (y == 10 && x > 11 && x < 20) || (y == 16 && x > 11 && x < 20) {
                let idx = (y * 32 + x) * 4;
                if idx + 3 < pixels.len() {
                    pixels[idx] = 0x00;
                    pixels[idx + 1] = 0xaa;
                    pixels[idx + 2] = 0xff;
                    pixels[idx + 3] = 0xff;
                }
            }
        }
    }
    eframe::egui::IconData {
        rgba: pixels,
        width: 32,
        height: 32,
    }
}

fn dawn_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgb(16, 16, 22);
    visuals.panel_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_fill = CARD_BG;
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(38, 38, 52);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.hovered.bg_fill = ACCENT_HOVER;
    visuals.widgets.open.bg_fill = ACCENT;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.hyperlink_color = ACCENT;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(60, 60, 80));
    visuals.window_rounding = egui::Rounding::same(16.0);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(12.0);
    visuals.widgets.inactive.rounding = egui::Rounding::same(12.0);
    visuals.widgets.active.rounding = egui::Rounding::same(12.0);
    visuals.widgets.hovered.rounding = egui::Rounding::same(12.0);
    visuals.widgets.open.rounding = egui::Rounding::same(12.0);
    visuals.button_frame = false;
    visuals.faint_bg_color = egui::Color32::from_rgb(40, 40, 55);
    visuals
}

struct DownloadItem {
    name: String,
    status: String,
    progress: f32,
    done: bool,
    failed: bool,
    error: Option<String>,
}

struct LauncherApp {
    config: Config,
    game_dir: PathBuf,
    progress: Arc<std::sync::Mutex<ProgressReporter>>,
    logs: Vec<String>,
    status: String,
    installing: bool,
    version_list: Vec<String>,
    selected_version_idx: usize,
    available_versions: Vec<ManifestVersion>,
    fetching_versions: bool,
    loader: Loader,
    ram_gb: u32,
    java_path: String,
    java_status: String,
    show_only_installed: bool,
    runtime: Arc<Runtime>,
    task: Option<tokio::task::JoinHandle<Result<()>>>,
    versions_task: Option<tokio::task::JoinHandle<Result<Vec<ManifestVersion>>>>,
    tab: AppTab,
    downloads: Vec<DownloadItem>,
    download_logs: Vec<String>,
    mod_search_query: String,
    mod_results: Vec<ModHit>,
    searching_mods: bool,
    install_progress: f32,
    install_status: String,
}

#[derive(PartialEq, Clone, Copy)]
enum AppTab {
    Play,
    Downloads,
    Mods,
    Settings,
    Console,
}

impl Default for AppTab {
    fn default() -> Self {
        AppTab::Play
    }
}
impl LauncherApp {
    fn new() -> Self {
        let runtime = Arc::new(Runtime::new().expect("Cannot create Tokio runtime"));
        let config_path = PathBuf::from("config.json");
        let config = Config::load(&config_path);
        let game_dir = dunce::canonicalize(PathBuf::from(GAME_DIR_NAME))
            .unwrap_or_else(|_| PathBuf::from(GAME_DIR_NAME));

        let loader = match config.loader.as_str() {
            "Fabric" => Loader::Fabric,
            "Forge" => Loader::Forge,
            _ => Loader::Vanilla,
        };

        let version_list: Vec<String> = vec![
            "1.21.4".to_string(),
            "1.20.4".to_string(),
            "1.19.4".to_string(),
            "1.18.2".to_string(),
            "1.16.5".to_string(),
            "1.12.2".to_string(),
            "1.8.9".to_string(),
        ];

        let selected_version_idx = version_list
            .iter()
            .position(|v| v == &config.version)
            .unwrap_or(0);

        let downloader = match rusty_launcher::download::Downloader::new() {
            Ok(d) => d,
            Err(e) => {
                eprintln!("Failed to create downloader: {e}");
                std::process::exit(1);
            }
        };
        let runtime_clone = Arc::clone(&runtime);
        let versions_task = Some(runtime_clone.spawn(async move {
            let versions = fetch_manifest(&downloader).await?;
            Ok(versions)
        }));

        let java_path = config.java_path.clone();
        let java_status = if java_path.is_empty() {
            "Detecting Java...".to_string()
        } else {
            format!("Java: {}", java_path)
        };

        Self {
            config: config.clone(),
            game_dir,
            progress: Arc::new(std::sync::Mutex::new(ProgressReporter::new())),
            logs: Vec::new(),
            status: "Fetching version list...".to_string(),
            installing: false,
            version_list,
            selected_version_idx,
            available_versions: Vec::new(),
            fetching_versions: true,
            loader,
            ram_gb: config.ram_gb,
            java_path,
            java_status,
            show_only_installed: config.only_installed,
            runtime,
            task: None,
            versions_task,
            tab: AppTab::default(),
            downloads: Vec::new(),
            download_logs: Vec::new(),
            mod_search_query: String::new(),
            mod_results: Vec::new(),
            searching_mods: false,
            install_progress: 0.0,
            install_status: String::new(),
        }
    }

    fn log(&mut self, msg: String) {
        let timestamp = chrono::Local::now().format("%H:%M:%S").to_string();
        self.logs.push(format!("[{timestamp}] {msg}"));
        if self.logs.len() > 500 {
            self.logs.remove(0);
        }
    }

    fn save_config(&self) {
        let mut cfg = self.config.clone();
        cfg.loader = format!("{:?}", self.loader);
        cfg.version = self.version_list[self.selected_version_idx].clone();
        cfg.ram_gb = self.ram_gb;
        cfg.java_path = self.java_path.clone();
        cfg.only_installed = self.show_only_installed;
        let _ = cfg.save(&PathBuf::from("config.json"));
    }

    fn check_versions_task(&mut self) {
        if let Some(task) = self.versions_task.take() {
            if task.is_finished() {
                match self.runtime.block_on(task) {
                    Ok(versions_result) => match versions_result {
                        Ok(versions) => {
                            self.available_versions = versions;
                            self.version_list = self
                                .available_versions
                                .iter()
                                .filter(|v| v.kind == "release")
                                .map(|v| v.id.clone())
                                .collect();
                            if self.version_list.is_empty() {
                                self.version_list = vec!["1.21.4".to_string()];
                            }
                            let idx = self
                                .version_list
                                .iter()
                                .position(|v| v == &self.config.version)
                                .unwrap_or(0);
                            self.selected_version_idx = idx;
                            self.status = "Ready".to_string();
                            self.log(format!("Fetched {} versions from Mojang API", self.version_list.len()));
                        }
                        Err(e) => {
                            self.log(format!("Failed to fetch versions: {e}"));
                            self.status = "Failed to fetch versions".to_string();
                        }
                    },
                    Err(e) => {
                        self.log(format!("Versions task error: {e}"));
                        self.status = "Failed to fetch versions".to_string();
                    }
                }
                self.fetching_versions = false;
            } else {
                self.versions_task = Some(task);
            }
        }
    }

    fn start_install_and_launch(&mut self) {
        if self.installing {
            return;
        }
        if let Err(e) = validate_username(&self.config.username) {
            self.log(format!("Username error: {e}"));
            self.status = format!("Error: {e}");
            return;
        }

        let version = self.version_list[self.selected_version_idx].clone();
        let username = self.config.username.clone();
        let ram_gb = self.ram_gb;
        let java_path = self.java_path.clone();
        let game_dir = self.game_dir.clone();
        let runtime_inner = Arc::clone(&self.runtime);
        let rt_for_async = Arc::clone(&self.runtime);

        self.installing = true;
        self.status = "Installing version...".to_string();
        self.install_progress = 0.0;
        self.install_status = format!("Preparing {}...", version);
        self.log(format!("Starting: version={version}, loader={:?}, nick={username}", self.loader));

        self.downloads.clear();
        self.download_logs.clear();
        self.download_logs.push(format!("[{}] Starting installation of {}...", chrono::Local::now().format("%H:%M:%S"), version));

        let task = runtime_inner.spawn(async move {
            let downloader = rusty_launcher::download::Downloader::new()?;
            let rep = ProgressReporter::new();
            rep.status("Downloading version JSON...");

            let json = load_client_json(&downloader, &game_dir, &version, &rep).await?;

            rep.status("Installing version...");
            ensure_installed(&downloader, &game_dir, &json, &rep).await?;

            let uuid = offline_uuid(&username);
            let options = LaunchOptions {
                username,
                uuid,
                token: "0".to_string(),
                ram_gb,
                java_path,
                game_dir,
                launcher_name: "RustyLauncher".to_string(),
                launcher_version: APP_VERSION.to_string(),
                server: None,
                port: None,
            };
            let command = build_command(&json, &options)?;

            let mut child = tokio::process::Command::new(&options.java_path)
                .args(&command[1..])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .current_dir(&options.game_dir)
                .spawn()?;

            if let Some(stdout) = child.stdout.take() {
                let rt = Arc::clone(&rt_for_async);
                rt.spawn(async move {
                    use tokio::io::AsyncBufReadExt;
                    let reader = tokio::io::BufReader::new(stdout);
                    let mut lines = reader.lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        if !line.is_empty() {
                            eprintln!("[GAME] {line}");
                        }
                    }
                });
            }

            if let Some(stderr) = child.stderr.take() {
                let rt = Arc::clone(&rt_for_async);
                rt.spawn(async move {
                    use tokio::io::AsyncBufReadExt;
                    let reader = tokio::io::BufReader::new(stderr);
                    let mut lines = reader.lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        if !line.is_empty() {
                            eprintln!("[GAME ERR] {line}");
                        }
                    }
                });
            }

            let status = child.wait().await?;
            eprintln!("[LAUNCHER] Game exited with code: {:?}", status.code());
            Ok(())
        });

        self.task = Some(task);
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.check_versions_task();

        if let Some(task) = self.task.take() {
            if task.is_finished() {
                match self.runtime.block_on(task) {
                    Ok(Ok(())) => {
                        self.status = "Ready".to_string();
                        self.log("Game exited successfully".to_string());
                    }
                    Ok(Err(e)) => {
                        self.status = format!("Error: {e}");
                        self.log(format!("Error: {e}"));
                    }
                    Err(e) => {
                        self.status = format!("Task error: {e}");
                        self.log(format!("Task error: {e}"));
                    }
                }
                self.installing = false;
            } else {
                self.task = Some(task);
            }
        }

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let icon = egui::RichText::new("\u{1F3AE}").size(40.0);
                ui.label(icon);
                ui.add_space(16.0);
                ui.heading(
                    egui::RichText::new(APP_TITLE)
                        .strong()
                        .size(32.0)
                        .color(ACCENT),
                );
                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new(format!("v{APP_VERSION}"))
                        .small()
                        .color(TEXT_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.installing {
                        ui.label(
                            egui::RichText::new(&self.status)
                                .strong()
                                .color(ACCENT),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(&self.status)
                                .strong()
                                .color(egui::Color32::from_gray(180)),
                        );
                    }
                });
            });
            ui.add_space(4.0);
            ui.separator();
        });

        egui::SidePanel::left("sidebar")
            .default_width(260.0)
            .show(ctx, |ui| {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Rusty Launcher")
                            .strong()
                            .size(28.0)
                            .color(ACCENT),
                    );
                    ui.label(
                        egui::RichText::new(format!("v{APP_VERSION}"))
                            .small()
                            .color(TEXT_MUTED),
                    );
                });
                ui.add_space(24.0);
                ui.label(
                    egui::RichText::new("NAVIGATION")
                        .small()
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                let tab_data = [
                    (AppTab::Play, "\u{1F3B2}", "Play"),
                    (AppTab::Downloads, "\u{2B07}", "Downloads"),
                    (AppTab::Mods, "\u{1F4BB}", "Mods"),
                    (AppTab::Settings, "\u{2699}", "Settings"),
                    (AppTab::Console, "\u{1F4AC}", "Console"),
                ];

                for (tab, icon, label) in tab_data {
                    let selected = self.tab == tab;
                    let btn = egui::Button::new(
                        egui::RichText::new(format!("{icon}  {label}"))
                            .strong()
                            .color(if selected {
                                egui::Color32::from_rgb(16, 16, 22)
                            } else {
                                egui::Color32::from_gray(200)
                            }),
                    )
                    .min_size([220.0, 48.0].into())
                    .fill(if selected {
                        ACCENT
                    } else {
                        egui::Color32::from_rgb(30, 30, 42)
                    });
                    if ui.add(btn).clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(8.0);
                }

                ui.add_space(24.0);
                ui.separator();
                ui.add_space(16.0);

                ui.label(
                    egui::RichText::new("VERSION")
                        .small()
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                if self.fetching_versions {
                    ui.label(
                        egui::RichText::new("Fetching...")
                            .color(TEXT_MUTED),
                    );
                } else {
                    let sel = &self.version_list[self.selected_version_idx];
                    ui.label(
                        egui::RichText::new(sel)
                            .strong()
                            .color(ACCENT)
                            .size(20.0),
                    );
                }

                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new("LOADER")
                        .small()
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!("{:?}", self.loader))
                        .strong()
                        .color(egui::Color32::from_gray(210)),
                );

                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new("JAVA")
                        .small()
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                let java_display = if self.java_path.is_empty() {
                    "Not detected".to_string()
                } else {
                    self.java_path.clone()
                };
                ui.label(
                    egui::RichText::new(java_display)
                        .small()
                        .color(TEXT_MUTED),
                );

                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new(&self.java_status)
                        .small()
                        .color(TEXT_MUTED),
                );
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            match self.tab {
                AppTab::Play => self.render_play_tab(ui),
                AppTab::Downloads => self.render_downloads_tab(ui),
                AppTab::Mods => self.render_mods_tab(ui),
                AppTab::Settings => self.render_settings_tab(ui),
                AppTab::Console => self.render_console_tab(ui),
            }
        });

        egui::TopBottomPanel::bottom("bottom_bar").show(ctx, |ui| {
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Game dir: ")
                        .small()
                        .color(TEXT_MUTED),
                );
                ui.label(
                    egui::RichText::new(self.game_dir.display().to_string())
                        .small()
                        .monospace()
                        .color(egui::Color32::from_gray(160)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Open folder").clicked() {
                        let _ = open::that(&self.game_dir);
                    }
                });
            });
        });

        self.config.loader = format!("{:?}", self.loader);
        self.config.version = self.version_list[self.selected_version_idx].clone();
        self.config.ram_gb = self.ram_gb;
        self.config.only_installed = self.show_only_installed;
        self.save_config();

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

impl LauncherApp {
    fn render_play_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Play Minecraft").strong().size(36.0).color(ACCENT));
        ui.add_space(24.0);

        ui.group(|ui| {
            ui.set_min_width(500.0);
            ui.vertical(|ui| {
                ui.spacing();
                ui.label(egui::RichText::new("Player name:").strong().size(16.0));
                ui.text_edit_singleline(&mut self.config.username);
                if self.config.username.is_empty() || self.config.username.contains(char::is_whitespace) {
                    ui.label(egui::RichText::new("Invalid (no spaces)").small().color(egui::Color32::from_rgb(255, 80, 80)));
                }
                ui.add_space(16.0);

                ui.label(egui::RichText::new("Loader:").strong().size(16.0));
                egui::ComboBox::from_id_salt("loader_select")
                    .selected_text(format!("{:?}", self.loader))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.loader, Loader::Vanilla, "Vanilla");
                        ui.selectable_value(&mut self.loader, Loader::Fabric, "Fabric");
                        ui.selectable_value(&mut self.loader, Loader::Forge, "Forge");
                    });
                ui.add_space(16.0);

                ui.label(egui::RichText::new("Version:").strong().size(16.0));
                if self.fetching_versions {
                    ui.label("Fetching...");
                } else {
                    egui::ComboBox::from_id_salt("version_select")
                        .selected_text(&self.version_list[self.selected_version_idx])
                        .show_ui(ui, |ui| {
                            for (i, v) in self.version_list.iter().enumerate() {
                                ui.selectable_value(&mut self.selected_version_idx, i, v);
                            }
                        });
                }
                ui.add_space(16.0);

                ui.label(egui::RichText::new("RAM (GB):").strong().size(16.0));
                ui.add(egui::Slider::new(&mut self.ram_gb, 1..=12));
                ui.add_space(16.0);

                ui.label(egui::RichText::new("Java path:").strong().size(16.0));
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.java_path);
                    let browse_btn = egui::Button::new("Browse");
                    if ui.add(browse_btn.min_size([80.0, 32.0].into())).clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            self.java_path = path.display().to_string();
                        }
                    }
                    let detect_btn = egui::Button::new("Detect");
                    if ui.add(detect_btn.min_size([80.0, 32.0].into())).clicked() {
                        self.java_path = detect_java().unwrap_or_default();
                        self.java_status = if self.java_path.is_empty() {
                            "Java not found".to_string()
                        } else {
                            format!("Java: {}", self.java_path)
                        };
                    }
                });
                ui.spacing();
            });
        });

        ui.add_space(24.0);

        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_only_installed, "Only show installed versions locally");
        });

        ui.add_space(32.0);

        let btn_label = if self.installing {
            "Installing & Launching..."
        } else {
            "PLAY"
        };
        let btn = egui::Button::new(egui::RichText::new(btn_label).strong().size(22.0))
            .min_size([220.0, 60.0].into())
            .fill(ACCENT);
        if ui.add_enabled(!self.installing, btn).clicked() {
            self.start_install_and_launch();
        }

        ui.add_space(20.0);

        if self.installing {
            ui.label(
                egui::RichText::new(&self.install_status)
                    .strong()
                    .color(ACCENT),
            );
            ui.add(egui::ProgressBar::new(self.install_progress)
                .desired_height(20.0)
                .show_percentage());
        } else if !self.status.is_empty() {
            ui.label(
                egui::RichText::new(&self.status)
                    .small()
                    .color(TEXT_MUTED),
            );
        }
    }

    fn render_downloads_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Downloads").strong().size(36.0).color(ACCENT));
        ui.add_space(24.0);

        ui.group(|ui| {
            ui.set_min_width(500.0);
            ui.vertical(|ui| {
                ui.spacing();
                ui.label(egui::RichText::new("Download history:").strong().size(16.0));
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .max_height(400.0)
                    .show(ui, |ui| {
                        for log_entry in &self.download_logs {
                            ui.label(log_entry);
                        }
                        if self.download_logs.is_empty() {
                            ui.label("No downloads yet.");
                        }
                    });
                ui.spacing();
            });
        });
    }

    fn render_mods_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Mods (Modrinth)").strong().size(36.0).color(ACCENT));
        ui.add_space(24.0);

        ui.group(|ui| {
            ui.set_min_width(500.0);
            ui.vertical(|ui| {
                ui.spacing();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Search:").strong().size(16.0));
                    ui.add_space(8.0);
                    let search_edit = egui::TextEdit::singleline(&mut self.mod_search_query)
                        .hint_text("Search mods on Modrinth...");
                    let response = ui.add(search_edit);
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        // Fire-and-forget mod search (results logged to console)
                        let query = self.mod_search_query.clone();
                        let runtime = Arc::clone(&self.runtime);
                        let _handle = runtime.spawn(async move {
                            let downloader = match rusty_launcher::download::Downloader::new() {
                                Ok(d) => d,
                                Err(e) => {
                                    eprintln!("Downloader error: {e}");
                                    return;
                                }
                            };
                            match search_mods(&downloader, &query, 10).await {
                                Ok(mods) => {
                                    eprintln!("Found {} mods", mods.len());
                                    for m in &mods {
                                        eprintln!("  - {} ({})", m.title, m.slug);
                                    }
                                }
                                Err(e) => {
                                    eprintln!("Mod search error: {e}");
                                }
                            }
                        });
                    }
                    if self.searching_mods {
                        ui.add(egui::Spinner::new().size(16.0));
                    }
                });
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .max_height(350.0)
                    .show(ui, |ui| {
                        if self.mod_results.is_empty() {
                            ui.label("No mods found. Search for mods above.");
                        } else {
                            for mod_hit in &self.mod_results {
                                let title = mod_hit.title.clone();
                                ui.group(|ui| {
                                    ui.set_min_width(450.0);
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(&mod_hit.title)
                                                    .strong()
                                                    .size(16.0),
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if mod_hit.downloads > 0 {
                                                    ui.label(
                                                        egui::RichText::new(format!("{} downloads", mod_hit.downloads))
                                                            .small()
                                                            .color(TEXT_MUTED),
                                                    );
                                                }
                                            });
                                        });
                                        if let Some(desc) = &mod_hit.description {
                                            ui.label(
                                                egui::RichText::new(desc)
                                                    .small()
                                                    .color(TEXT_MUTED),
                                            );
                                        }
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            let loaders: String = mod_hit.loaders.iter()
                                                .cloned()
                                                .collect::<Vec<_>>()
                                                .join(", ");
                                            ui.label(
                                                egui::RichText::new(format!("Loaders: {}", loaders))
                                                    .small()
                                                    .color(egui::Color32::from_gray(150)),
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let install_btn = egui::Button::new("Install");
                                                if ui.add(install_btn).clicked() {
                                                    eprintln!("Installing mod: {title}");
                                                }
                                            });
                                        });
                                    });
                                });
                                ui.add_space(8.0);
                            }
                        }
                    });
                ui.spacing();
            });
        });
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Settings").strong().size(36.0).color(ACCENT));
        ui.add_space(24.0);

        ui.group(|ui| {
            ui.set_min_width(500.0);
            ui.vertical(|ui| {
                ui.spacing();
                ui.collapsing("Game directory", |ui| {
                    ui.label(format!("Path: {}", self.game_dir.display()));
                    ui.horizontal(|ui| {
                        if ui.button("Open folder").clicked() {
                            let _ = open::that(&self.game_dir);
                        }
                        if ui.button("Change").clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                self.game_dir = path;
                            }
                        }
                    });
                });
                ui.add_space(16.0);
                ui.collapsing("Java", |ui| {
                    ui.label(format!("Current: {}", if self.java_path.is_empty() { "Not set (using java)" } else { &self.java_path }));
                    ui.horizontal(|ui| {
                        if ui.button("Auto-detect").clicked() {
                            self.java_path = detect_java().unwrap_or_default();
                            self.java_status = if self.java_path.is_empty() {
                                "Java not found".to_string()
                            } else {
                                format!("Java: {}", self.java_path)
                            };
                        }
                        if ui.button("Download Java 17").clicked() {
                            self.log("Java download feature coming soon".to_string());
                        }
                    });
                });
                ui.add_space(16.0);
                ui.collapsing("Appearance", |ui| {
                    ui.label("Theme: Dark (Dawn style)");
                    ui.checkbox(&mut self.show_only_installed, "Show only installed versions");
                });
                ui.spacing();
            });
        });
    }

    fn render_console_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Console / Logs").strong().size(36.0).color(ACCENT));
        ui.add_space(24.0);

        ui.group(|ui| {
            ui.set_min_width(500.0);
            ui.vertical(|ui| {
                ui.spacing();
                egui::ScrollArea::vertical()
                    .max_height(400.0)
                    .show(ui, |ui| {
                        for log_entry in &self.logs {
                            let color = if log_entry.contains("Error") || log_entry.contains("error") {
                                egui::Color32::from_rgb(255, 80, 80)
                            } else if log_entry.contains("Launch") || log_entry.contains("launch") {
                                egui::Color32::from_rgb(0, 170, 255)
                            } else {
                                egui::Color32::from_gray(200)
                            };
                            ui.colored_label(color, log_entry);
                        }
                    });
                ui.add_space(12.0);
                if ui.button("Clear logs").clicked() {
                    self.logs.clear();
                }
                ui.spacing();
            });
        });
    }
}

fn detect_java() -> Option<String> {
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        let java_exe = PathBuf::from(&java_home).join("bin").join("java.exe");
        if java_exe.is_file() {
            return Some(java_exe.display().to_string());
        }
        let java_exe = PathBuf::from(&java_home).join("bin").join("java");
        if java_exe.is_file() {
            return Some(java_exe.display().to_string());
        }
    }

    if cfg!(windows) {
        let common_paths = [
            "C:\\Program Files\\Java\\jdk-17\\bin\\java.exe",
            "C:\\Program Files\\Java\\jdk-21\\bin\\java.exe",
            "C:\\Program Files\\Java\\jre-17\\bin\\java.exe",
            "C:\\Program Files\\Java\\jre-21\\bin\\java.exe",
            "C:\\Program Files (x86)\\Java\\jdk-17\\bin\\java.exe",
            "C:\\Program Files (x86)\\Java\\jre-17\\bin\\java.exe",
        ];
        for path in &common_paths {
            if Path::new(path).is_file() {
                return Some(path.to_string());
            }
        }
    }

    if std::process::Command::new("java").arg("-version").output().is_ok() {
        return Some("java".to_string());
    }

    None
}
