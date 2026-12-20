mod bar;
mod hotkeys;
mod locale;

use serde::Serialize;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    product: String,
    version: String,
    platform: &'static str,
    arch: &'static str,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let pkg = app.package_info();

    AppInfo {
        product: pkg.name.clone(),
        version: pkg.version.to_string(),
        platform: std::env::consts::OS,
        arch: std::env::consts::ARCH,
    }
}

/// 叫出浮条：尺寸与位置先回到横态，再显示并抢焦点，最后通知前端换排版。
///
/// 前端收到事件只改渲染，不再回调命令，免得来回打转。
fn show_bar(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = bar::apply(&win, bar::BarState::Bar);
        let _ = win.show();
        let _ = win.set_focus();
        let _ = app.emit("bar:state", "bar");
    }
}

/// 前端点按钮换形态时调这个，尺寸与位置都在 Rust 算好再写回窗口。
///
/// `content` 是前端量出的内容宽度，传一次记一次，托盘与热键唤出时接着用。
#[tauri::command]
fn set_bar_state(
    window: tauri::WebviewWindow,
    state: bar::BarState,
    content: Option<f64>,
) -> Result<(), String> {
    if let Some(length) = content {
        bar::remember(length);
    }

    bar::apply(&window, state).map_err(|err| err.to_string())
}

fn tray(app: &AppHandle, text: &locale::Tray) -> Result<(), Box<dyn std::error::Error>> {
    let region = MenuItem::with_id(app, "capture_region", text.region.as_str(), true, Some(hotkeys::REGION))?;
    let window_shot = MenuItem::with_id(app, "capture_window", text.window.as_str(), true, Some(hotkeys::WINDOW))?;
    let full = MenuItem::with_id(app, "capture_full", text.full.as_str(), true, Some(hotkeys::FULL))?;
    let scroll = MenuItem::with_id(app, "capture_scroll", text.scroll.as_str(), true, Some(hotkeys::SCROLL))?;
    let record = MenuItem::with_id(app, "capture_record", text.record.as_str(), true, Some(hotkeys::RECORD))?;
    let capture = Submenu::with_items(
        app,
        text.capture.as_str(),
        true,
        &[&region, &window_shot, &full, &scroll, &record],
    )?;

    let pin = MenuItem::with_id(app, "pin", text.pin.as_str(), true, Some(hotkeys::PIN))?;
    let album = MenuItem::with_id(app, "album", text.album.as_str(), true, Some(hotkeys::ALBUM))?;
    let models = MenuItem::with_id(app, "models", text.models.as_str(), true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", text.settings.as_str(), true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", text.quit.as_str(), true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&capture, &pin, &album, &models, &settings, &separator, &quit],
    )?;

    TrayIconBuilder::with_id("turtle")
        .icon(tauri::include_image!("assets/tray-32.png"))
        .tooltip(text.tooltip.as_str())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quit" => app.exit(0),
            _ => show_bar(app),
        })
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_bar(icon.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

fn hotkey(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let region: Shortcut = hotkeys::REGION.parse()?;
    app.global_shortcut().register(region)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    let region: Option<Shortcut> = hotkeys::REGION.parse().ok();
                    if event.state() == ShortcutState::Pressed && Some(*shortcut) == region {
                        show_bar(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![app_info, set_bar_state])
        .setup(|app| {
            let handle = app.handle().clone();
            let text = locale::tray();
            tray(&handle, &text)?;
            hotkey(&handle)?;
            if let Some(win) = handle.get_webview_window("main") {
                let _ = bar::apply(&win, bar::BarState::Bar);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tauri failed to start");
}