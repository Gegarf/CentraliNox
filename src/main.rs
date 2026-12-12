#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText};
use rfd::FileDialog;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use walkdir::WalkDir;
use winreg::enums::*;
use winreg::RegKey;

const REG_PATH: &str = r"SOFTWARE\Nox Medical\Noxturnal";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/Gegarf/CentraliNox/releases/latest";
const REPOSITORY_URL: &str = "https://github.com/Gegarf/CentraliNox";

struct ThemeColors {
    background: Color32,
    panel: Color32,
    header: Color32,
    accent: Color32,
    highlight: Color32,
    muted: Color32,
    danger: Color32,
    control: Color32,
    text: Color32,
    row: Color32,
    error: Color32,
}

impl ThemeColors {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                background: Color32::from_rgb(14, 25, 35),
                panel: Color32::from_rgb(27, 45, 59),
                header: Color32::from_rgb(24, 40, 53),
                accent: Color32::from_rgb(112, 175, 216),
                highlight: Color32::from_rgb(255, 205, 91),
                muted: Color32::from_rgb(157, 180, 195),
                danger: Color32::from_rgb(220, 76, 80),
                control: Color32::from_rgb(44, 69, 91),
                text: Color32::from_rgb(226, 237, 244),
                row: Color32::from_rgb(34, 53, 68),
                error: Color32::from_rgb(252, 165, 165),
            }
        } else {
            Self {
                background: Color32::from_rgb(248, 248, 248),
                panel: Color32::WHITE,
                header: Color32::from_rgb(234, 244, 249),
                accent: Color32::from_rgb(112, 175, 216),
                highlight: Color32::from_rgb(39, 111, 148),
                muted: Color32::from_rgb(91, 107, 120),
                danger: Color32::from_rgb(190, 48, 54),
                control: Color32::from_rgb(226, 239, 246),
                text: Color32::from_rgb(31, 45, 57),
                row: Color32::from_rgb(246, 249, 251),
                error: Color32::from_rgb(176, 38, 44),
            }
        }
    }

    fn apply(&self, ctx: &egui::Context, dark: bool) {
        let mut style = (*ctx.style()).clone();
        style.visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        style.visuals.window_fill = self.background;
        style.visuals.panel_fill = self.background;
        style.visuals.override_text_color = Some(self.text);
        style.visuals.hyperlink_color = self.accent;
        style.visuals.warn_fg_color = self.highlight;
        style.visuals.error_fg_color = self.error;
        style.visuals.widgets.noninteractive.bg_fill = self.panel;
        style.visuals.widgets.noninteractive.fg_stroke.color = self.text;
        style.visuals.widgets.inactive.bg_fill = self.row;
        style.visuals.widgets.inactive.fg_stroke.color = self.text;
        style.visuals.widgets.hovered.bg_fill = self.control;
        style.visuals.widgets.hovered.fg_stroke.color = self.text;
        style.visuals.widgets.active.bg_fill = self.accent;
        style.visuals.widgets.active.fg_stroke.color = self.text;
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);
        style.visuals.selection.bg_fill = if dark {
            Color32::from_rgb(53, 100, 129)
        } else {
            Color32::from_rgb(188, 222, 239)
        };
        ctx.set_style(style);
    }
}

#[derive(PartialEq, Clone, Copy)]
enum SuffixOption { ComputerName, UserName }

struct NoxturnalApp {
    all_users_location: String,
    user_location: String,
    migrate_default_dest: String,
    migrate_user_dest: String,
    suffix_opt: SuffixOption,
    copy_files_enabled: bool,
    dark_mode: bool,
    status_msg: String,
    is_error: bool,
    is_admin: bool,
    about_open: bool,
    version_check: Option<Receiver<Result<String, String>>>,
    latest_version: Option<String>,
    version_check_error: Option<String>,
}

impl Default for NoxturnalApp {
    fn default() -> Self {
        let mut app = Self {
            all_users_location: r"%PROGRAMDATA%\Nox Medical\Noxturnal".into(),
            user_location: r"%LOCALAPPDATA%\Nox Medical\Noxturnal".into(),
            migrate_default_dest: String::new(),
            migrate_user_dest: String::new(),
            suffix_opt: SuffixOption::ComputerName,
            copy_files_enabled: true,
            dark_mode: true,
            status_msg: "Vérification des privilèges...".into(),
            is_error: false,
            is_admin: false,
            about_open: false,
            version_check: None,
            latest_version: None,
            version_check_error: None,
        };
        app.check_admin();
        app.load_registry();
        app
    }
}

impl NoxturnalApp {
    fn check_latest_version(&mut self) {
        let (sender, receiver) = mpsc::channel();
        self.version_check = Some(receiver);
        self.latest_version = None;
        self.version_check_error = None;

        std::thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(std::time::Duration::from_secs(5))
                .timeout_read(std::time::Duration::from_secs(10))
                .build();
            let result = agent
                .get(LATEST_RELEASE_URL)
                .set("User-Agent", "CentraliNox")
                .call()
                .map_err(|error| error.to_string())
                .and_then(|response| {
                    response
                        .into_json::<serde_json::Value>()
                        .map_err(|error| error.to_string())
                })
                .and_then(|release| {
                    release
                        .get("tag_name")
                        .and_then(serde_json::Value::as_str)
                        .map(|tag| tag.trim_start_matches('v').to_owned())
                        .ok_or_else(|| {
                            "La réponse GitHub ne contient pas de numéro de version.".to_owned()
                        })
                });
            let _ = sender.send(result);
        });
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_msg = msg.into();
        self.is_error = is_error;
    }

    fn check_admin(&mut self) {
        self.is_admin = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(REG_PATH).is_ok();
        if self.is_admin {
            self.set_status("Droits administrateur validés.", false);
        } else {
            self.set_status("Attention : Droits administrateur requis pour modifier le registre.", true);
        }
    }

    fn expand_env(path: &str) -> String {
        std::env::vars().fold(path.to_string(), |res, (k, v)| {
            res.replace(&format!("%{}%", k), &v).replace(&format!("%{}%", k.to_uppercase()), &v)
        })
    }

    fn load_registry(&mut self) {
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(REG_PATH, KEY_READ) {
            self.all_users_location = key.get_value("AllUsersLocation").unwrap_or(self.all_users_location.clone());
            self.user_location = key.get_value("UserLocation").unwrap_or(self.user_location.clone());
        }
    }

    fn save_registry(&mut self) -> bool {
        let res = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(REG_PATH).and_then(|(k, _)| {
            k.set_value("UseAllUsersSettingsOnly", &1u32)?;
            k.set_value("UserCanModifyLocations", &0u32)?;
            k.set_value("AllUsersLocation", &self.all_users_location)?;
            k.set_value("UserLocation", &self.user_location)?;
            k.set_value("RecordingLibraryLocation", &self.user_location)?;
            Ok(())
        }).is_ok();

        if res { self.set_status("Registre mis à jour avec succès !", false); }
        else { self.set_status("Erreur lors de l'écriture dans le registre.", true); }
        res
    }

    fn apply_default_migration(&mut self) {
        if self.migrate_default_dest.trim().is_empty() {
            self.set_status("Veuillez sélectionner une destination.", true);
            return;
        }

        let mut file_count = 0;
        if self.copy_files_enabled {
            let expanded_src = Self::expand_env(&self.all_users_location);
            let src = Path::new(&expanded_src);
            let dst = Path::new(&self.migrate_default_dest);
            let allowed = ["ExternalHelp", "Reports-fr", "Noxturnal.fr.ndb"];

            if src.exists() {
                for entry in WalkDir::new(src).min_depth(1).max_depth(1).into_iter().filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if allowed.iter().any(|&a| a.eq_ignore_ascii_case(name)) {
                            let target = dst.join(name);
                            for sub in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
                                if let Ok(rel) = sub.path().strip_prefix(path) {
                                    let t_sub = target.join(rel);
                                    if sub.file_type().is_dir() { let _ = fs::create_dir_all(&t_sub); }
                                    else if sub.file_type().is_file() {
                                        if let Some(p) = t_sub.parent() { let _ = fs::create_dir_all(p); }
                                        if !t_sub.exists() && fs::copy(sub.path(), &t_sub).is_ok() { file_count += 1; }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        self.all_users_location = self.migrate_default_dest.clone();
        if self.save_registry() {
            self.set_status(format!("Migration effectuée ({} fichiers) & Registre mis à jour !", file_count), false);
        }
    }

    fn apply_user_migration(&mut self) {
        if self.migrate_user_dest.trim().is_empty() {
            self.set_status("Veuillez sélectionner une destination utilisateur.", true);
            return;
        }
        let clean = self.migrate_user_dest.trim_end_matches(['\\', '/']);
        self.user_location = match self.suffix_opt {
            SuffixOption::ComputerName => format!(r"{}\%COMPUTERNAME%", clean),
            SuffixOption::UserName => format!(r"{}\%USERNAME%", clean),
        };
        if self.save_registry() {
            self.set_status("Paramètres utilisateur mis à jour dans le registre.", false);
        }
    }

    fn export_registry(&mut self) {
        if let Some(file) = FileDialog::new().add_filter("Registre Windows", &["reg"]).save_file() {
            let content = format!(
                r#"Windows Registry Editor Version 5.00

[HKEY_LOCAL_MACHINE\{}]
"UseAllUsersSettingsOnly"=dword:00000001
"UserCanModifyLocations"=dword:00000000
"AllUsersLocation"="{}"
"UserLocation"="{}"
"RecordingLibraryLocation"="{}"
"#,
                REG_PATH,
                self.all_users_location.replace('\\', "\\\\"),
                self.user_location.replace('\\', "\\\\"),
                self.user_location.replace('\\', "\\\\")
            );
            if File::create(&file).and_then(|mut f| f.write_all(content.as_bytes())).is_ok() {
                self.set_status("Clés de registre exportées avec succès !", false);
            } else {
                self.set_status("Erreur lors de l'écriture du fichier .reg.", true);
            }
        }
    }

    fn reset_defaults(&mut self) {
        self.all_users_location = r"%PROGRAMDATA%\Nox Medical\Noxturnal".into();
        self.user_location = r"%LOCALAPPDATA%\Nox Medical\Noxturnal".into();
        if self.save_registry() { self.set_status("Paramètres réinitialisés par défaut.", false); }
    }
}

impl eframe::App for NoxturnalApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let colors = ThemeColors::new(self.dark_mode);
        colors.apply(ctx, self.dark_mode);

        if let Some(receiver) = &self.version_check {
            if let Ok(result) = receiver.try_recv() {
                match result {
                    Ok(version) => self.latest_version = Some(version),
                    Err(error) => self.version_check_error = Some(error),
                }
                self.version_check = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }

        // Barre de statut inférieure
        egui::TopBottomPanel::bottom("status_bar")
            .frame(egui::Frame::new().fill(colors.panel))
            .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let color = if self.is_error { colors.danger } else { colors.accent };
                ui.colored_label(color, "●");
                ui.label(&self.status_msg);
            });
            ui.add_space(4.0);
        });

        // Contenu Principal
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.background)
                    .inner_margin(egui::Margin {
                        left: 20,
                        right: 20,
                        top: 20,
                        bottom: 80,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(colors.header)
                    .corner_radius(egui::CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(
                                    RichText::new("CentraliNox")
                                        .size(16.0)
                                        .strong()
                                        .color(colors.highlight),
                                );
                                ui.label(
                                    RichText::new(
                                        "vous aide à centraliser les paramètres par défaut et utilisateurs de Noxturnal",
                                    )
                                    .color(colors.muted),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let (about_rect, about_response) = ui.allocate_exact_size(
                                        egui::vec2(38.0, 38.0),
                                        egui::Sense::click(),
                                    );
                                    let about_fill = if about_response.is_pointer_button_down_on() {
                                        colors.accent
                                    } else if about_response.hovered() {
                                        colors.control
                                    } else {
                                        colors.row
                                    };
                                    ui.painter().rect_filled(
                                        about_rect,
                                        egui::CornerRadius::same(8),
                                        about_fill,
                                    );
                                    paint_info_icon(ui.painter(), about_rect, colors.text);
                                    let about_response = about_response.on_hover_text("À propos");
                                    if about_response.clicked() {
                                        self.about_open = true;
                                    }

                                    let (icon, tooltip) = if self.dark_mode {
                                        (true, "Passer en mode clair")
                                    } else {
                                        (false, "Passer en mode sombre")
                                    };
                                    let response = ui
                                        .add(
                                            egui::Button::new("")
                                                .fill(colors.control)
                                                .min_size(egui::vec2(38.0, 38.0)),
                                        )
                                        .on_hover_text(tooltip);
                                    paint_theme_icon(
                                        ui.painter(),
                                        response.rect,
                                        icon,
                                        if icon { colors.highlight } else { colors.accent },
                                        colors.control,
                                    );
                                    if response.clicked() {
                                        self.dark_mode = !self.dark_mode;
                                    }

                                    // Bouton Réinitialiser le registre conditionné aux droits admin
                                    ui.add_enabled_ui(self.is_admin, |ui| {
                                        let (rect, response) = ui.allocate_exact_size(
                                            egui::vec2(228.0, 38.0),
                                            egui::Sense::click(),
                                        );
                                        let fill = if response.is_pointer_button_down_on() {
                                            colors.accent
                                        } else if response.hovered() {
                                            colors.control
                                        } else {
                                            colors.row
                                        };
                                        ui.painter().rect_filled(
                                            rect,
                                            egui::CornerRadius::same(8),
                                            fill,
                                        );
                                        paint_gear_icon(
                                            ui.painter(),
                                            egui::Rect::from_center_size(
                                                egui::pos2(rect.left() + 18.0, rect.center().y),
                                                egui::vec2(24.0, 24.0),
                                            ),
                                            colors.text,
                                            fill,
                                        );
                                        ui.painter().text(
                                            egui::pos2(rect.left() + 34.0, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            "Réinitialiser le registre",
                                            egui::FontId::proportional(14.0),
                                            if response.enabled() {
                                                colors.text
                                            } else {
                                                colors.muted
                                            },
                                        );
                                        if response.clicked() {
                                            self.reset_defaults();
                                        }
                                    });
                                },
                            );
                        });
                    });

                ui.add_space(14.0);
            ui.add_space(6.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(4.0);

                // 1. Vérification
                egui::CollapsingHeader::new("1. Vérification").default_open(true).show(ui, |ui| {
                    ui.add_space(6.0);
                    ui.label("Ce logiciel doit être exécuté avec des droits administrateur locaux.");
                    ui.add_space(4.0);
                    if self.is_admin {
                        ui.colored_label(colors.accent, "[ OK ] Droits administrateur validés.");
                    } else {
                        ui.colored_label(colors.danger, "[ X ] Accès restreint : Relancez l'application en Administrateur.");
                    }
                    ui.add_space(6.0);
                });

                ui.add_space(8.0);

                // 2. Paramètres par défaut
                ui.add_enabled_ui(self.is_admin, |ui| {
                    egui::CollapsingHeader::new("2. Paramètres par défaut").default_open(false).show(ui, |ui| {
                        ui.add_space(6.0);
                        ui.label("Permet de centraliser les paramètres chargés à l'ouverture de Noxturnal, le chemin doit être en UNC et propre à chaque version du logiciel.");
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add_enabled(false, egui::TextEdit::singleline(&mut self.all_users_location).desired_width(320.0));
                            if ui.button("🚀 Migrer vers").clicked() { self.apply_default_migration(); }
                            ui.add(egui::TextEdit::singleline(&mut self.migrate_default_dest).hint_text(r"\\<chemin>\Mes Paramètres\7.4.0").desired_width(320.0));
                            if ui.button("📁 Parcourir").clicked() {
                                if let Some(f) = FileDialog::new().pick_folder() { self.migrate_default_dest = f.to_string_lossy().into(); }
                            }
                        });
                        ui.add_space(6.0);
                        ui.checkbox(&mut self.copy_files_enabled, "Activer la copie physique (ExternalHelp, Reports-fr, Noxturnal.fr.ndb)");
                        ui.add_space(6.0);
                    });
                });

                ui.add_space(8.0);

                // 3. Paramètres utilisateur
                ui.add_enabled_ui(self.is_admin, |ui| {
                    egui::CollapsingHeader::new("3. Paramètres utilisateur").default_open(false).show(ui, |ui| {
                        ui.add_space(6.0);
                        ui.label("Utile pour mutualiser les paramètres sur un PC multi-utilisateurs ou l'inverse.");
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            // Affichage avec les variables d'environnement résolues pour visualisation
                            let mut display_user_loc = Self::expand_env(&self.user_location);
                            ui.add_enabled(false, egui::TextEdit::singleline(&mut display_user_loc).desired_width(320.0));

                            if ui.button("🚀 Migrer vers").clicked() { self.apply_user_migration(); }

                            let hint_raw = match self.suffix_opt {
                                SuffixOption::ComputerName => r"\\<chemin>\Mes Paramètres\Utilisateurs\%computername%",
                                SuffixOption::UserName => r"\\<chemin>\Mes Paramètres\Utilisateurs\%username%",
                            };
                            let hint = Self::expand_env(hint_raw);
                            ui.add(egui::TextEdit::singleline(&mut self.migrate_user_dest).hint_text(hint).desired_width(320.0));

                            if ui.button("📁 Parcourir").clicked() {
                                if let Some(f) = FileDialog::new().pick_folder() { self.migrate_user_dest = f.to_string_lossy().into(); }
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut self.suffix_opt, SuffixOption::ComputerName, "%COMPUTERNAME%");
                            ui.radio_value(&mut self.suffix_opt, SuffixOption::UserName, "%USERNAME%");
                        });
                        ui.add_space(6.0);
                    });
                });

                ui.add_space(8.0);

                // 4. Export registre
                ui.add_enabled_ui(self.is_admin, |ui| {
                    egui::CollapsingHeader::new("4. Export registre").default_open(false).show(ui, |ui| {
                        ui.add_space(6.0);
                        ui.label("Exportez les clés de registre configurées pour les appliquer sur les autres postes du réseau.");
                        ui.add_space(8.0);
                        if ui.button("📤 Exporter le Registre").clicked() { self.export_registry(); }
                        ui.add_space(4.0);
                    });
                });
            });
        });

        if self.about_open {
            let checking = self.version_check.is_some();
            let latest_version = self.latest_version.clone();
            let version_check_error = self.version_check_error.clone();
            let mut request_version_check = false;
            egui::Window::new("À propos de CentraliNox")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .open(&mut self.about_open)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("CentraliNox")
                            .size(18.0)
                            .strong()
                            .color(colors.highlight),
                    );
                    ui.label("Centralisation des paramètres Noxturnal");
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label(format!("Version : {APP_VERSION}"));
                        if ui
                            .add_enabled(
                                !checking,
                                egui::Button::new(if checking {
                                    "Vérification..."
                                } else {
                                    "Vérifier"
                                }),
                            )
                            .clicked()
                        {
                            request_version_check = true;
                        }
                    });
                    if let Some(version) = &latest_version {
                        let current = semver::Version::parse(APP_VERSION);
                        let latest = semver::Version::parse(version);
                        match (current, latest) {
                            (Ok(current), Ok(latest)) if latest > current => {
                                ui.colored_label(
                                    colors.highlight,
                                    format!("Nouvelle version disponible : {version}"),
                                );
                            }
                            (Ok(_), Ok(_)) => {
                                ui.colored_label(
                                    colors.accent,
                                    "Vous utilisez la dernière version.",
                                );
                            }
                            _ => {
                                ui.colored_label(
                                    colors.muted,
                                    format!("Dernière version publiée : {version}"),
                                );
                            }
                        }
                    }
                    if let Some(error) = &version_check_error {
                        ui.colored_label(
                            colors.danger,
                            format!("Échec de la vérification : {error}"),
                        );
                    }
                    ui.add_space(8.0);
                    ui.hyperlink_to("Dépôt GitHub", REPOSITORY_URL);
                    ui.add_space(4.0);
                });
            if request_version_check {
                self.check_latest_version();
            }
        }
    }
}

fn paint_info_icon(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let center = rect.center();
    painter.circle_stroke(center, 9.0, egui::Stroke::new(1.8_f32, color));
    painter.circle_filled(center + egui::vec2(0.0, -4.0), 1.2, color);
    painter.line_segment(
        [center + egui::vec2(0.0, -1.0), center + egui::vec2(0.0, 5.0)],
        egui::Stroke::new(1.8_f32, color),
    );
}

fn paint_gear_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    color: Color32,
    center_color: Color32,
) {
    let center = rect.center();
    let teeth: Vec<egui::Pos2> = (0..32)
        .map(|index| {
            let angle = std::f32::consts::TAU * index as f32 / 32.0;
            let radius = if index % 4 < 2 { 8.5 } else { 6.5 };
            center + egui::vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(teeth, color, egui::Stroke::NONE));
    painter.circle_filled(center, 3.0, center_color);
}

fn paint_theme_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    show_sun: bool,
    icon_color: Color32,
    cutout_color: Color32,
) {
    let center = rect.center();
    if show_sun {
        painter.circle_filled(center, 5.0, icon_color);
        for ray in 0..8 {
            let angle = std::f32::consts::TAU * ray as f32 / 8.0;
            let direction = egui::vec2(angle.cos(), angle.sin());
            painter.line_segment(
                [center + direction * 8.0, center + direction * 11.0],
                egui::Stroke::new(1.8_f32, icon_color),
            );
        }
    } else {
        painter.circle_filled(center, 7.0, icon_color);
        painter.circle_filled(center + egui::vec2(3.5, -2.5), 6.0, cutout_color);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("CentraliNox"),
        ..Default::default()
    };
    eframe::run_native("CentraliNox", options, Box::new(|_| Ok(Box::new(NoxturnalApp::default()))))
}