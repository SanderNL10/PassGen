#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod generator;
mod storage;
#[cfg(windows)]
mod win_app;

use generator::{GeneratedPassword, PasswordOptions, generate};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::error::Error;
use std::sync::{Arc, Mutex};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{WebContext, WebViewBuilder};

const UI_HTML: &str = include_str!("../ui/app.html");
const MAX_HISTORY: usize = 50;

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
enum IpcCommand {
    Init,
    Generate {
        options: PasswordOptions,
        #[serde(default)]
        record_previous: bool,
        #[serde(default)]
        timestamp: String,
    },
    Copy {
        text: String,
        #[serde(default)]
        source: Option<String>,
    },
    ClearHistory,
    WindowDrag,
    WindowMinimize,
    WindowClose,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryEntry {
    value: String,
    length: usize,
    entropy_bits: u32,
    timestamp: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InitPayload {
    options: PasswordOptions,
    password: GeneratedPassword,
    history: Vec<HistoryEntry>,
    version: &'static str,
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
    current_timestamp: String,
    history: VecDeque<HistoryEntry>,
}

impl AppState {
    fn push_history(&mut self, pw: &GeneratedPassword, timestamp: String) {
        if self.history.front().is_some_and(|e| e.value == pw.value) {
            return;
        }
        self.history.push_front(HistoryEntry {
            value: pw.value.clone(),
            length: pw.value.len(),
            entropy_bits: pw.entropy_bits,
            timestamp,
        });
        while self.history.len() > MAX_HISTORY {
            self.history.pop_back();
        }
    }

    fn history_vec(&self) -> Vec<HistoryEntry> {
        self.history.iter().cloned().collect()
    }
}

enum UserEvent {
    EvalJs(String),
    DragWindow,
    MinimizeWindow,
    CloseWindow,
}

fn handle_ipc(raw: &str, state: &Arc<Mutex<AppState>>) -> Option<UserEvent> {
    let cmd: IpcCommand = serde_json::from_str(raw).ok()?;
    match cmd {
        IpcCommand::WindowDrag => Some(UserEvent::DragWindow),
        IpcCommand::WindowMinimize => Some(UserEvent::MinimizeWindow),
        IpcCommand::WindowClose => Some(UserEvent::CloseWindow),
        IpcCommand::Init => {
            let options = storage::load();
            let password = generate(options).ok()?;
            let history = {
                let mut guard = state.lock().ok()?;
                guard.current = Some(password.clone());
                "Just now".clone_into(&mut guard.current_timestamp);
                guard.history_vec()
            };
            let payload = InitPayload {
                options,
                password,
                history,
                version: env!("CARGO_PKG_VERSION"),
            };
            let json = serde_json::to_string(&payload).ok()?;
            Some(UserEvent::EvalJs(format!("window.__onInit({json});")))
        }
        IpcCommand::Generate {
            options,
            record_previous,
            timestamp,
        } => {
            storage::save(options);
            let password = generate(options).ok()?;
            let history = {
                let mut guard = state.lock().ok()?;
                if record_previous && let Some(prev) = guard.current.clone() {
                    let prev_ts = if guard.current_timestamp.is_empty() {
                        timestamp.clone()
                    } else {
                        guard.current_timestamp.clone()
                    };
                    guard.push_history(&prev, prev_ts);
                }
                guard.current = Some(password.clone());
                guard.current_timestamp = timestamp;
                guard.history_vec()
            };
            let payload = GeneratePayload { password, history };
            let json = serde_json::to_string(&payload).ok()?;
            Some(UserEvent::EvalJs(format!("window.__onGenerated({json});")))
        }
        IpcCommand::Copy { text, source } => {
            let ok = arboard::Clipboard::new()
                .and_then(|mut cb| cb.set_text(text))
                .is_ok();
            let src_json = serde_json::to_string(&source).ok()?;
            Some(UserEvent::EvalJs(format!(
                "window.__onCopied({ok}, {src_json});"
            )))
        }
        IpcCommand::ClearHistory => {
            if let Ok(mut guard) = state.lock() {
                guard.history.clear();
            }
            Some(UserEvent::EvalJs("window.__onHistory([]);".to_owned()))
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    #[cfg(windows)]
    {
        if std::env::args().any(|arg| arg == "--uninstall") {
            win_app::unregister_windows_app();
            return Ok(());
        }
        win_app::set_app_user_model_id();
        if let Ok(exe) = std::env::current_exe()
            && !win_app::is_dev_or_test_binary(&exe)
        {
            let _ = win_app::register_windows_app(&exe);
        }
    }

    let state = Arc::new(Mutex::new(AppState::default()));
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Passgen")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(680.0, 548.0))
        .with_min_inner_size(LogicalSize::new(620.0, 520.0))
        .with_resizable(false)
        .build(&event_loop)?;

    #[cfg(windows)]
    win_app::apply_frameless_chrome(&window);

    let mut web_context = std::env::var_os("LOCALAPPDATA")
        .map(|base| {
            std::path::PathBuf::from(base)
                .join("Passgen")
                .join("WebView2")
        })
        .map(|dir| WebContext::new(Some(dir)));

    let builder = web_context
        .as_mut()
        .map_or_else(WebViewBuilder::new, WebViewBuilder::with_web_context);

    let webview = builder
        .with_html(UI_HTML)
        .with_background_color((11, 11, 13, 255))
        .with_ipc_handler(move |req| {
            if let Some(ev) = handle_ipc(req.body(), &state) {
                let _ = proxy.send_event(ev);
            }
        })
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(UserEvent::CloseWindow) => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::DragWindow) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::MinimizeWindow) => {
                window.set_minimized(true);
            }
            Event::UserEvent(UserEvent::EvalJs(script)) => {
                let _ = webview.evaluate_script(&script);
            }
            _ => {}
        }
    });
}
