mod appearance;
mod commands;
pub mod domain;
mod errors;
mod infrastructure;
mod repository;
mod services;
mod state;

#[cfg(test)]
mod test_support;

use appearance::AppearanceHost;
use domain::SETTING_APP_SHOW_WINDOW_NEXT_START;
use errors::AppError;
use infrastructure::autostart;
use services::ocr::{migrate_legacy_secrets, OcrHistoryService, OcrService};
use services::runtimes::RuntimeService;
use services::settings_service::SettingsService;
use state::{AppState, AutostartState};
use tauri::Manager;

/// 安装版把系统里的开机自启项对齐到设置。失败不挡启动，原因留给设置页显示。
fn sync_autostart(wanted: bool) -> Result<(), AppError> {
    let command = autostart::current_command()?;
    match (wanted, autostart::is_enabled(&command)?) {
        (true, false) => autostart::enable(&command),
        (false, true) => autostart::disable(),
        _ => Ok(()),
    }
}

/// 主窗口这次启动要不要显示：只有开机自启不显示（只建托盘图标）。
/// 安装更新后安装器按原参数重启，更新前留下的标记负责把主窗口找回来。
fn should_show_main_window(db: &infrastructure::database::Database) -> Result<bool, AppError> {
    let at_login = std::env::args_os().any(|arg| arg == autostart::AUTOSTART_ARG);
    if !at_login {
        return Ok(true);
    }
    let flagged =
        SettingsService::get(db, SETTING_APP_SHOW_WINDOW_NEXT_START)?.as_deref() == Some("true");
    if flagged {
        SettingsService::set_raw(db, SETTING_APP_SHOW_WINDOW_NEXT_START, "false")?;
    }
    Ok(flagged)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let started = std::time::Instant::now();
    tauri::Builder::default()
        // 须最先注册：第二个实例启动时由它接管——聚焦已有主窗口后自行退出
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                // 收在托盘里的窗口直接 show 回不到前台，先还原再显示
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        // 写剪贴板不靠 navigator.clipboard：那个要求调用方文档有焦点，焦点在结果浮层时主窗口复制会失败
        .plugin(tauri_plugin_clipboard_manager::init())
        // 可打开的外链在 capabilities 里按域名限定
        .plugin(tauri_plugin_opener::init())
        // 更新包用 tauri.conf.json 里的公钥验签；签名私钥只在发版流水线里
        .plugin(tauri_plugin_updater::Builder::new().build())
        // 系统通知与全局快捷键；调用在前端 platform/ 的封装里
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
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
            // 凭据库里的旧密钥条目按应用标识分开存，要赶在读走它们之前定下服务名
            infrastructure::secret_store::init(&app.config().identifier);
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
            // 旧密钥从凭据库迁进数据库，必须在 ensure_defaults 之后：schema 重置要先清过
            // 凭据库。凭据库可能整体不可用（服务停了、组策略禁用）：失败只记 warn 继续
            // 启动，用户最多重填一次密钥
            if let Err(error) = migrate_legacy_secrets(&db) {
                tracing::warn!("[ocr] legacy secret migration failed: {error}");
            }
            let preference = SettingsService::get_ui_theme(&db)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let os = appearance::query_os_theme();
            let show_main = should_show_main_window(&db)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            // 安装版默认开机自启；开发与便携版不碰系统里的自启项
            let autostart_error = if commands::is_installed_build() {
                let wanted = SettingsService::get_autostart(&db)
                    .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?
                    .unwrap_or(true);
                match sync_autostart(wanted) {
                    Ok(()) => None,
                    Err(error) => {
                        tracing::warn!("[autostart] sync failed: {error}");
                        Some(error.to_string())
                    }
                }
            } else {
                None
            };
            app.manage(AutostartState {
                startup_error: std::sync::Mutex::new(autostart_error),
            });
            // 便携版没有安装，也就没有带应用标识的快捷方式：系统不认识这个身份，它的通知会被静默丢掉
            if !commands::is_installed_build() {
                let config = app.config();
                let display_name = config
                    .product_name
                    .as_deref()
                    .unwrap_or(env!("CARGO_PKG_NAME"));
                if let Err(error) = infrastructure::notifications::register_identity(
                    &config.identifier,
                    display_name,
                ) {
                    tracing::warn!("[notifications] register identity failed: {error}");
                }
            }
            // 主窗口建成时不可见：开机自启只建托盘图标，其余启动方式在这里显示
            if show_main {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                }
            }
            // 上次运行遗留的临时脚本与已经没有历史记录的输出快照；此刻没有活动运行，清理是安全的
            if let Err(error) = services::scripts::ScriptsService::cleanup_leftovers(&handle, &db) {
                tracing::warn!("[scripts] startup leftovers cleanup failed: {error}");
            }
            // 识别历史按保留策略裁一次（条数与天数），顺带删掉记录已经没了的图片
            if let Err(error) = OcrHistoryService::prune(&handle, &db) {
                tracing::warn!("[ocr] history prune failed: {error}");
            }
            app.manage(AppState { db });
            app.manage(AppearanceHost::new(preference, os));
            appearance::sync(&handle, preference);

            // 全新库的默认运行时是按内置名字登记的、从没探测过：后台补测一轮把结果落到
            // 健康记录，坏垫片或商店占位符在设置页立刻看得到。并发测、错误只记 warn，
            // 不影响启动
            let probe_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                let runtimes = match RuntimeService::list(&probe_handle.state::<AppState>().db) {
                    Ok(runtimes) => runtimes,
                    Err(error) => {
                        tracing::warn!("[runtimes] startup probe listing failed: {error}");
                        return;
                    }
                };
                let probes: Vec<_> = runtimes
                    .iter()
                    .filter(|rt| rt.is_default && rt.last_check_ok.is_none())
                    .map(|rt| {
                        let app = probe_handle.clone();
                        let (id, language_id, program, args) = (
                            rt.id,
                            rt.language_id.clone(),
                            rt.program.clone(),
                            rt.args.clone(),
                        );
                        tokio::spawn(async move {
                            let state = app.state::<AppState>();
                            if let Err(error) = RuntimeService::test(
                                &app,
                                &state.db,
                                Some(id),
                                &language_id,
                                &program,
                                &args,
                            )
                            .await
                            {
                                // 不可用的结论已经落到健康记录；这里的错误只剩语言缺失一类
                                tracing::warn!(
                                    "[runtimes] startup probe of runtime {id} failed: {error}"
                                );
                            }
                        })
                    })
                    .collect();
                for probe in probes {
                    if let Err(error) = probe.await {
                        tracing::warn!("[runtimes] startup probe task failed: {error}");
                    }
                }
            });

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
            commands::hide_main_window,
            commands::toggle_main_window,
            commands::quit_app,
            commands::get_autostart,
            commands::set_autostart,
            commands::get_notification_state,
            commands::write_text_file,
            commands::recognize_image,
            commands::cancel_recognize,
            commands::get_ocr_settings,
            commands::save_ocr_settings,
            commands::save_ocr_engine_settings,
            commands::test_ocr_engine,
            commands::list_image_files,
            commands::stage_image_file,
            commands::stage_image_bytes,
            commands::save_clipboard_image,
            commands::rotate_image_orientation,
            commands::clear_ocr_temp,
            commands::list_ocr_history,
            commands::get_ocr_history,
            commands::delete_ocr_history,
            commands::clear_ocr_history,
            commands::begin_screenshot,
            commands::capture_screen_region,
            commands::end_screenshot,
            commands::list_scripts,
            commands::get_script,
            commands::create_script,
            commands::update_script,
            commands::delete_script,
            commands::rename_script,
            commands::set_script_pinned,
            commands::duplicate_script,
            commands::export_script,
            commands::import_script_file,
            commands::import_script_content,
            commands::resolve_script_env,
            commands::get_scripts_settings,
            commands::save_scripts_settings,
            commands::run_script,
            commands::cancel_script_run,
            commands::list_script_runs,
            commands::get_script_run_output,
            commands::delete_script_run,
            commands::clear_script_runs,
            commands::format_script_code,
            commands::list_languages,
            commands::create_language,
            commands::update_language,
            commands::delete_language,
            commands::reset_language,
            commands::export_language,
            commands::import_language_file,
            commands::list_runtimes,
            commands::create_runtime,
            commands::update_runtime,
            commands::set_default_runtime,
            commands::delete_runtime,
            commands::probe_runtime,
            commands::detect_runtimes,
            commands::register_detected_runtimes,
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
            // app 退出：取消全部脚本运行、杀全部终端会话进程树（防 conhost/shell 残留）
            tauri::RunEvent::Exit => {
                services::scripts::runner::ScriptRunRegistry::global().cancel_all();
                services::terminal::TerminalRegistry::global().dispose_all();
            }
            _ => {}
        });
}
