//! Kontrol gabungan untuk halaman pengaturan: pilih font, daftar centang, dan daftar label.
use super::{chat::Icons, fuzzy};
use crate::model::Platform;
use eframe::egui::{self, TextEdit, Ui};

/// Pilihan dengan kotak cari. `hidden` hanya muncul kalau dicari (easter egg).
pub fn search_combo(
    ui: &mut Ui,
    id: &str,
    value: &mut String,
    options: &[(String, String)],
    hidden: Option<(&str, &str)>,
    search_hint: &str,
    tip: &str,
) {
    let current = options
        .iter()
        .map(|(v, n)| (v.as_str(), n.as_str()))
        .chain(hidden)
        .find(|(v, _)| *v == value.as_str())
        .map_or_else(|| value.clone(), |(_, n)| n.to_string());
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .width(220.0)
        .height(320.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let key = egui::Id::unique(("search", id));
            let mut query: String = ui.data(|d| d.get_temp(key).unwrap_or_default());
            ui.add(
                TextEdit::singleline(&mut query)
                    .hint_text(search_hint)
                    .desired_width(200.0),
            )
            .request_focus();
            let mut found: Vec<(usize, &str, &str)> = options
                .iter()
                .filter_map(|(v, n)| Some((fuzzy::score(&query, n)?, v.as_str(), n.as_str())))
                .collect();
            if !query.trim().is_empty() {
                if let Some((v, n)) = hidden {
                    if let Some(score) = fuzzy::score(&query, n) {
                        found.push((score, v, n));
                    }
                }
                found.sort_by_key(|f| f.0);
            }
            for (_, v, n) in found {
                if ui
                    .selectable_label(value == v, n)
                    .on_hover_text(if v.is_empty() { n } else { v })
                    .clicked()
                {
                    *value = v.to_string();
                    query.clear();
                    ui.close();
                }
            }
            ui.data_mut(|d| d.insert_temp(key, query));
        })
        .response
        .on_hover_text(tip);
}

/// Tombol drop down berisi centang "tampil"; `hidden` menyimpan yang tidak dicentang.
pub fn checklist(
    ui: &mut Ui,
    hidden: &mut Vec<String>,
    items: &[(&str, String)],
    summary: &str,
    tip: &str,
) {
    let shown = items
        .iter()
        .filter(|(key, _)| !hidden.iter().any(|h| h == key))
        .count();
    let text = format!("{summary} {shown}/{} ▼", items.len());
    let button = egui::containers::menu::MenuButton::new(text).config(
        egui::containers::menu::MenuConfig::new()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
    );
    button
        .ui(ui, |ui| {
            for (key, name) in items {
                let mut on = !hidden.iter().any(|h| h == key);
                if ui.checkbox(&mut on, name).changed() {
                    if on {
                        hidden.retain(|h| h != key);
                    } else {
                        hidden.push((*key).to_string());
                    }
                }
            }
        })
        .0
        .on_hover_text(tip);
}

/// Teks untuk kotak input label beserta teks bantuannya.
pub struct TagText<'a> {
    pub hint: &'a str,
    pub tip: &'a str,
    pub remove: &'a str,
    pub all: &'a str,
}

/// Daftar seperti tag YouTube: ketik, tekan Enter, jadi kotak sendiri-sendiri.
/// `with_platform` menambahkan pilihan platform dan logo di tiap kotak.
pub fn tags(
    ui: &mut Ui,
    id: &str,
    list: &mut Vec<String>,
    icons: &Icons,
    with_platform: bool,
    text: &TagText,
) {
    const LIMIT: usize = 500;
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for (i, entry) in list.iter().enumerate() {
            let platform = entry
                .split_once(':')
                .filter(|_| with_platform)
                .and_then(|(p, name)| Some((Platform::from_id(p)?, name)));
            egui::Frame::new()
                .fill(ui.visuals().widgets.inactive.bg_fill)
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        match platform {
                            Some((p, name)) => {
                                icons.platform(ui, p, 15.0);
                                ui.label(name);
                            }
                            None => {
                                ui.label(entry);
                            }
                        }
                        if ui
                            .add(egui::Button::new("×").frame(false))
                            .on_hover_text(text.remove)
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                });
        }
    });
    if let Some(i) = remove {
        list.remove(i);
    }
    ui.horizontal(|ui| {
        let platform_id = egui::Id::unique(("tag-platform", id));
        let mut chosen: Option<Platform> = ui.data(|d| d.get_temp(platform_id).unwrap_or_default());
        if with_platform {
            egui::ComboBox::from_id_salt(("tag-platform", id))
                .selected_text(
                    chosen.map_or_else(|| text.all.to_string(), |p| p.name().to_string()),
                )
                .width(90.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, text.all);
                    for p in Platform::CONNECTABLE {
                        ui.selectable_value(&mut chosen, Some(p), p.name());
                    }
                });
            ui.data_mut(|d| d.insert_temp(platform_id, chosen));
        }
        let input_id = egui::Id::unique(("tag-input", id));
        let mut input: String = ui.data(|d| d.get_temp(input_id).unwrap_or_default());
        let response = ui
            .add(
                TextEdit::singleline(&mut input)
                    .hint_text(text.hint)
                    .char_limit(60)
                    .desired_width(ui.available_width().min(240.0)),
            )
            .on_hover_text(text.tip);
        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let name = input.trim();
            if !name.is_empty() {
                let entry = match chosen {
                    Some(p) => format!("{}:{name}", p.id()),
                    None => name.to_string(),
                };
                if !list.contains(&entry) && list.len() < LIMIT {
                    list.push(entry);
                }
                input.clear();
            }
            response.request_focus();
        }
        ui.data_mut(|d| d.insert_temp(input_id, input));
    });
}
