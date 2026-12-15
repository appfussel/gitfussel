pub mod askpass;
mod commands;
mod events;
mod logging;
mod settings;
mod state;
mod trace;

use events::{AppEvent, emit};
use state::AppState;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tauri::Manager;

pub fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(commands::all_commands!())
        .typ::<AppEvent>()
        .error_handling(tauri_specta::ErrorHandlingMode::Throw)
        .dangerously_cast_bigints_to_number()
}

pub fn export_bindings(builder: &tauri_specta::Builder<tauri::Wry>) {
    let target = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts"));
    if !target.parent().is_some_and(Path::is_dir) {
        return;
    }
    let fresh = std::env::temp_dir().join(format!("gitfussel-bindings-{}.ts", std::process::id()));
    builder
        .export(specta_typescript::Typescript::default().header("// @ts-nocheck\n/* eslint-disable */\n"), &fresh)
        .expect("failed to export TypeScript bindings");
    let text = std::fs::read(&fresh).expect("exported TypeScript bindings");
    let _ = std::fs::remove_file(&fresh);
    // Only rewritten when it changes, so Vite does not reload for nothing.
    if std::fs::read(target).ok().as_deref() != Some(text.as_slice()) {
        std::fs::write(target, text).expect("failed to write TypeScript bindings");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();
    #[cfg(debug_assertions)]
    export_bindings(&builder);

    trace::init_from_env();
    let commands = builder.invoke_handler();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(move |invoke| {
            if !trace::on() {
                return commands(invoke);
            }
            let name = invoke.message.command().to_owned();
            trace::called(&name);
            let start = Instant::now();
            let handled = commands(invoke);
            trace::ran_inline(&name, start.elapsed());
            handled
        })
        .on_page_load(|window, payload| {
            if trace::on() {
                tracing::info!("{} page {:?}: {}", window.label(), payload.event(), payload.url());
            }
        })
        .setup(move |app| {
            logging::init(&app.path().app_log_dir()?, &app.package_info().version.to_string());
            if trace::on() {
                trace::start();
            }
            let handle = app.handle().clone();
            let askpass = {
                let handle = handle.clone();
                askpass::AskpassServer::start(move |id, prompt| {
                    let secret = askpass::is_secret(&prompt);
                    emit(&handle, AppEvent::Askpass { id, prompt, secret });
                })
            };
            let askpass = match askpass {
                Ok(server) => {
                    ide_vcs::set_askpass_env(server.env());
                    Some(server)
                }
                Err(e) => {
                    tracing::warn!("askpass unavailable: {e}");
                    None
                }
            };
            {
                let handle = handle.clone();
                ide_vcs::set_git_command_observer(
                    "GITFUSSEL_GIT_COMMAND_ID",
                    Arc::new(move |id, success, stderr| {
                        emit(&handle, AppEvent::GitCommand { id, success, stderr: stderr.to_owned() });
                    }),
                );
            }
            let config_dir = app.path().app_config_dir()?;
            let data_dir = app.path().app_data_dir()?;
            app.manage(AppState::new(&config_dir, data_dir, askpass));
            if trace::on() {
                tracing::info!("setup done");
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn export_bindings() {
        super::export_bindings(&super::specta_builder());
    }
}
