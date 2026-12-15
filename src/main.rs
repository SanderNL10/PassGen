#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod generator;

use generator::{PasswordOptions, generate};
use serde::Deserialize;
use std::error::Error;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

const UI_HTML: &str = include_str!("ui.html");

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
enum IpcCommand {
    Generate { options: PasswordOptions },
    Copy { text: String },
}

enum UserEvent {
    EvalJs(String),
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn apply_windows_dark_chrome(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::{
        Graphics::Dwm::{
            DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
            DwmSetWindowAttribute,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW,
            WM_SETICON,
        },
    };

    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    let dark_mode: i32 = 1;
    // COLORREF is 0x00BBGGRR: #09090a -> 0x000a0909, border #222225 -> 0x00252222.
    let caption_color: u32 = 0x000a_0909;
    let border_color: u32 = 0x0025_2222;

    // SAFETY: `hwnd` is a valid top-level HWND owned by `window`, each DWM attribute pointer
    // points to a stack variable of matching size, and resource ID 1 is embedded by `build.rs`.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark_mode).cast(),
            u32::try_from(size_of::<i32>()).unwrap_or(4),
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR as u32,
            (&raw const caption_color).cast(),
            u32::try_from(size_of::<u32>()).unwrap_or(4),
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&raw const border_color).cast(),
            u32::try_from(size_of::<u32>()).unwrap_or(4),
        );

        let hinstance = GetModuleHandleW(std::ptr::null());
        let icon_resource = std::ptr::without_provenance::<u16>(1);
        let icon_small = LoadImageW(hinstance, icon_resource, IMAGE_ICON, 16, 16, LR_SHARED);
        if !icon_small.is_null() {
            let _ = SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon_small as isize);
        }
        let icon_big = LoadImageW(
            hinstance,
            icon_resource,
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        );
        if !icon_big.is_null() {
            let _ = SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon_big as isize);
        }
    }
}

fn handle_ipc(raw: &str) -> Option<String> {
    let cmd: IpcCommand = serde_json::from_str(raw).ok()?;
    match cmd {
        IpcCommand::Generate { options } => {
            let generated = generate(options).ok()?;
            let json = serde_json::to_string(&generated).ok()?;
            Some(format!("window.__onGenerated({json});"))
        }
        IpcCommand::Copy { text } => {
            let ok = arboard::Clipboard::new()
                .and_then(|mut cb| cb.set_text(text))
                .is_ok();
            Some(format!("window.__onCopied({ok});"))
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Passgen")
        .with_inner_size(LogicalSize::new(432.0, 544.0))
        .with_resizable(false)
        .with_maximizable(false)
        .build(&event_loop)?;

    #[cfg(windows)]
    apply_windows_dark_chrome(&window);

    let webview = WebViewBuilder::new()
        .with_html(UI_HTML)
        .with_background_color((9, 9, 10, 255))
        .with_ipc_handler(move |req| {
            if let Some(script) = handle_ipc(req.body()) {
                let _ = proxy.send_event(UserEvent::EvalJs(script));
            }
        })
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::EvalJs(script)) => {
                let _ = webview.evaluate_script(&script);
            }
            _ => {}
        }
    });
}
