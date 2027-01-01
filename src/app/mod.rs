pub(crate) mod icons;
pub(crate) mod ui;
pub(crate) mod update;

use self::update::UpdateState;
use crate::files;
use crate::registry::{self, Settings};
use std::path::Path;

pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const REPOSITORY_URL: &str = "https://github.com/Gegarf/CentraliNox";

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum SuffixOption {
    ComputerName,
    UserName,
}

pub(crate) struct NoxturnalApp {
    pub(crate) all_users_location: String,
    pub(crate) user_location: String,
    pub(crate) migrate_default_dest: String,
    pub(crate) migrate_user_dest: String,
    pub(crate) suffix_opt: SuffixOption,
    pub(crate) copy_files_enabled: bool,
    pub(crate) dark_mode: bool,
    pub(crate) status_msg: String,
    pub(crate) is_error: bool,
    pub(crate) is_admin: bool,
    pub(crate) options_open: bool,
    pub(crate) about_open: bool,
    pub(crate) update: UpdateState,
}

impl Default for NoxturnalApp {
    fn default() -> Self {
        let settings = registry::load();
        let mut app = Self {
            all_users_location: settings.all_users_location,
            user_location: settings.user_location,
            migrate_default_dest: String::new(),
            migrate_user_dest: String::new(),
            suffix_opt: SuffixOption::ComputerName,
            copy_files_enabled: true,
            dark_mode: true,
            status_msg: "Vérification des privilèges...".into(),
            is_error: false,
            is_admin: false,
            options_open: false,
            about_open: false,
            update: UpdateState::default(),
        };
        app.check_admin();
        app
    }
}

impl NoxturnalApp {
    pub(crate) fn check_for_updates(&mut self) {
        self.update.check_for_updates();
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_msg = msg.into();
        self.is_error = is_error;
    }

    fn check_admin(&mut self) {
        self.is_admin = registry::has_admin_rights();
        if self.is_admin {
            self.set_status("Droits administrateur validés.", false);
        } else {
            self.set_status(
                "Attention : Droits administrateur requis pour modifier le registre.",
                true,
            );
        }
    }

    fn expand_env(path: &str) -> String {
        registry::expand_env(path)
    }

    fn settings(&self) -> Settings {
        Settings {
            all_users_location: self.all_users_location.clone(),
            user_location: self.user_location.clone(),
        }
    }

    fn save_settings(&mut self, settings: Settings) -> bool {
        match registry::save(&settings) {
            Ok(()) => {
                self.all_users_location = settings.all_users_location;
                self.user_location = settings.user_location;
                self.set_status("Registre mis à jour avec succès !", false);
                true
            }
            Err(error) => {
                self.set_status(
                    format!("Erreur lors de l’écriture dans le registre : {error}"),
                    true,
                );
                false
            }
        }
    }

    fn apply_default_migration(&mut self) {
        let destination = self.migrate_default_dest.trim().to_owned();
        if destination.is_empty() {
            self.set_status("Veuillez sélectionner une destination.", true);
            return;
        }

        let mut file_count = 0;
        if self.copy_files_enabled {
            let expanded_src = Self::expand_env(&self.all_users_location);
            match files::copy_default_files(Path::new(&expanded_src), Path::new(&destination)) {
                Ok(count) => file_count = count,
                Err(error) => {
                    self.set_status(
                        format!("Erreur lors de la copie des fichiers : {error}"),
                        true,
                    );
                    return;
                }
            }
        }

        let mut settings = self.settings();
        settings.all_users_location = destination;
        if self.save_settings(settings) {
            self.set_status(
                format!("Migration effectuée ({file_count} fichiers) & Registre mis à jour !"),
                false,
            );
        }
    }

    fn apply_user_migration(&mut self) {
        let clean = self.migrate_user_dest.trim().trim_end_matches(['\\', '/']);
        if clean.is_empty() {
            self.set_status("Veuillez sélectionner une destination utilisateur.", true);
            return;
        }
        let user_location = match self.suffix_opt {
            SuffixOption::ComputerName => format!(r"{}\%COMPUTERNAME%", clean),
            SuffixOption::UserName => format!(r"{}\%USERNAME%", clean),
        };
        let mut settings = self.settings();
        settings.user_location = user_location;
        if self.save_settings(settings) {
            self.set_status("Paramètres utilisateur mis à jour dans le registre.", false);
        }
    }

    fn export_registry(&mut self) {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("Registre Windows", &["reg"])
            .save_file()
        {
            match registry::write_export(&file, &self.settings()) {
                Ok(()) => self.set_status("Clés de registre exportées avec succès !", false),
                Err(error) => self.set_status(
                    format!("Erreur lors de l’écriture du fichier .reg : {error}"),
                    true,
                ),
            }
        }
    }

    fn reset_defaults(&mut self) {
        if self.save_settings(Settings::default()) {
            self.set_status("Paramètres réinitialisés par défaut.", false);
        }
    }
}
