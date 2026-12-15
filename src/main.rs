#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod config;
mod generator;

use cli::{CliAction, HELP_TEXT, parse_args, run_generate};
use generator::{GeneratedPassword, PasswordOptions, generate};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::error::Error;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

const UI_HTML: &str = include_str!("ui.html");
const MAX_HISTORY: usize = 15;

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
enum IpcCommand {
    Init,
    Generate {
        options: PasswordOptions,
        #[serde(default)]
        record_previous: bool,
    },
    Copy {
        text: String,
        #[serde(default)]
        source: Option<String>,
    },
    ClearHistory,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryEntry {
    value: String,
    length: usize,
    entropy_bits: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InitPayload {
    options: PasswordOptions,
    password: GeneratedPassword,
    history: Vec<HistoryEntry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratePayload {
    password: GeneratedPassword,
    history: Vec<HistoryEntry>,
}

#[derive(Default)]
struct AppState {
    current: Option<GeneratedPassword>,
    history: VecDeque<HistoryEntry>,
}

impl AppState {
    fn push_history(&mut self, pw: &GeneratedPassword) {
        if self.history.front().is_some_and(|e| e.value == pw.value) {
            return;
        }
        self.history.push_front(HistoryEntry {
            value: pw.value.clone(),
            length: pw.value.len(),
            entropy_bits: pw.entropy_bits,
        });
        while self.history.len() > MAX_HISTORY {
            self.history.pop_back();
        }
    }

    fn history_vec(&self) -> Vec<HistoryEntry> {
        self.history
            .iter()
            .map(|e| HistoryEntry {
                value: e.value.clone(),
                length: e.length,
                entropy_bits: e.entropy_bits,
            })
            .collect()
    }
}

enum UserEvent {
    EvalJs(String),
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: Attaching to parent console is safe when invoked from a terminal;
    // failure simply means no parent console exists.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn set_app_user_model_id() {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let id: Vec<u16> = "Passgen.App\0".encode_utf16().collect();
    // SAFETY: `id` is a valid null-terminated UTF-16 string.
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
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
    // Windows 10 1903/1909 used undocumented attribute 19 before 20 was standardized.
    let win10_dark_attr: u32 = 19;

    // SAFETY: `hwnd` is a valid top-level HWND owned by `window`, each DWM attribute pointer
    // points to a stack variable of matching size, and resource ID 1 is embedded by `build.rs`.
    unsafe {
        let hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark_mode).cast(),
            u32::try_from(size_of::<i32>()).unwrap_or(4),
        );
        if hr != 0 {
            let _ = DwmSetWindowAttribute(
                hwnd,
                win10_dark_attr,
                (&raw const dark_mode).cast(),
                u32::try_from(size_of::<i32>()).unwrap_or(4),
            );
        }
        // Windows 11 caption/border tinting; safely ignored on Windows 10.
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

fn handle_ipc(raw: &str, state: &Arc<Mutex<AppState>>) -> Option<String> {
    let cmd: IpcCommand = serde_json::from_str(raw).ok()?;
    match cmd {
        IpcCommand::Init => {
            let options = config::load();
            let password = generate(options).ok()?;
            let history = {
                let mut guard = state.lock().ok()?;
                guard.current = Some(password.clone());
                guard.history_vec()
            };
            let payload = InitPayload {
                options,
                password,
                history,
            };
            let json = serde_json::to_string(&payload).ok()?;
            Some(format!("window.__onInit({json});"))
        }
        IpcCommand::Generate {
            options,
            record_previous,
        } => {
            config::save(options);
            let password = generate(options).ok()?;
            let history = {
                let mut guard = state.lock().ok()?;
                if record_previous && let Some(prev) = guard.current.clone() {
                    guard.push_history(&prev);
                }
                guard.current = Some(password.clone());
                guard.history_vec()
            };
            let payload = GeneratePayload { password, history };
            let json = serde_json::to_string(&payload).ok()?;
            Some(format!("window.__onGenerated({json});"))
        }
        IpcCommand::Copy { text, source } => {
            let ok = arboard::Clipboard::new()
                .and_then(|mut cb| cb.set_text(text))
                .is_ok();
            let src_json = serde_json::to_string(&source).ok()?;
            Some(format!("window.__onCopied({ok}, {src_json});"))
        }
        IpcCommand::ClearHistory => {
            if let Ok(mut guard) = state.lock() {
                guard.history.clear();
            }
            Some("window.__onHistory([]);".to_owned())
        }
    }
}

fn run_gui() -> Result<(), Box<dyn Error>> {
    #[cfg(windows)]
    set_app_user_model_id();

    let state = Arc::new(Mutex::new(AppState::default()));
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Passgen")
        .with_inner_size(LogicalSize::new(456.0, 648.0))
        .with_min_inner_size(LogicalSize::new(420.0, 560.0))
        .with_resizable(true)
        .with_maximizable(false)
        .build(&event_loop)?;

    #[cfg(windows)]
    apply_windows_dark_chrome(&window);

    let webview = WebViewBuilder::new()
        .with_html(UI_HTML)
        .with_background_color((9, 9, 10, 255))
        .with_ipc_handler(move |req| {
            if let Some(script) = handle_ipc(req.body(), &state) {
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        #[cfg(windows)]
        attach_parent_console();

        let base = config::load();
        match parse_args(args, base) {
            Ok(CliAction::PrintHelp) => {
                println!("{HELP_TEXT}");
                return ExitCode::SUCCESS;
            }
            Ok(CliAction::Generate {
                options,
                count,
                copy,
            }) => match run_generate(options, count, copy) {
                Ok(lines) => {
                    for line in lines {
                        println!("{line}");
                    }
                    return ExitCode::SUCCESS;
                }
                Err(err) => {
                    eprintln!("passgen: {err}");
                    return ExitCode::FAILURE;
                }
            },
            Ok(CliAction::LaunchGui) => {}
            Err(err) => {
                eprintln!("passgen: {}\nRun 'passgen --help' for usage.", err.0);
                return ExitCode::FAILURE;
            }
        }
    }

    match run_gui() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("passgen: {err}");
            ExitCode::FAILURE
        }
    }
}
