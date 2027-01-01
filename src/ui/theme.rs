//! Tema (warna Henosis.variables, aturan 60-30-10), font, komponen, dan ikon garis.
//! 60% latar netral, 30% permukaan (kartu/bilah), 10% aksen (Primary).
use crate::config::{Animation, Theme};
use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Rect, Sense,
    Shape, Stroke, StrokeKind, Ui,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Kelipatan 4 supaya jarak konsisten.
pub const SPACE: f32 = 8.0;
pub const PAD: i8 = 16;
pub const RADIUS: u8 = 8;
const MAX_FONT_BYTES: u64 = 40_000_000;

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub fn muted(ui: &Ui) -> Color32 {
    ui.visuals().weak_text_color()
}

pub fn accent(ui: &Ui) -> Color32 {
    ui.visuals().selection.bg_fill
}

pub fn surface(ui: &Ui) -> Color32 {
    ui.visuals().faint_bg_color
}

pub fn apply(ctx: &egui::Context, t: &Theme, anim: &Animation) {
    ctx.set_theme(egui::Theme::Dark);
    let [primary, secondary, tertiary, background, surface, text, danger] = [
        t.primary,
        t.secondary,
        t.tertiary,
        t.background,
        t.surface,
        t.text,
        t.danger,
    ]
    .map(rgb);
    let control = mix(surface, text, 0.06);
    let border = mix(surface, text, 0.08);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(SPACE, SPACE);
        style.visuals.widgets.active.expansion = -1.5;
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.slider_width = 160.0;
        style.animation_time = if anim.app { 0.14 / anim.app_speed } else { 0.0 };
        style.scroll_animation = if anim.app {
            egui::style::ScrollAnimation::default()
        } else {
            egui::style::ScrollAnimation::none()
        };
        style.interaction.tooltip_delay = 0.35;
        let v = &mut style.visuals;
        v.override_text_color = Some(text);
        v.weak_text_color = Some(mix(text, background, 0.42));
        v.panel_fill = background;
        v.window_fill = surface;
        v.faint_bg_color = surface;
        v.extreme_bg_color = mix(background, text, 0.04);
        v.selection.bg_fill = primary;
        v.selection.stroke = Stroke::new(1.0, text);
        v.hyperlink_color = tertiary;
        v.error_fg_color = danger;
        v.window_stroke = Stroke::new(1.0, border);
        v.slider_trailing_fill = true;
        let radius = CornerRadius::same(RADIUS);
        for (w, fill, stroke) in [
            (&mut v.widgets.noninteractive, background, border),
            (&mut v.widgets.inactive, control, Color32::TRANSPARENT),
            (
                &mut v.widgets.hovered,
                mix(control, secondary, 0.7),
                primary,
            ),
            (&mut v.widgets.active, primary, primary),
            (&mut v.widgets.open, mix(control, secondary, 0.7), primary),
        ] {
            w.corner_radius = radius;
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, stroke);
        }
    });
}

/// File font yang bisa dipilih: font Windows dan folder `fonts` aplikasi.
pub fn font_choices(data_dir: &Path) -> Vec<PathBuf> {
    let windows = std::env::var_os("WINDIR").map(|w| PathBuf::from(w).join("Fonts"));
    let mut files: Vec<PathBuf> = [Some(data_dir.join("fonts")), windows]
        .into_iter()
        .flatten()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))
        })
        .collect();
    files.sort();
    files
}

/// Baca font pilihan. File rusak ditolak di sini karena egui akan panic jika menerimanya.
fn load_font(path: &str) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FONT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    skrifa::FontRef::from_index(&bytes, 0).ok()?;
    Some(bytes)
}

/// Pasang font. Mengembalikan `false` jika font pilihan gagal dipakai (kembali ke Montserrat).
pub fn fonts(ctx: &egui::Context, custom: &str, chat: &str) -> bool {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, data: FontData| {
        fonts.font_data.insert(name.into(), Arc::new(data));
    };
    add(
        "montserrat",
        FontData::from_static(include_bytes!("../../assets/fonts/Montserrat-Regular.ttf")),
    );
    add(
        "montserrat-bold",
        FontData::from_static(include_bytes!("../../assets/fonts/Montserrat-Bold.ttf")),
    );
    add(
        "jakarta",
        FontData::from_static(include_bytes!(
            "../../assets/fonts/PlusJakartaSans-Regular.ttf"
        )),
    );
    add(
        "jakarta-bold",
        FontData::from_static(include_bytes!(
            "../../assets/fonts/PlusJakartaSans-Bold.ttf"
        )),
    );
    let emoji = crate::model::emoji_font();
    if let Some(font) = emoji {
        add("emoji", FontData::from_static(font));
    }
    add(
        "inter",
        FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
    );
    add(
        "inter-bold",
        FontData::from_static(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")),
    );
    let ui_jakarta = custom == "jakarta";
    let chosen = (!custom.is_empty() && !ui_jakarta).then(|| load_font(custom));
    let chat_file =
        (!matches!(chat, "" | "inter" | "montserrat" | "jakarta")).then(|| load_font(chat));
    let ok = !matches!(chosen, Some(None)) && !matches!(chat_file, Some(None));
    let custom = chosen.flatten().map(|bytes| {
        add("custom", FontData::from_owned(bytes));
        "custom"
    });
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    // Emoji Google menggantikan emoji hitam-putih bawaan egui.
    if emoji.is_some() {
        proportional.insert(0, "emoji".into());
    }
    let (main, strong) = if ui_jakarta {
        ("jakarta", "jakarta-bold")
    } else {
        ("montserrat", "montserrat-bold")
    };
    proportional.insert(0, main.into());
    let mut bold = proportional.clone();
    bold[0] = strong.into();
    if let Some(name) = custom {
        proportional.insert(0, name.into());
        bold.insert(0, name.into());
    }
    let base = proportional.clone();
    let mut chat_bold = bold.clone();
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    let mut chat_regular = base;
    let file = chat_file.flatten().map(|bytes| {
        fonts
            .font_data
            .insert("chatfile".into(), Arc::new(FontData::from_owned(bytes)));
        ("chatfile", "chatfile")
    });
    let pair = match chat {
        "montserrat" => Some(("montserrat", "montserrat-bold")),
        "jakarta" => Some(("jakarta", "jakarta-bold")),
        _ => file.or(Some(("inter", "inter-bold"))),
    };
    if let Some((regular, strong)) = pair {
        chat_regular.insert(0, regular.into());
        chat_bold.insert(0, strong.into());
    }
    fonts
        .families
        .insert(FontFamily::Name("chat".into()), chat_regular);
    fonts
        .families
        .insert(FontFamily::Name("chat-bold".into()), chat_bold);
    ctx.set_fonts(fonts);
    ok
}

/// Font Jepang Windows yang tetap terbaca saat kecil. Dimuat hanya jika ada huruf Jepang/Han,
/// lalu dipakai bersama oleh semua keluarga font (satu salinan di RAM).
#[derive(Default)]
struct JapaneseFont(std::sync::OnceLock<Option<&'static [u8]>>);

fn needs_japanese_font(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ff9f}')
}

impl egui::epaint::text::FontProvider for JapaneseFont {
    fn font_for(
        &self,
        request: &egui::epaint::text::FallbackRequest<'_>,
    ) -> Option<egui::epaint::text::FontInsert> {
        use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
        use skrifa::MetadataProvider;
        let c = request
            .cluster
            .chars()
            .next()
            .filter(|c| needs_japanese_font(*c))?;
        let bytes = (*self.0.get_or_init(|| {
            let fonts = PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
            ["meiryo.ttc", "YuGothM.ttc", "msgothic.ttc"]
                .iter()
                .find_map(|name| load_font(&fonts.join(name).to_string_lossy()))
                .map(|b| &*b.leak())
        }))?;
        // Huruf yang tidak ada di font ini diteruskan ke font sistem lain.
        skrifa::FontRef::from_index(bytes, 0)
            .ok()?
            .charmap()
            .map(c)?;
        let mut data = FontData::from_static(bytes);
        data.tweak.scale = 1.08;
        data.tweak.hinting = Some(true);
        Some(FontInsert::new(
            "japanese",
            data,
            vec![InsertFontFamily {
                family: request.family.clone(),
                priority: FontPriority::Lowest,
            }],
        ))
    }
}

/// Urutan font cadangan: Jepang pilihan dulu, lalu pencarian font sistem.
pub fn fallback_fonts(ctx: &egui::Context) {
    ctx.set_font_providers(vec![
        Arc::new(JapaneseFont::default()),
        Arc::new(egui_system_font_provider::SystemFontProvider::new()),
    ]);
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("bold".into()))
}

/// Pisahkan keterangan dalam kurung di akhir label.
fn split_note(label: &str) -> (&str, &str) {
    match label.rfind(" (") {
        Some(at) if label.ends_with(')') => label.split_at(at),
        _ => (label, ""),
    }
}

/// Label dengan keterangan dalam kurung yang lebih redup.
pub fn noted(ui: &Ui, label: &str, font: egui::FontId) -> egui::text::LayoutJob {
    let (main, note) = split_note(label);
    let mut job = egui::text::LayoutJob::default();
    for (text, color) in [(main, ui.visuals().text_color()), (note, muted(ui))] {
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color,
                ..Default::default()
            },
        );
    }
    job
}

pub fn label(ui: &mut Ui, text: &str) -> egui::Response {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let job = noted(ui, text, font);
    ui.label(job)
}

/// Kartu pengaturan: judul tebal lalu isi, dengan jarak lega.
pub fn card(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    let line = ui.visuals().widgets.noninteractive.bg_stroke.color;
    egui::Frame::new()
        .fill(surface(ui))
        .stroke(Stroke::new(1.0, line))
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
        .corner_radius(CornerRadius::same(RADIUS + 4))
        .inner_margin(egui::Margin::same(PAD))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                let job = noted(ui, title, bold(14.0));
                let response = ui.label(job);
                highlight(ui, title, response.rect);
                ui.add_space(4.0);
            }
            body(ui);
        });
    ui.add_space(4.0);
}

/// Baris pengaturan: label di kiri, kontrol di kanan.
pub fn setting(ui: &mut Ui, text: &str, tip: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        let response = label(ui, text);
        highlight(ui, text, response.rect);
        if !tip.is_empty() {
            response.on_hover_text(tip);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
}

/// Pengaturan turunan: menjorok dengan garis di kiri, di bawah induknya.
pub fn sub<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let line = accent(ui).gamma_multiply(0.45);
    let left = ui.cursor().min;
    let out = egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 18,
            ..Default::default()
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui)
        });
    let height = out.response.rect.height();
    if height > 4.0 {
        ui.painter().vline(
            left.x + 6.0,
            (left.y + 2.0)..=(left.y + height - 2.0),
            Stroke::new(2.0, line),
        );
    }
    out.inner
}

/// Tandai pengaturan yang dipilih dari hasil pencarian selama beberapa detik.
pub fn goto(ctx: &egui::Context, label: String) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("goto"), (label, now, false)));
}

fn highlight(ui: &Ui, label: &str, rect: Rect) {
    const SECONDS: f64 = 2.5;
    let id = egui::Id::unique("goto");
    let Some((wanted, start, scrolled)) = ui.data(|d| d.get_temp::<(String, f64, bool)>(id)) else {
        return;
    };
    if wanted != label {
        return;
    }
    if ui.input(|i| i.time) - start > SECONDS {
        ui.ctx().data_mut(|d| d.remove::<(String, f64, bool)>(id));
        return;
    }
    if !scrolled {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
        ui.ctx()
            .data_mut(|d| d.insert_temp(id, (wanted, start, true)));
    }
    let area = rect.expand(4.0);
    ui.painter()
        .rect_filled(area, 6.0, accent(ui).gamma_multiply(0.25));
    ui.painter()
        .rect_stroke(area, 6.0, Stroke::new(1.5, accent(ui)), StrokeKind::Outside);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(200));
}

/// Tombol salin yang berubah menjadi tanda "tersalin" sebentar.
pub fn copy_button(ui: &mut Ui, primary: bool, label: &str, tip: &str, text: &str) {
    const SECONDS: f64 = 1.6;
    let id = egui::Id::unique(("copied", label));
    let now = ui.input(|i| i.time);
    let copied = ui
        .data(|d| d.get_temp::<f64>(id))
        .is_some_and(|at| now - at < SECONDS);
    let shown = if copied {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
        let done: String = ui.data(|d| {
            d.get_temp(egui::Id::unique("copied-label"))
                .unwrap_or_default()
        });
        format!("✓ {done}")
    } else {
        label.to_string()
    };
    let clicked = if primary {
        primary_button(ui, &shown, tip)
    } else {
        button(ui, &shown, tip)
    };
    if clicked {
        ui.ctx().copy_text(text.to_string());
        ui.ctx().data_mut(|d| d.insert_temp(id, now));
    }
}

/// Teks bantuan tombol reset, disetel aplikasi sesuai bahasa.
pub fn set_reset_tip(ctx: &egui::Context, tip: String, copied: String) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique("reset-tip"), tip);
        d.insert_temp(egui::Id::unique("copied-label"), copied);
    });
}

/// Tombol "kembalikan ke bawaan"; hanya muncul kalau nilainya sudah diubah.
pub fn reset<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, default: &T) -> bool {
    if value == default {
        return false;
    }
    let tip: String = ui.data(|d| {
        d.get_temp(egui::Id::unique("reset-tip"))
            .unwrap_or_default()
    });
    let clicked = ui
        .add(egui::Button::new("↺").small().frame(false))
        .on_hover_text(tip)
        .clicked();
    if clicked {
        *value = default.clone();
    }
    clicked
}

/// Saklar nyala/mati.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool(response.id, *on);
    let off = ui.visuals().widgets.inactive.bg_fill;
    let fill = mix(off, accent(ui), t);
    ui.painter().rect_filled(rect, 10.0, fill);
    if response.hovered() {
        let stroke = Stroke::new(1.0, ui.visuals().text_color().gamma_multiply(0.4));
        ui.painter()
            .rect_stroke(rect, 10.0, stroke, StrokeKind::Inside);
    }
    let x = egui::lerp(rect.min.x + 10.0..=rect.max.x - 10.0, t);
    ui.painter()
        .circle_filled(pos2(x, rect.center().y), 7.0, ui.visuals().text_color());
    response
}

/// Baris dengan saklar.
pub fn switch(ui: &mut Ui, on: &mut bool, default: bool, label: &str, tip: &str) -> bool {
    let mut changed = false;
    setting(ui, label, tip, |ui| {
        changed = toggle(ui, on).on_hover_text(tip).changed();
        changed |= reset(ui, on, &default);
    });
    changed
}

/// Tombol utama berwarna aksen.
pub fn primary_button(ui: &mut Ui, label: &str, tip: &str) -> bool {
    let fill = accent(ui);
    ui.add(egui::Button::new(egui::RichText::new(label).font(bold(13.0))).fill(fill))
        .on_hover_text(tip)
        .clicked()
}

pub fn button(ui: &mut Ui, label: &str, tip: &str) -> bool {
    ui.button(label).on_hover_text(tip).clicked()
}

/// Tab teks dengan garis aksen di bawah tab aktif.
pub fn tab<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    value: T,
    label: impl Into<String>,
    tip: &str,
) {
    let active = *current == value;
    let galley = ui
        .painter()
        .layout_no_wrap(label.into(), bold(13.0), Color32::PLACEHOLDER);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(8.0, 14.0), Sense::click());
    let color = if active || response.hovered() {
        ui.visuals().text_color()
    } else {
        muted(ui)
    };
    ui.painter().galley(
        rect.center_top() + vec2(-galley.size().x / 2.0, 4.0),
        galley,
        color,
    );
    let t = ui.ctx().animate_bool(response.id, active);
    if t > 0.0 {
        let half = (rect.width() / 2.0 - 4.0) * t;
        let line = Rect::from_min_max(
            pos2(rect.center().x - half, rect.max.y - 2.0),
            pos2(rect.center().x + half, rect.max.y),
        );
        ui.painter().rect_filled(line, 1.0, accent(ui));
    }
    if response.on_hover_text(tip).clicked() {
        *current = value;
    }
}

/// Pilihan berjajar (satu aktif), seperti saklar bersegmen.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
    tip: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // Di baris rata kanan urutannya dibalik supaya tetap terbaca kiri ke kanan.
        let mut ordered: Vec<_> = options.iter().collect();
        if ui.layout().prefer_right_to_left() {
            ordered.reverse();
        }
        for &(value, label) in ordered {
            let active = *current == value;
            let fill = if active {
                accent(ui)
            } else {
                ui.visuals().widgets.inactive.bg_fill
            };
            let button = egui::Button::new(label).fill(fill);
            if ui.add(button).on_hover_text(tip).clicked() && !active {
                *current = value;
                changed = true;
            }
        }
    });
    changed
}

/// Item navigasi samping.
pub fn nav_item(ui: &mut Ui, active: bool, label: &str, tip: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let fill = if active {
        Some(ui.visuals().widgets.hovered.bg_fill)
    } else if response.hovered() {
        Some(ui.visuals().widgets.inactive.bg_fill)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, 8.0, fill);
    }
    if active {
        let bar = Rect::from_min_size(
            pos2(rect.min.x, rect.min.y + 8.0),
            vec2(3.0, rect.height() - 16.0),
        );
        ui.painter()
            .rect_filled(bar, 2.0, ui.visuals().hyperlink_color);
    }
    let color = if active || response.hovered() {
        ui.visuals().text_color()
    } else {
        muted(ui)
    };
    let font = if active {
        bold(13.0)
    } else {
        egui::FontId::proportional(13.0)
    };
    ui.painter().text(
        rect.left_center() + vec2(12.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
    response.on_hover_text(tip).clicked()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Chat,
    Gear,
    Search,
    Pin,
    Ghost,
    Lock,
    SnapLeft,
    SnapRight,
    SnapTop,
    SnapBottom,
    Minimize,
    Maximize,
    Close,
}

/// Tombol ikon tanpa latar; `active` memberi latar. Selalu punya keterangan saat disorot.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    active: bool,
    size: egui::Vec2,
    tip: &str,
) -> egui::Response {
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hovered = response.hovered() && ui.is_enabled();
    let fill = if hovered && icon == Icon::Close {
        Some(ui.visuals().error_fg_color)
    } else if active {
        Some(ui.visuals().widgets.hovered.bg_fill)
    } else if hovered {
        Some(ui.visuals().widgets.inactive.bg_fill)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, 6.0, fill);
    }
    let color = if ui.is_enabled() {
        ui.visuals().text_color()
    } else {
        muted(ui)
    };
    paint_icon(
        ui.painter(),
        icon,
        Rect::from_center_size(rect.center(), vec2(14.0, 14.0)),
        color,
    );
    response.on_hover_text(tip).on_disabled_hover_text(tip)
}

fn paint_icon(p: &egui::Painter, icon: Icon, r: Rect, color: Color32) {
    let s = Stroke::new(1.3, color);
    // Koordinat 0..1 di dalam kotak ikon.
    let at = |x: f32, y: f32| pos2(r.min.x + x * r.width(), r.min.y + y * r.height());
    let line =
        |pts: &[(f32, f32)]| p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), s));
    let closed = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            s,
        ))
    };
    let frame = |a: (f32, f32), b: (f32, f32)| {
        p.rect_stroke(
            Rect::from_min_max(at(a.0, a.1), at(b.0, b.1)),
            2.0,
            s,
            StrokeKind::Middle,
        )
    };
    match icon {
        Icon::Chat => {
            closed(&[
                (0.0, 0.05),
                (1.0, 0.05),
                (1.0, 0.75),
                (0.35, 0.75),
                (0.0, 1.0),
            ]);
        }
        Icon::Gear => {
            let teeth: Vec<_> = (0..32)
                .map(|i| {
                    let a = i as f32 / 32.0 * std::f32::consts::TAU;
                    let radius = if (i / 2) % 2 == 0 { 0.54 } else { 0.40 };
                    (0.5 + a.cos() * radius, 0.5 + a.sin() * radius)
                })
                .collect();
            closed(&teeth);
            p.circle_stroke(r.center(), r.width() * 0.17, s);
        }
        Icon::Search => {
            p.circle_stroke(at(0.42, 0.42), r.width() * 0.34, s);
            line(&[(0.67, 0.67), (1.0, 1.0)]);
        }
        Icon::Pin => {
            closed(&[
                (0.3, 0.05),
                (0.7, 0.05),
                (0.66, 0.42),
                (0.86, 0.66),
                (0.14, 0.66),
                (0.34, 0.42),
            ]);
            line(&[(0.5, 0.66), (0.5, 1.0)]);
        }
        Icon::Ghost => {
            closed(&[
                (0.1, 1.0),
                (0.1, 0.4),
                (0.25, 0.12),
                (0.5, 0.02),
                (0.75, 0.12),
                (0.9, 0.4),
                (0.9, 1.0),
                (0.7, 0.82),
                (0.5, 1.0),
                (0.3, 0.82),
            ]);
            p.circle_filled(at(0.36, 0.42), 1.3, color);
            p.circle_filled(at(0.64, 0.42), 1.3, color);
        }
        Icon::Lock => {
            frame((0.12, 0.45), (0.88, 1.0));
            line(&[
                (0.28, 0.45),
                (0.28, 0.2),
                (0.4, 0.04),
                (0.6, 0.04),
                (0.72, 0.2),
                (0.72, 0.45),
            ]);
        }
        Icon::SnapLeft | Icon::SnapRight | Icon::SnapTop | Icon::SnapBottom => {
            frame((0.0, 0.05), (1.0, 0.95));
            let (a, b) = match icon {
                Icon::SnapLeft => ((0.08, 0.14), (0.4, 0.86)),
                Icon::SnapRight => ((0.6, 0.14), (0.92, 0.86)),
                Icon::SnapTop => ((0.1, 0.14), (0.9, 0.42)),
                _ => ((0.1, 0.58), (0.9, 0.86)),
            };
            p.rect_filled(Rect::from_min_max(at(a.0, a.1), at(b.0, b.1)), 1.0, color);
        }
        Icon::Minimize => {
            line(&[(0.15, 0.5), (0.85, 0.5)]);
        }
        Icon::Maximize => {
            frame((0.15, 0.15), (0.85, 0.85));
        }
        Icon::Close => {
            line(&[(0.18, 0.18), (0.82, 0.82)]);
            line(&[(0.82, 0.18), (0.18, 0.82)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_and_japanese_are_detected() {
        assert_eq!(split_note("Tako (webhook)"), ("Tako", " (webhook)"));
        assert_eq!(split_note("Gift (3) baru"), ("Gift (3) baru", ""));
        assert_eq!(split_note("(x)"), ("(x)", ""));
        assert!(needs_japanese_font('こ') && needs_japanese_font('好'));
        assert!(!needs_japanese_font('a') && !needs_japanese_font('안'));
    }
}
