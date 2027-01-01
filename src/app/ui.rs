use super::icons::{paint_gear_icon, paint_info_icon, paint_theme_icon};
use super::update::is_error_status;
use super::{APP_VERSION, NoxturnalApp, REPOSITORY_URL, SuffixOption};
use eframe::egui::{self, Color32, RichText};
use rfd::FileDialog;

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

impl eframe::App for NoxturnalApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let colors = ThemeColors::new(self.dark_mode);
        colors.apply(ctx, self.dark_mode);

        self.update.poll();
        if self.update.should_exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.update.download_receiver.is_some()
            && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.update.is_active() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // Barre de statut inférieure
        egui::TopBottomPanel::bottom("status_bar")
            .frame(egui::Frame::new().fill(colors.panel))
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    let color = if self.is_error {
                        colors.danger
                    } else {
                        colors.accent
                    };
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

                                    let options = ui
                                        .add(
                                            egui::Button::new("")
                                                .fill(colors.control)
                                                .min_size(egui::vec2(38.0, 38.0)),
                                        )
                                        .on_hover_text("Options");
                                    paint_gear_icon(
                                        ui.painter(),
                                        options.rect,
                                        colors.text,
                                        colors.control,
                                    );
                                    if options.clicked() {
                                        self.options_open = true;
                                    }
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
                            if ui.button("📁 Parcourir").clicked()
                                && let Some(f) = FileDialog::new().pick_folder()
                            {
                                self.migrate_default_dest = f.to_string_lossy().into();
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

                            if ui.button("📁 Parcourir").clicked()
                                && let Some(f) = FileDialog::new().pick_folder()
                            {
                                self.migrate_user_dest = f.to_string_lossy().into();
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

        if self.options_open {
            let mut open = self.options_open;
            let mut reset_registry = false;
            egui::Window::new("Options")
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(400.0)
                .frame(popup_frame(ctx))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Paramètres du registre")
                            .size(20.0)
                            .strong()
                            .color(colors.highlight),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Restaurez les emplacements Noxturnal par défaut.")
                            .size(12.0)
                            .color(colors.muted),
                    );
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.add_enabled_ui(self.is_admin, |ui| {
                        reset_registry = ui
                            .add(
                                egui::Button::new("Réinitialiser le registre")
                                    .fill(colors.row)
                                    .min_size(egui::vec2(250.0, 38.0)),
                            )
                            .clicked();
                    });
                    if !self.is_admin {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Droits administrateur requis.")
                                .size(12.0)
                                .color(colors.muted),
                        );
                    }
                });
            self.options_open = open;
            if reset_registry {
                self.reset_defaults();
            }
        }

        if self.about_open {
            let checking = self.update.check_receiver.is_some();
            let downloading = self.update.download_receiver.is_some();
            let mut download_clicked = false;
            let mut open = self.about_open;
            egui::Window::new("À propos de CentraliNox")
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .frame(popup_frame(ctx))
                .collapsible(false)
                .resizable(false)
                .default_width(440.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(400.0);
                    ui.vertical_centered(|ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                        paint_info_icon(ui.painter(), icon_rect, colors.highlight);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("CentraliNox")
                                .size(25.0)
                                .strong()
                                .color(colors.highlight),
                        );
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new("Centralisation des paramètres Noxturnal")
                                .size(13.0)
                                .color(colors.muted),
                        );
                        ui.add_space(16.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!("VERSION {APP_VERSION}"))
                                .size(11.0)
                                .strong()
                                .color(colors.highlight),
                        );
                        ui.add_space(14.0);

                        if let Some(update) = &self.update.available {
                            ui.label(format!("La version {} est disponible.", update.version));
                            download_clicked = ui
                                .add_enabled(
                                    !downloading,
                                    egui::Button::new(if downloading {
                                        "Téléchargement…"
                                    } else {
                                        "Installer la mise à jour"
                                    })
                                    .fill(colors.accent)
                                    .min_size(egui::vec2(250.0, 38.0)),
                                )
                                .clicked();
                        } else if checking {
                            ui.add_enabled(
                                false,
                                egui::Button::new("Vérification en cours…")
                                    .min_size(egui::vec2(250.0, 38.0)),
                            );
                        }
                        if let Some(status) = &self.update.status {
                            ui.add_space(8.0);
                            if let Some(message) = status.strip_prefix("✓ ") {
                                let color = colors.accent;
                                let font_id =
                                    ui.style().text_styles[&egui::TextStyle::Body].clone();
                                let text_width = ui.fonts(|fonts| {
                                    fonts
                                        .layout_no_wrap(message.to_owned(), font_id, color)
                                        .size()
                                        .x
                                });
                                let left_padding = ((ui.available_width()
                                    - 16.0
                                    - ui.spacing().item_spacing.x
                                    - text_width)
                                    / 2.0)
                                    .max(0.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(left_padding);
                                    let (icon_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(16.0, 16.0),
                                        egui::Sense::hover(),
                                    );
                                    let stroke = egui::Stroke::new(2.0_f32, color);
                                    ui.painter().line_segment(
                                        [
                                            icon_rect.left_top() + egui::vec2(2.0, 8.0),
                                            icon_rect.left_top() + egui::vec2(6.0, 12.0),
                                        ],
                                        stroke,
                                    );
                                    ui.painter().line_segment(
                                        [
                                            icon_rect.left_top() + egui::vec2(6.0, 12.0),
                                            icon_rect.left_top() + egui::vec2(14.0, 3.0),
                                        ],
                                        stroke,
                                    );
                                    ui.label(RichText::new(message).color(color));
                                });
                            } else {
                                let status_color = if is_error_status(status) {
                                    colors.danger
                                } else {
                                    colors.muted
                                };
                                ui.label(RichText::new(status).color(status_color));
                            }
                        }
                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.hyperlink_to("Découvrir le projet sur GitHub", REPOSITORY_URL);
                    });
                });
            self.about_open = open;
            if download_clicked {
                self.update.download_update();
            }
        }
    }
}

fn popup_frame(ctx: &egui::Context) -> egui::Frame {
    let visuals = ctx.style().visuals.clone();
    egui::Frame::new()
        .fill(visuals.window_fill)
        .stroke(visuals.window_stroke)
        .corner_radius(visuals.window_corner_radius)
        .inner_margin(egui::Margin::same(16))
        .shadow(visuals.window_shadow)
}
