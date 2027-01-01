//! Halaman Umum dan Info: modul & paket, pembaruan, data, catatan versi, kontak.
use super::*;
use crate::download::{Install, PackState, PACKS};
use std::path::PathBuf;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Bagian teratas catatan pembaruan (versi yang sedang dipasang).
fn latest_notes(language: &str) -> &'static str {
    let all = if language == "id" {
        include_str!("../../../CHANGELOG.id.md")
    } else {
        include_str!("../../../CHANGELOG.md")
    };
    let Some(start) = all.find("\n## ") else {
        return all;
    };
    let section = &all[start + 1..];
    let end = section[3..].find("\n## ").map_or(section.len(), |i| i + 3);
    section[..end].trim_end()
}

/// Dialog simpan/buka file di Windows, kotak path di sistem lain.
fn choose_file(ui: &mut Ui, label: &str, tip: &str, save: bool) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if !button(ui, label, tip) {
            return None;
        }
        let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        if save {
            dialog.set_file_name("henosis-settings.json").save_file()
        } else {
            dialog.pick_file()
        }
    }
    #[cfg(not(windows))]
    {
        let mut chosen = None;
        ui.menu_button(label, |ui| {
            let key = egui::Id::unique(("data-path", save));
            let mut text: String = ui.data_mut(|d| d.get_temp(key).unwrap_or_default());
            ui.add(TextEdit::singleline(&mut text).desired_width(220.0))
                .on_hover_text(tip);
            ui.data_mut(|d| d.insert_temp(key, text.clone()));
            if button(ui, "OK", tip) {
                chosen = Some(PathBuf::from(text.trim()));
                ui.close();
            }
        })
        .response
        .on_hover_text(tip);
        chosen
    }
}

impl App {
    pub(super) fn general_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("language"), |ui| {
            let codes: Vec<String> = self.i18n.codes().cloned().collect();
            let tip = self.tr("tip_language");
            setting(ui, "Language / Bahasa", &tip, |ui| {
                egui::ComboBox::from_id_salt("language")
                    .selected_text(self.i18n.name(&self.cfg.language).to_string())
                    .show_ui(ui, |ui| {
                        for code in &codes {
                            let name = self.i18n.name(code);
                            ui.selectable_value(&mut self.cfg.language, code.clone(), name)
                                .on_hover_text(name);
                        }
                    })
                    .response
                    .on_hover_text(&tip);
                reset(ui, &mut self.cfg.language, &defaults().language);
            });
        });
        card(ui, &self.tr("modules"), |ui| {
            let (label, tip) = (self.tr("livechat_module"), self.tr("tip_livechat_module"));
            switch(
                ui,
                &mut self.cfg.livechat_enabled,
                defaults().livechat_enabled,
                &label,
                &tip,
            );
            ui.separator();
            self.packs(ui);
        });
        card(ui, &self.tr("system"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [notify, log] = ["notify_connections", "activity_log"].map(l);
            switch(
                ui,
                &mut self.cfg.notify_connections,
                defaults().notify_connections,
                &notify.0,
                &notify.1,
            );
            switch(
                ui,
                &mut self.cfg.activity_log,
                defaults().activity_log,
                &log.0,
                &log.1,
            );
            let (label, tip) = (self.tr("block_check"), self.tr("tip_block_check"));
            switch(
                ui,
                &mut self.cfg.block_check,
                defaults().block_check,
                &label,
                &tip,
            );
        });
        card(ui, &self.tr("app_animation"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [anim, speed] = ["app_animation", "animation_speed"].map(l);
            let n = &mut self.cfg.animation;
            switch(ui, &mut n.app, defaults().animation.app, &anim.0, &anim.1);
            if n.app {
                sub(ui, |ui| {
                    slider(
                        ui,
                        &speed.0,
                        &speed.1,
                        &mut n.app_speed,
                        defaults().animation.app_speed,
                        0.5..=4.0,
                    );
                });
            }
        });
    }

    fn mail_buttons(&self, ui: &mut Ui, to: &str, body: &str) {
        ui.horizontal_wrapped(|ui| {
            if primary_button(ui, self.t("send_gmail"), to) {
                let _ = open::that_detached(mail_link(true, to, body));
            }
            if button(ui, self.t("send_mail_app"), to) {
                let _ = open::that_detached(mail_link(false, to, body));
            }
            copy_button(ui, false, self.t("copy_email"), to, to);
        });
        hint(ui, to);
    }

    pub(super) fn info_settings(&mut self, ui: &mut Ui) {
        card(
            ui,
            &format!("Henosis v{} (pre-alpha)", env!("CARGO_PKG_VERSION")),
            |ui| {
                ui.label(self.tr("about"));
                ui.hyperlink(env!("CARGO_PKG_REPOSITORY"))
                    .on_hover_text(env!("CARGO_PKG_REPOSITORY"));
                hint(
                    ui,
                    "MIT License. Font Montserrat & Inter: SIL Open Font License. Plus Jakarta Sans: SIL OFL. Emoji: Noto Color Emoji (SIL OFL).",
                );
                hint(ui, self.t("trademarks"));
                hint(ui, self.t("icon_credit"));
                for (name, url) in [
                    (
                        "Sword: Magnific",
                        "https://www.flaticon.com/free-icons/sword",
                    ),
                    (
                        "Star: Ilham Fitrotul Hayat",
                        "https://www.flaticon.com/free-icons/star",
                    ),
                    (
                        "Heart: Magnific",
                        "https://www.flaticon.com/free-icons/heart",
                    ),
                    (
                        "Check mark: Iamkikirizky",
                        "https://www.flaticon.com/free-icons/check-mark",
                    ),
                ] {
                    ui.hyperlink_to(format!("{name} (Flaticon)"), url)
                        .on_hover_text(url);
                }
                if button(ui, self.t("open_folder"), self.t("tip_open_folder")) {
                    let dir = config::data_dir();
                    for sub in ["logos", "lang", "fonts"] {
                        let _ = std::fs::create_dir_all(dir.join(sub));
                    }
                    let _ = open::that_detached(dir);
                }
            },
        );
        card(ui, &self.tr("report_bug"), |ui| {
            hint(ui, self.t("report_help"));
            let body = format!(
                "{}\n\n\n\n---\nHenosis v{}\n{} ({})\n{}: {}",
                self.t("report_body"),
                env!("CARGO_PKG_VERSION"),
                os_version(),
                std::env::consts::ARCH,
                self.t("language"),
                self.cfg.language,
            );
            self.mail_buttons(ui, BUG_EMAIL, &body);
            let issues = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");
            if button(ui, "GitHub Issues", issues) {
                let _ = open::that_detached(issues);
            }
        });
        card(ui, &self.tr("feedback"), |ui| {
            hint(ui, self.t("feedback_help"));
            let body = format!("\n\n---\nHenosis v{}", env!("CARGO_PKG_VERSION"));
            self.mail_buttons(ui, FEEDBACK_EMAIL, &body);
        });
        self.update_card(ui);
        self.data_card(ui);
    }

    /// Paket unduhan: bisa dihapus untuk menghemat ruang lalu diunduh lagi.
    fn packs(&mut self, ui: &mut Ui) {
        theme::label(ui, self.t("packs"));
        hint(ui, self.t("packs_help"));
        for pack in PACKS {
            let name = self.tr(&format!("pack_{}", pack.id));
            let tip = self.tr(&format!("tip_pack_{}", pack.id));
            let state = self.hub.store().packs.get(pack.id).cloned();
            let installed = pack.installed(&config::data_dir());
            let size = format!("{:.1} MB", pack.bytes as f64 / 1_000_000.0);
            setting(ui, &format!("{name} ({size})"), &tip, |ui| match state {
                Some(PackState::Busy) => {
                    ui.label(self.t("downloading"));
                }
                _ if installed => {
                    if button(ui, self.t("delete"), &tip) {
                        self.remove_pack(pack);
                    }
                    ui.label(self.t("installed"));
                }
                state => {
                    if button(ui, self.t("download"), &tip) {
                        self.hub
                            .update_config(|s| s.removed_packs.retain(|p| p != pack.id));
                        self.hub.store().packs.remove(pack.id);
                        self.save_now();
                        let _ = self.commands.send(Command::InstallPack(pack));
                    }
                    match state {
                        Some(PackState::Failed(e)) => {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                self.t("download_failed"),
                            )
                            .on_hover_text(e);
                        }
                        _ => {
                            ui.label(self.t("not_installed"));
                        }
                    }
                }
            });
        }
    }

    fn remove_pack(&mut self, pack: &'static crate::download::Pack) {
        self.hub.update_config(|s| {
            if !s.removed_packs.iter().any(|p| p == pack.id) {
                s.removed_packs.push(pack.id.into());
            }
        });
        if let Err(e) = pack.remove(&config::data_dir()) {
            let text = format!("{}: {e}", pack.file);
            self.hub.push(Message::system(text));
        }
        self.hub.store().asset_rev += 1;
        self.save_now();
    }

    fn update_card(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("set_update"), |ui| {
            let (label, tip) = (self.tr("auto_update"), self.tr("tip_auto_update"));
            switch(
                ui,
                &mut self.cfg.auto_update_check,
                defaults().auto_update_check,
                &label,
                &tip,
            );
            ui.horizontal_wrapped(|ui| {
                if button(ui, self.t("check_update"), self.t("tip_check_update")) {
                    self.hub.store().update = None;
                    let _ = self.commands.send(Command::CheckUpdate);
                }
                if button(ui, self.t("changelog"), self.t("tip_changelog")) {
                    self.show_changelog = true;
                }
            });
            let (result, install) = {
                let store = self.hub.store();
                (store.update.clone(), store.install.clone())
            };
            match result {
                Some(Ok(release)) if !release.newer() => {
                    ui.label(format!("{} ({})", self.t("up_to_date"), release.tag));
                }
                Some(Ok(release)) => {
                    ui.label(format!("{}: {}", self.t("latest"), release.tag));
                    let page = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
                    if cfg!(windows) && release.installable() {
                        if matches!(install, Some(Install::Busy)) {
                            ui.label(self.t("downloading"));
                        } else if primary_button(ui, self.t("update_now"), self.t("tip_update_now"))
                        {
                            let _ = self.commands.send(Command::DownloadUpdate);
                        }
                    }
                    ui.hyperlink_to(self.tr("release_page"), page)
                        .on_hover_text(page);
                }
                Some(Err(e)) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                None => {}
            }
            if let Some(Install::Failed(e)) = install {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        });
    }

    /// Jalankan installer yang sudah diperiksa lalu tutup aplikasi.
    pub(in crate::ui) fn run_installer(&mut self, ctx: &egui::Context) {
        let path = {
            let mut store = self.hub.store();
            let Some(Install::Ready(path)) = &store.install else {
                return;
            };
            let path = path.clone();
            store.install = None;
            path
        };
        self.save_now();
        let started = std::process::Command::new(path)
            .args(["/SILENT", "/CLOSEAPPLICATIONS", "/NORESTART"])
            .spawn();
        match started {
            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.hub.store().install = Some(Install::Failed(e.to_string())),
        }
    }

    fn data_card(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("data"), |ui| {
            hint(ui, self.t("data_help"));
            ui.horizontal_wrapped(|ui| {
                let (label, tip) = (self.tr("export_data"), self.tr("tip_export_data"));
                if let Some(path) = choose_file(ui, &label, &tip, true) {
                    self.export_data(&path);
                }
                let (label, tip) = (self.tr("import_data"), self.tr("tip_import_data"));
                if let Some(path) = choose_file(ui, &label, &tip, false) {
                    self.import_data(&path);
                }
            });
            if !self.data_notice.is_empty() {
                hint(ui, &self.data_notice);
            }
            ui.separator();
            if !self.confirm_wipe {
                if button(ui, self.t("delete_data"), self.t("tip_delete_data")) {
                    self.confirm_wipe = true;
                }
                return;
            }
            ui.colored_label(ui.visuals().error_fg_color, self.t("delete_data_confirm"));
            ui.horizontal(|ui| {
                if button(ui, self.t("delete_data_yes"), self.t("tip_delete_data")) {
                    self.wipe_on_exit = true;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if button(ui, self.t("cancel"), self.t("cancel")) {
                    self.confirm_wipe = false;
                }
            });
        });
    }

    fn export_data(&mut self, path: &std::path::Path) {
        let result = config::export_json(&self.hub.config())
            .map_err(|e| e.to_string())
            .and_then(|text| std::fs::write(path, text).map_err(|e| e.to_string()));
        self.data_notice = match result {
            Ok(()) => format!("{}: {}", self.t("exported"), path.display()),
            Err(e) => e,
        };
    }

    fn import_data(&mut self, path: &std::path::Path) {
        let current = self.hub.config();
        let result = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| config::import_json(&text, &current));
        match result {
            Ok(settings) => {
                self.discard_draft();
                self.hub.update_config(|s| *s = settings);
                self.save_now();
                let _ = self.commands.send(Command::Apply);
                self.data_notice = self.tr("imported");
            }
            Err(e) => self.data_notice = e,
        }
    }

    /// Catatan pembaruan: sekali setelah versi berganti, atau saat diminta.
    pub(in crate::ui) fn changelog_window(&mut self, ctx: &egui::Context) {
        let unseen = self.hub.config().seen_version != VERSION;
        if !unseen && !self.show_changelog {
            return;
        }
        let mut open = true;
        let mut done = false;
        let title = format!("{} - v{VERSION}", self.t("changelog"));
        egui::Window::new(title)
            .id(egui::Id::unique("changelog"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for line in latest_notes(&self.cfg.language).lines() {
                            if let Some(head) = line.strip_prefix("## ") {
                                ui.label(egui::RichText::new(head).strong());
                            } else if let Some(item) = line.strip_prefix("- ") {
                                ui.add(egui::Label::new(format!("• {item}")).wrap());
                            } else if !line.is_empty() {
                                ui.add(egui::Label::new(line).wrap());
                            }
                        }
                    });
                done = button(ui, "OK", "OK");
            });
        if done || !open {
            self.show_changelog = false;
            if unseen {
                self.hub.update_config(|s| s.seen_version = VERSION.into());
                self.save_now();
            }
        }
    }
}
