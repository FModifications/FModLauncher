mod artwork;
mod auth;
mod content;
mod game;
mod startup;
mod state;
mod updates;
mod window;

use tauri::Manager;

pub fn run() {
    let app = tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("artwork", artwork::serve)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(game::GameState::default())
        .manage(content::DownloadState::default())
        .manage(updates::UpdateState::default())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let Some(instance) = state::lock_instance(&data_dir)? else {
                app.handle().exit(0);
                return Ok(());
            };

            app.manage(instance);
            let state = state::AppState::new(data_dir, app.handle().clone())
                .map_err(std::io::Error::other)?;
            app.manage(state);
            app.manage(artwork::Artwork::new()?);

            for window in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app.handle(), window)?.build()?;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            startup::startup,
            window::finish_startup,
            window::window_action,
            window::open_external,
            state::get_settings,
            state::save_settings,
            auth::get_status,
            auth::browser::login_browser,
            auth::cancel_login,
            auth::logout,
            auth::get_account,
            auth::get_shop,
            auth::get_store,
            auth::start_checkout,
            auth::get_checkout,
            auth::open_checkout,
            auth::get_quests,
            auth::get_leaderboard,
            auth::get_arena_leaderboard,
            auth::get_friends,
            auth::update_friend,
            auth::send_presence,
            auth::get_news,
            auth::get_servers,
            updates::check_updates,
            updates::install_update,
            game::choose_game_folder,
            game::validate_installation,
            content::verify_installation,
            content::start_download,
            content::pause_download,
            content::download_status,
            game::launch_game,
            game::stop_game,
            game::game_status,
            game::integrity::memory_integrity,
        ])
        .build(tauri::generate_context!())
        .expect("Could not start FMod Launcher");

    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            game::cleanup(&app.state::<game::GameState>());
        }
    });
}
