// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, Runtime, WindowEvent, Wry,
};

pub mod models;
pub mod commands;
pub mod services;

/// Item do menu da bandeja que mostra o estado do Game Boost.
/// Fica numa static para poder ser atualizado a partir de qualquer comando.
static TRAY_STATUS_ITEM: Mutex<Option<MenuItem<Wry>>> = Mutex::new(None);

fn boost_status_text(is_boosting: bool) -> &'static str {
    if is_boosting {
        "Game Boost: ATIVO"
    } else {
        "Game Boost: inativo"
    }
}

/// Atualiza o tooltip e o item de estado no menu da bandeja.
pub fn set_tray_boost_state<R: Runtime>(app: &tauri::AppHandle<R>, is_boosting: bool) {
    if let Some(tray) = app.tray_by_id("otm-tray") {
        let tooltip = if is_boosting {
            "OTM Gaming Optimizer — Game Boost ATIVO"
        } else {
            "OTM Gaming Optimizer — Game Boost inativo"
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }

    if let Ok(item) = TRAY_STATUS_ITEM.lock() {
        if let Some(item) = item.as_ref() {
            let _ = item.set_text(boost_status_text(is_boosting));
        }
    }
}

/// Mostra e foca a janela principal (usado pelo menu/ícone da bandeja).
fn show_main_window<R: Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(models::AppState::default())
        .setup(|app| {
            // Se a app tiver sido fechada de forma inesperada com processos
            // suspensos, retoma-os agora antes de arrancar a interface.
            services::process_manager::recover_suspended_processes();

            // Vigia jogos em segundo plano e ativa o booster automaticamente.
            commands::start_auto_boost_monitor(app.handle().clone());

            // Menu do ícone na bandeja.
            let status = MenuItem::with_id(
                app,
                "boost-status",
                boost_status_text(false),
                true,
                None::<&str>,
            )?;
            let separator = PredefinedMenuItem::separator(app)?;
            let show = MenuItem::with_id(app, "show", "Abrir OTM", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&status, &separator, &show, &quit])?;

            // Guarda o item de estado para poder ser atualizado depois.
            if let Ok(mut slot) = TRAY_STATUS_ITEM.lock() {
                *slot = Some(status.clone());
            }

            let mut tray = TrayIconBuilder::with_id("otm-tray")
                .tooltip("OTM Gaming Optimizer — Game Boost inativo")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    // Clicar no estado abre a app (tal como "Abrir OTM").
                    "show" | "boost-status" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            // Usa o ícone embutido no executável.
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }

            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }

            match event {
                // Fechar a janela esconde-a na bandeja em vez de terminar a app.
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                // Minimizar também esconde para a bandeja.
                WindowEvent::Resized(_) => {
                    if window.is_minimized().unwrap_or(false) {
                        let _ = window.hide();
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_status,
            commands::start_game_booster,
            commands::stop_game_booster,
            commands::get_booster_status,
            commands::set_auto_boost,
            commands::set_auto_purge,
            commands::free_memory_now,
            commands::get_timer_resolution_status,
            commands::get_cpu_topology,
            commands::get_custom_whitelist,
            commands::add_custom_whitelist,
            commands::remove_custom_whitelist,
            commands::get_power_status,
            commands::apply_ultimate_performance_plan,
            commands::disable_usb_selective_suspend,
            commands::restore_power_defaults,
            commands::test_network_latency,
            commands::set_dns_provider,
            commands::create_restore_point,
            commands::export_profile,
            commands::import_profile,
            commands::get_hwid,
            commands::save_license_cache,
            commands::load_license_cache,
            commands::clear_license_cache,
            commands::set_session_authorized,
            commands::get_game_profiles,
            commands::apply_registry_optimizations,
            commands::reset_registry_optimizations,
            commands::get_registry_status,
            commands::get_optimizations,
            commands::apply_optimization,
            commands::revert_optimization,
            commands::apply_optimization_group,
            commands::revert_optimization_group,
            commands::clean_cache,
            commands::detect_running_games,
            commands::apply_game_profile,
            commands::revert_game_profile,
            commands::toggle_services,
            commands::toggle_service,
            commands::get_services_status,
	    commands::set_socd_state,
            commands::get_socd_state
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, event| {
        // Ao terminar (menu "Sair"), retoma tudo o que o Game Boost suspendeu.
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) {
            commands::resume_suspended_on_exit();
        }
    });
}
