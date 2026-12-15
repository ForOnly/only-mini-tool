mod appearance;
mod commands;
pub mod domain;
mod errors;
mod infrastructure;
mod repository;
mod services;
mod state;

use appearance::AppearanceHost;
use services::ocr::OcrService;
use services::settings_service::SettingsService;
use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let started = std::time::Instant::now();
    tauri::Builder::default()
        // 须最先注册：第二个实例启动时由它接管——聚焦已有主窗口后自行退出
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        // 可打开的外链在 capabilities 里按域名限定
        .plugin(tauri_plugin_opener::init())
        // 更新包用 tauri.conf.json 里的公钥验签；签名私钥只在发版流水线里
        .plugin(tauri_plugin_updater::Builder::new().build())
        // 只记主窗口的位置 / 尺寸 / 最大化：子窗口 label 是动态的，记了也对不上
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .with_filter(|label| label == "main")
                .build(),
        )
        .on_page_load(move |webview, payload| {
            match payload.event() {
                // 页面开始加载时窗口已就绪：新建的子窗口在此补设原生主题
                tauri::webview::PageLoadEvent::Started => {
                    appearance::apply_to_window(webview.app_handle(), webview.label());
                }
                // 模块脚本执行完、阻塞样式表加载完后才触发，可近似前端启动完成时刻
                tauri::webview::PageLoadEvent::Finished => {
                    tracing::info!(
                        "[startup] page loaded: label={} at={}ms",
                        webview.label(),
                        started.elapsed().as_millis()
                    );
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let db = infrastructure::database::Database::new(&handle)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let db_done = std::time::Instant::now();
            SettingsService::ensure_defaults(&db)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let defaults_done = std::time::Instant::now();
            let debug_enabled = SettingsService::is_debug_enabled(&db)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            infrastructure::logging::init(&handle, debug_enabled)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            tracing::info!(
                "[startup] setup: db={}ms defaults={}ms logging={}ms",
                db_done.duration_since(started).as_millis(),
                defaults_done.duration_since(db_done).as_millis(),
                defaults_done.elapsed().as_millis()
            );
            let preference = SettingsService::get_ui_theme(&db)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let os = appearance::query_os_theme();
            app.manage(AppState { db });
            app.manage(AppearanceHost::new(preference, os));
            appearance::sync(&handle, preference);

            // 上次运行遗留的 OCR 临时图（每次打开/粘贴/旋转产生一份）
            let cleanup_handle = handle.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(error) = OcrService::clear_ocr_temp(&cleanup_handle) {
                    tracing::warn!("[ocr] startup temp cleanup failed: {error}");
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_setting,
            commands::set_setting,
            commands::get_appearance,
            commands::read_app_log,
            commands::clear_app_log,
            commands::get_logs_dir,
            commands::open_logs_dir,
            commands::open_devtools,
            commands::is_installed_build,
            commands::recognize_image,
            commands::cancel_recognize,
            commands::get_ocr_settings,
            commands::save_ocr_settings,
            commands::stage_image_file,
            commands::stage_image_bytes,
            commands::save_clipboard_image,
            commands::rotate_image_orientation,
            commands::clear_ocr_temp,
            commands::list_scripts,
            commands::get_script,
            commands::create_script,
            commands::update_script,
            commands::delete_script,
            commands::rename_script,
            commands::resolve_script_env,
            commands::get_scripts_settings,
            commands::save_scripts_settings,
            commands::run_script,
            commands::cancel_script_run,
            commands::list_script_runs,
            commands::delete_script_run,
            commands::clear_script_runs,
            commands::create_scripts_venv,
            commands::create_script_venv,
            commands::list_script_venvs,
            commands::delete_script_venv,
            commands::format_script_code,
            commands::terminal_create,
            commands::terminal_attach,
            commands::terminal_detach,
            commands::terminal_write,
            commands::terminal_resize,
            commands::terminal_dispose,
            commands::terminal_list,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // 系统深浅色变化（仅原生主题为「跟随系统」的窗口会收到）
            tauri::RunEvent::WindowEvent {
                event: tauri::WindowEvent::ThemeChanged(theme),
                ..
            } => {
                appearance::on_os_theme_changed(app, theme);
            }
            // 窗口销毁：自动回收该窗口名下终端会话（覆盖子窗正常关闭与 webview 异常消亡）
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } => {
                let disposed =
                    services::terminal::TerminalRegistry::global().dispose_owned_by(&label);
                if disposed > 0 {
                    tracing::info!(
                        "[terminal] disposed {disposed} session(s) owned by window {label}"
                    );
                }
            }
            // app 退出：杀全部终端会话进程树（防 conhost/shell 残留）
            tauri::RunEvent::Exit => {
                services::terminal::TerminalRegistry::global().dispose_all();
            }
            _ => {}
        });
}
