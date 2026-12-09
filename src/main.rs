#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use rfd::FileDialog;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use walkdir::WalkDir;
use winreg::enums::*;
use winreg::RegKey;

const REG_PATH: &str = r"SOFTWARE\Nox Medical\Noxturnal";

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
            dark_mode: false,
            status_msg: "Vérification des privilèges...".into(),
            is_error: false,
            is_admin: false,
        };
        app.check_admin();
        app.load_registry();
        app
    }
}

impl NoxturnalApp {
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
        ctx.set_visuals(if self.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() });

        // Barre supérieure
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    if ui.button(if self.dark_mode { "🔆" } else { "🌙" }).clicked() { self.dark_mode = !self.dark_mode; }
                    
                    // Bouton Réinitialiser le registre conditionné aux droits admin
                    ui.add_enabled_ui(self.is_admin, |ui| {
                        if ui.button("🔄 Réinitialiser le registre").clicked() {
                            self.reset_defaults();
                        }
                    });
                });
            });
            ui.add_space(6.0);
        });

        // Barre de statut inférieure
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let color = if self.is_error { egui::Color32::from_rgb(235, 87, 87) } else { egui::Color32::from_rgb(46, 204, 113) };
                ui.colored_label(color, "●");
                ui.label(&self.status_msg);
            });
            ui.add_space(4.0);
        });

        // Contenu Principal
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(6.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(4.0);

                // 1. Vérification
                egui::CollapsingHeader::new("1. Vérification").default_open(true).show(ui, |ui| {
                    ui.add_space(6.0);
                    ui.label("Ce logiciel doit être exécuté avec des droits administrateur locaux.");
                    ui.add_space(4.0);
                    if self.is_admin {
                        ui.colored_label(egui::Color32::from_rgb(46, 204, 113), "[ OK ] Droits administrateur validés.");
                    } else {
                        ui.colored_label(egui::Color32::from_rgb(235, 87, 87), "[ X ] Accès restreint : Relancez l'application en Administrateur.");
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
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 600.0]).with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("Paramètres Noxturnal Centralisés", options, Box::new(|_| Ok(Box::new(NoxturnalApp::default()))))
}