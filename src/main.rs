#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Moonly Presence: estado personalizado para Discord.
mod activity;
mod automatic;
mod cloak;
mod customrp;
mod discord;
mod images;
mod install;
mod instance;
mod live;
mod model;
mod service;
mod settings;
mod share;
mod sky;
mod store;
mod templates;
mod theme;
mod ui;
mod updater;

use eframe::egui::{Context, ViewportBuilder};
use instance::{Guard, Signal};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use ui::{App, External, Start};

/// Abre la app sin instalarla.
const PORTABLE: &str = "--portable";

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);

    if has(install::UNINSTALL) {
        install::uninstall(has(install::QUIET));
    }
    let installed = install::is_installed();
    if !installed && !has(PORTABLE) && !cfg!(debug_assertions) {
        install::install(has(install::QUIET));
    }

    let updated = has(install::UPDATED);
    let wait = Duration::from_secs(if updated { 15 } else { 0 });
    let Some(_guard) = Guard::acquire(wait) else {
        instance::send(Signal::Show);
        return Ok(());
    };
    if updated {
        install::finish_update();
    }
    if installed {
        install::clean_previous();
    }

    let hidden = has(install::HIDDEN) || has(install::TRAY);
    let settings = settings::Settings::load(&store::folder());
    // Tras una actualización manda el estado que había antes de reiniciar.
    let connect =
        has(install::HIDDEN) || has(install::CONNECT) || (settings.connect_on_open && !updated);
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(install::NAME)
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([940.0, 680.0])
            .with_active(!hidden)
            .with_icon(icon),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        install::NAME,
        options,
        Box::new(move |cc| {
            let (sender, external) = channel();
            let tray = tray(&cc.egui_ctx, &sender)?;
            let notify = notifier(&cc.egui_ctx, sender);
            instance::listen(move |signal| {
                notify(if signal == Signal::Show {
                    External::Show
                } else {
                    External::Quit
                });
            });
            let cloak = if hidden { cloak::Cloak::new(cc) } else { None };
            let start = Start {
                folder: store::folder(),
                settings,
                hidden,
                cloak,
                connect,
                installed,
                external,
                tray: Some(Box::new(tray)),
            };
            Ok(Box::new(App::new(&cc.egui_ctx, start)))
        }),
    )
}

fn notifier(ctx: &Context, sender: Sender<External>) -> impl Fn(External) + Send + Sync + 'static {
    let ctx = ctx.clone();
    move |event| {
        let _ = sender.send(event);
        ctx.request_repaint();
    }
}

fn tray(
    ctx: &Context,
    sender: &Sender<External>,
) -> Result<TrayIcon, Box<dyn std::error::Error + Send + Sync>> {
    let image = image::load_from_memory(include_bytes!("../assets/tray.png"))?.to_rgba8();
    let (width, height) = image.dimensions();
    let menu = Menu::new();
    let open = MenuItem::new("Abrir", true, None);
    let quit = MenuItem::new("Salir", true, None);
    menu.append_items(&[&open, &quit])?;

    let notify = notifier(ctx, sender.clone());
    let quit_id = quit.id().clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        notify(if event.id == quit_id {
            External::Quit
        } else {
            External::Show
        });
    })));
    let notify = notifier(ctx, sender.clone());
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            notify(External::Show);
        }
    }));
    Ok(TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(install::NAME)
        .with_icon(Icon::from_rgba(image.into_raw(), width, height)?)
        .build()?)
}
