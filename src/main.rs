use eframe::egui;
use rusty_launcher::{
    config::Config,
    launcher::{Loader, ProgressReporter},
    mojang::{build_command, ensure_installed, fetch_manifest, load_client_json, LaunchOptions, ManifestVersion},
    util::{offline_uuid, validate_username},
    Result,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::runtime::Runtime;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([900.0, 600.0])
            .with_icon(load_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Rusty Launcher",
        options,
        Box::new(|_cc| Ok(Box::new(LauncherApp::new()))),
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



struct LauncherApp {
    config: Config,
    game_dir: PathBuf,
    progress: Arc<Mutex<ProgressReporter>>,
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
    show_only_installed: bool,
    runtime: Arc<Runtime>,
    task: Option<tokio::task::JoinHandle<Result<()>>>,
    versions_task: Option<tokio::task::JoinHandle<Result<Vec<ManifestVersion>>>>,
}

impl LauncherApp {
    fn new() -> Self {
        let runtime = Arc::new(Runtime::new().expect("Cannot create Tokio runtime"));
        let config_path = PathBuf::from("config.json");
        let config = Config::load(&config_path);
        let game_dir = PathBuf::from("minecraft_data");

        let loader = match config.loader.as_str() {
            "Fabric" => Loader::Fabric,
            "Forge" => Loader::Forge,
            _ => Loader::Vanilla,
        };

        let version_list = vec![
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

        let versions_task = Some(runtime.spawn(async move {
            let downloader = rusty_launcher::download::Downloader::new()?;
            let versions = fetch_manifest(&downloader).await?;
            Ok(versions)
        }));

        Self {
            config: config.clone(),
            game_dir,
            progress: Arc::new(Mutex::new(ProgressReporter::new())),
            logs: Vec::new(),
            status: "Pobieranie listy wersji...".to_string(),
            installing: false,
            version_list,
            selected_version_idx,
            available_versions: Vec::new(),
            fetching_versions: true,
            loader,
            ram_gb: config.ram_gb,
            java_path: "java".to_string(),
            show_only_installed: config.only_installed,
            runtime,
            task: None,
            versions_task,
        }
    }

    fn log(&mut self, msg: String) {
        self.logs.push(msg);
        if self.logs.len() > 500 {
            self.logs.remove(0);
        }
    }

    fn save_config(&self) {
        let _ = self.config.save(&PathBuf::from("config.json"));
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
                            self.status = "Gotowy".to_string();
                            self.log(format!(
                                "Pobrano {} wersji z Mojang API",
                                self.version_list.len()
                            ));
                        }
                        Err(e) => {
                            self.log(format!("BĹ‚Ä…d pobierania wersji: {e}"));
                            self.status = "BĹ‚Ä…d pobierania wersji".to_string();
                        }
                    },
                    Err(e) => {
                        self.log(format!("BĹ‚Ä…d wÄ…tku wersji: {e}"));
                        self.status = "BĹ‚Ä…d pobierania wersji".to_string();
                    }
                }
                self.fetching_versions = false;
            } else {
                self.versions_task = Some(task);
            }
        }
}
}

impl LauncherApp {
    fn start_install_and_launch(&mut self) {
        if self.installing {
            return;
        }
        if let Err(e) = validate_username(&self.config.username) {
            self.log(format!("BĹ‚Ä…d walidacji nicku: {e}"));
            self.status = format!("BĹ‚Ä…d: {e}");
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
        self.status = "Rozpoczynanie instalacji...".to_string();
        self.log(format!(
            "Uruchamianie: wersja={version}, loader={:?}, nick={username}",
            self.loader
        ));

        let task = runtime_inner.spawn(async move {
            let downloader = rusty_launcher::download::Downloader::new()?;
            let rep = ProgressReporter::new();
            rep.status("Pobieranie JSON wersji...");

            let json = load_client_json(&downloader, &game_dir, &version, &rep).await?;

            rep.status("Instalowanie wersji...");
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
                launcher_version: "1.0.0".to_string(),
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
                let _rep2 = rep.clone();
                let rt = Arc::clone(&rt_for_async);
                rt.spawn(async move {
                    use tokio::io::AsyncBufReadExt;
                    let reader = tokio::io::BufReader::new(stdout);
                    let mut lines = reader.lines();
                    while let Ok(Some(_line)) = lines.next_line().await {
                    }
                });
            }

            let _status = child.wait().await?;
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
                        self.status = "Gra zostaĹ‚a zamkniÄ™ta".to_string();
                        self.log("Gra zakoĹ„czona".to_string());
                    }
                    Ok(Err(e)) => {
                        self.status = format!("BĹ‚Ä…d: {e}");
                        self.log(format!("BĹ‚Ä…d: {e}"));
                    }
                    Err(e) => {
                        self.status = format!("BĹ‚Ä…d wÄ…tku: {e}");
                        self.log(format!("BĹ‚Ä…d wÄ…tku: {e}"));
                    }
                }
                self.installing = false;
            } else {
                self.task = Some(task);
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading(egui::RichText::new("Rusty Launcher").size(24.0).strong());
                ui.add_space(8.0);
            });

            ui.separator();

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Nick gracza:").strong());
                ui.text_edit_singleline(&mut self.config.username);
            });
            if self.config.username.is_empty()
                || self.config.username.contains(char::is_whitespace)
            {
                ui.colored_label(egui::Color32::RED, "NieprawidĹ‚owy nick (bez spacji)");
            }

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Loader:").strong());
                egui::ComboBox::from_id_salt("loader_select")
                    .selected_text(format!("{:?}", self.loader))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.loader, Loader::Vanilla, "Vanilla");
                        ui.selectable_value(&mut self.loader, Loader::Fabric, "Fabric");
                        ui.selectable_value(&mut self.loader, Loader::Forge, "Forge");
                    });
                ui.add_space(16.0);
                ui.label(egui::RichText::new("Wersja:").strong());
                if self.fetching_versions {
                    ui.label("Pobieranie...");
                } else {
                    egui::ComboBox::from_id_salt("version_select")
                        .selected_text(&self.version_list[self.selected_version_idx])
                        .show_ui(ui, |ui| {
                            for (i, v) in self.version_list.iter().enumerate() {
                                ui.selectable_value(&mut self.selected_version_idx, i, v);
                            }
                        });
                }
            });

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("RAM (GB):").strong());
                ui.add(egui::Slider::new(&mut self.ram_gb, 1..=12));
                ui.add_space(16.0);
                ui.label(egui::RichText::new("Java:").strong());
                ui.text_edit_singleline(&mut self.java_path);
            });

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut self.show_only_installed,
                    "Tylko zainstalowane lokalnie",
                );
            });

            ui.add_space(12.0);

            ui.horizontal(|ui| {
                let btn_label = if self.installing {
                    "Instalowanie..."
                } else {
                    "Graj"
                };
                if ui.add_enabled(!self.installing, egui::Button::new(btn_label)).clicked() {
                    self.start_install_and_launch();
                }
                ui.add_space(8.0);
                if ui.button("OtwĂłrz folder gry").clicked() {
                    if let Err(e) = open::that(&self.game_dir) {
                        self.log(format!("BĹ‚Ä…d otwierania folderu: {e}"));
                    }
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(&self.status);
            {
                let rep = self.progress.blocking_lock();
                let (current, max) = rep.get_progress();
                if max > 0 {
                    let progress = current as f32 / max as f32;
                    ui.add(
                        egui::ProgressBar::new(progress).text(format!(
                            "{current}/{max}"
                        )),
                    );
                }
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(egui::RichText::new("Logi:").strong());
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for log_entry in &self.logs {
                        ui.label(log_entry);
                    }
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































