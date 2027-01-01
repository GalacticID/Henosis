// Nama biner "Henosis" (huruf besar) sengaja.
#![allow(non_snake_case)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
mod download;
mod hub;
mod i18n;
mod model;
mod obs;
mod platforms;
mod secret;
mod server;
mod supervisor;
mod ui;

use std::sync::Arc;

fn main() -> eframe::Result {
    let dir = config::data_dir();
    // Dicatat sebelum disimpan: dipakai untuk tahu apakah ini pemasangan baru.
    let fresh = !dir.join("settings.json").exists();
    let (mut settings, warning) = config::load(&dir);
    if fresh {
        settings.seen_version = env!("CARGO_PKG_VERSION").into();
    }
    // Simpan sekali supaya kunci acak server tetap sama antar sesi.
    let _ = config::save(&dir, &settings);
    let hub = hub::Hub::new(settings);
    if let Some(w) = warning {
        hub.push(model::Message::system(w));
    }

    // Dua thread cukup: semua pekerjaan jaringan hanya menunggu I/O.
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("runtime: {e}");
            std::process::exit(1);
        }
    };
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    if hub.config().auto_update_check {
        let _ = tx.send(supervisor::Command::CheckUpdate);
    }
    for pack in download::PACKS {
        let config = hub.config();
        if !config.removed_packs.iter().any(|p| p == pack.id) && !pack.installed(&dir) {
            let _ = tx.send(supervisor::Command::InstallPack(pack));
        }
    }
    runtime.spawn(supervisor::run(Arc::clone(&hub), tx.clone(), rx));

    hub.log(concat!("Henosis v", env!("CARGO_PKG_VERSION"), " dibuka"));
    ui::run(hub, tx, runtime.handle().clone())
}
