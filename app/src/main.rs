#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checker;
// Shared with Relay: UI sounds synthesized in memory.
mod generator;
#[cfg(test)]
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]
mod headless_tests;
#[allow(clippy::all, clippy::pedantic, clippy::nursery, unsafe_code, warnings)]
mod sfx;
mod storage;
#[cfg(windows)]
mod win_app;

// Shared with Relay (same GitHub release flow); kept byte-for-byte close, so the strict lints are relaxed here.
#[cfg(windows)]
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    unsafe_code,
    warnings
)]
mod updater;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    warnings
)]
mod ui_gen {
    slint::include_modules!();
}

use generator::{
    GeneratedPassword, GeneratorMode, PasswordOptions, Separator, Strength, generate,
    generate_batch,
};
use slint::{ComponentHandle, ModelRc, PhysicalPosition, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::error::Error;
use std::rc::Rc;
use std::time::Duration;
use ui_gen::{BulkRow, ChangeRow, CharCell, Fx, HistoryRow, MainWindow};

const MAX_HISTORY: usize = 50;

#[derive(Debug, Clone)]
struct BatchItem {
    pw: GeneratedPassword,
    copied: bool,
}

#[derive(Debug, Clone)]
struct HistoryItem {
    value: String,
    entropy_bits: u32,
    timestamp: String,
    copied: bool,
}

struct AppController {
    options: PasswordOptions,
    bulk_count: usize,
    current: Option<GeneratedPassword>,
    batch: Vec<BatchItem>,
    current_timestamp: String,
    history: VecDeque<HistoryItem>,
}

impl AppController {
    const fn new(options: PasswordOptions) -> Self {
        Self {
            options,
            bulk_count: 1,
            current: None,
            batch: Vec::new(),
            current_timestamp: String::new(),
            history: VecDeque::new(),
        }
    }

    fn push_history(&mut self, pw: &GeneratedPassword, timestamp: String) {
        if self.history.front().is_none_or(|h| h.value != pw.value) {
            self.history.push_front(HistoryItem {
                value: pw.value.clone(),
                entropy_bits: pw.entropy_bits,
                timestamp,
                copied: false,
            });
            while self.history.len() > MAX_HISTORY {
                self.history.pop_back();
            }
        }
    }

    fn regenerate(
        &mut self,
        record_previous: bool,
        timestamp: String,
    ) -> Option<GeneratedPassword> {
        if self.bulk_count > 1 {
            let items = generate_batch(self.options, self.bulk_count).ok()?;
            let first = items.first().cloned()?;
            self.batch = items
                .into_iter()
                .map(|pw| BatchItem { pw, copied: false })
                .collect();
            self.current = Some(first.clone());
            self.current_timestamp = timestamp;
            return Some(first);
        }

        let next = generate(self.options).ok()?;
        if record_previous && let Some(prev) = self.current.take() {
            let prev_ts = if self.current_timestamp.is_empty() {
                timestamp.clone()
            } else {
                self.current_timestamp.clone()
            };
            self.push_history(&prev, prev_ts);
        }
        self.batch.clear();
        self.current = Some(next.clone());
        self.current_timestamp = timestamp;
        Some(next)
    }

    fn toggle_option(&mut self, key: &str) -> bool {
        let active_charsets = usize::from(self.options.lowercase)
            + usize::from(self.options.uppercase)
            + usize::from(self.options.digits)
            + usize::from(self.options.symbols);

        match key {
            "lowercase" => {
                if self.options.lowercase && active_charsets <= 1 {
                    return false;
                }
                self.options.lowercase = !self.options.lowercase;
            }
            "uppercase" => {
                if self.options.uppercase && active_charsets <= 1 {
                    return false;
                }
                self.options.uppercase = !self.options.uppercase;
            }
            "digits" => {
                if self.options.digits && active_charsets <= 1 {
                    return false;
                }
                self.options.digits = !self.options.digits;
            }
            "symbols" => {
                if self.options.symbols && active_charsets <= 1 {
                    return false;
                }
                self.options.symbols = !self.options.symbols;
            }
            "excludeAmbiguous" => {
                self.options.exclude_ambiguous = !self.options.exclude_ambiguous;
            }
            _ => return false,
        }
        true
    }

    fn clear_history(&mut self) {
        self.history.clear();
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn format_timestamp() -> String {
    #[repr(C)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(st: *mut SystemTimeWin);
    }
    let mut st = SystemTimeWin {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&raw mut st) };
    format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
}

#[cfg(not(windows))]
fn format_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let day_secs = secs % 86_400;
    let hours = day_secs / 3_600;
    let mins = (day_secs % 3_600) / 60;
    let rem = day_secs % 60;
    format!("{hours:02}:{mins:02}:{rem:02}")
}

const fn strength_level(strength: Strength) -> i32 {
    match strength {
        Strength::Weak => 1,
        Strength::Fair => 2,
        Strength::Strong => 3,
        Strength::Maximum => 4,
    }
}

const fn strength_label(strength: Strength) -> &'static str {
    match strength {
        Strength::Weak => "Weak",
        Strength::Fair => "Fair",
        Strength::Strong => "Strong",
        Strength::Maximum => "Maximum",
    }
}

fn build_char_cells(value: &str) -> ModelRc<CharCell> {
    let cells: Vec<CharCell> = value
        .chars()
        .map(|c| {
            let kind = if c.is_ascii_digit() {
                1
            } else if c.is_ascii_alphabetic() {
                0
            } else {
                2
            };
            CharCell {
                ch: SharedString::from(c.to_string()),
                kind,
            }
        })
        .collect();
    ModelRc::new(VecModel::from(cells))
}

fn sync_history_ui(ui: &MainWindow, ctrl: &AppController) {
    let rows: Vec<HistoryRow> = ctrl
        .history
        .iter()
        .map(|h| HistoryRow {
            value: SharedString::from(h.value.as_str()),
            entropy_label: SharedString::from(format!("{} bits", h.entropy_bits)),
            timestamp: SharedString::from(h.timestamp.as_str()),
            copied: h.copied,
        })
        .collect();
    ui.set_history_count(i32::try_from(rows.len()).unwrap_or(0));
    ui.set_history_items(ModelRc::new(VecModel::from(rows)));
}

fn sync_bulk_ui(ui: &MainWindow, ctrl: &AppController) {
    let rows: Vec<BulkRow> = ctrl
        .batch
        .iter()
        .enumerate()
        .map(|(i, item)| BulkRow {
            index_label: SharedString::from(format!("{:02}", i + 1)),
            value: SharedString::from(item.pw.value.as_str()),
            copied: item.copied,
        })
        .collect();
    ui.set_bulk_items(ModelRc::new(VecModel::from(rows)));
}

fn sync_all_ui(ui: &MainWindow, ctrl: &AppController) {
    let opts = ctrl.options;
    let mode_idx = match opts.mode {
        GeneratorMode::Random => 0,
        GeneratorMode::Passphrase => 1,
        GeneratorMode::Pin => 2,
    };
    ui.set_gen_mode(mode_idx);
    ui.set_bulk_count(i32::try_from(ctrl.bulk_count).unwrap_or(1));
    ui.set_length_val(i32::try_from(opts.length).unwrap_or(16));
    ui.set_word_count(i32::try_from(opts.passphrase.word_count).unwrap_or(5));
    ui.set_pp_sep(opts.passphrase.separator.to_index());
    ui.set_pp_capitalize(opts.passphrase.capitalize);
    ui.set_pp_number(opts.passphrase.add_number);
    ui.set_pin_length(i32::try_from(opts.pin_length).unwrap_or(6));
    ui.set_opt_lower(opts.lowercase);
    ui.set_opt_digits(opts.digits);
    ui.set_opt_upper(opts.uppercase);
    ui.set_opt_symbols(opts.symbols);
    ui.set_opt_no_ambiguous(opts.exclude_ambiguous);

    if let Some(pw) = &ctrl.current {
        ui.set_password_text(SharedString::from(pw.value.as_str()));
        let colored = match opts.mode {
            GeneratorMode::Random => pw.value.len() <= 28,
            GeneratorMode::Passphrase => false,
            GeneratorMode::Pin => true,
        };
        ui.set_use_colored_chars(colored);
        if colored {
            ui.set_password_chars(build_char_cells(&pw.value));
        }
        ui.set_strength_level(strength_level(pw.strength));
        let unit = match opts.mode {
            GeneratorMode::Random => format!("{} chars", pw.value.len()),
            GeneratorMode::Passphrase => format!("{} words", opts.passphrase.word_count),
            GeneratorMode::Pin => format!("{} digits", pw.value.len()),
        };
        let sub = if ctrl.bulk_count > 1 {
            format!(
                "{} bits · {} · {} × {unit}",
                pw.entropy_bits,
                strength_label(pw.strength),
                ctrl.bulk_count
            )
        } else {
            format!(
                "{} bits · {} · {unit}",
                pw.entropy_bits,
                strength_label(pw.strength)
            )
        };
        ui.set_entropy_sub(SharedString::from(sub));
    }

    sync_bulk_ui(ui, ctrl);
    sync_history_ui(ui, ctrl);
}

fn copy_to_clipboard(text: &str) -> bool {
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text.to_owned()))
        .is_ok()
}

fn wire_titlebar_callbacks(ui: &MainWindow) {
    let uw = ui.as_weak();
    ui.on_window_drag(move |dx, dy| {
        if let Some(u) = uw.upgrade() {
            let pos = u.window().position();
            let sf = u.window().scale_factor();
            #[allow(clippy::cast_possible_truncation)]
            let nx = pos.x + (dx * sf).round() as i32;
            #[allow(clippy::cast_possible_truncation)]
            let ny = pos.y + (dy * sf).round() as i32;
            u.window().set_position(PhysicalPosition::new(nx, ny));
        }
    });

    ui.on_tab_changed(|| {
        sfx::play(sfx::Sound::Tap);
    });

    let uw = ui.as_weak();
    ui.on_window_minimize(move || {
        if let Some(u) = uw.upgrade() {
            u.window().set_minimized(true);
        }
    });

    let uw = ui.as_weak();
    ui.on_window_close(move || {
        if let Some(u) = uw.upgrade() {
            if u.global::<Fx>().get_on() {
                u.set_win_reveal(0.0);
                let uw2 = uw.clone();
                Timer::single_shot(Duration::from_millis(220), move || {
                    if let Some(u2) = uw2.upgrade() {
                        let _ = u2.hide();
                    }
                });
            } else {
                let _ = u.hide();
            }
        }
    });
}

#[allow(clippy::too_many_lines)]
fn wire_generator_callbacks(
    ui: &MainWindow,
    ctrl: &Rc<RefCell<AppController>>,
    copy_reset_timer: &Rc<Timer>,
) {
    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_mode(move |m| {
        let mode = match m {
            1 => GeneratorMode::Passphrase,
            2 => GeneratorMode::Pin,
            _ => GeneratorMode::Random,
        };
        let mut state = c.borrow_mut();
        if state.options.mode == mode {
            return;
        }
        state.options.mode = mode;
        storage::save(state.options);
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            u.set_copied_main(false);
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_bulk_count(move |n| {
        let count = match n {
            5 | 10 | 25 => usize::try_from(n).unwrap_or(1),
            _ => 1,
        };
        let mut state = c.borrow_mut();
        if state.bulk_count == count {
            return;
        }
        state.bulk_count = count;
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            u.set_copied_main(false);
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_copy_bulk_row(move |idx| {
        let Ok(index) = usize::try_from(idx) else {
            return;
        };
        let mut state = c.borrow_mut();
        let Some(pw) = state.batch.get(index).map(|b| b.pw.clone()) else {
            return;
        };
        if copy_to_clipboard(&pw.value) {
            sfx::play(sfx::Sound::Success);
            if let Some(item) = state.batch.get_mut(index) {
                item.copied = true;
            }
            state.push_history(&pw, format_timestamp());
            if let Some(u) = uw.upgrade() {
                u.set_copied_main(false);
                sync_bulk_ui(&u, &state);
                sync_history_ui(&u, &state);
            }
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    let flash = Rc::new(Timer::default());
    ui.on_regenerate(move || {
        let mut state = c.borrow_mut();
        let _ = state.regenerate(true, format_timestamp());
        if let Some(u) = uw.upgrade() {
            u.set_copied_main(false);
            sync_all_ui(&u, &state);
            sfx::play(sfx::Sound::Tap);
            if u.global::<Fx>().get_on() {
                u.set_gen_flash(true);
                let uw2 = uw.clone();
                flash.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(220),
                    move || {
                        if let Some(u) = uw2.upgrade() {
                            u.set_gen_flash(false);
                        }
                    },
                );
            }
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    let timer = Rc::clone(copy_reset_timer);
    ui.on_copy_current(move || {
        let text = {
            let state = c.borrow();
            if state.bulk_count > 1 && !state.batch.is_empty() {
                state
                    .batch
                    .iter()
                    .map(|b| b.pw.value.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                state.current.as_ref().map_or_default(|p| p.value.clone())
            }
        };
        if !text.is_empty() && copy_to_clipboard(&text) {
            if let Some(u) = uw.upgrade() {
                u.set_copied_main(true);
            }
            sfx::play(sfx::Sound::Success);
            let uw2 = uw.clone();
            timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(1400),
                move || {
                    if let Some(u) = uw2.upgrade() {
                        u.set_copied_main(false);
                    }
                },
            );
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_word_count_preset(move |w| {
        let nw = usize::try_from(w).unwrap_or(5);
        let mut state = c.borrow_mut();
        if state.options.passphrase.word_count == nw {
            return;
        }
        state.options.passphrase.word_count = nw;
        storage::save(state.options);
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_word_count_slide(move |w| {
        let nw = usize::try_from(w).unwrap_or(5);
        let mut state = c.borrow_mut();
        if state.options.passphrase.word_count == nw {
            return;
        }
        state.options.passphrase.word_count = nw;
        storage::save(state.options);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_pp_sep(move |idx| {
        let sep = Separator::from_index(idx);
        let mut state = c.borrow_mut();
        if state.options.passphrase.separator == sep {
            return;
        }
        state.options.passphrase.separator = sep;
        storage::save(state.options);
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_toggle_pp_option(move |opt| {
        let mut state = c.borrow_mut();
        match opt.as_str() {
            "capitalize" => {
                state.options.passphrase.capitalize = !state.options.passphrase.capitalize;
            }
            "number" => {
                state.options.passphrase.add_number = !state.options.passphrase.add_number;
            }
            _ => return,
        }
        storage::save(state.options);
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_pin_preset(move |d| {
        let nd = usize::try_from(d).unwrap_or(6);
        let mut state = c.borrow_mut();
        if state.options.pin_length == nd {
            return;
        }
        state.options.pin_length = nd;
        storage::save(state.options);
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_pin_slide(move |d| {
        let nd = usize::try_from(d).unwrap_or(6);
        let mut state = c.borrow_mut();
        if state.options.pin_length == nd {
            return;
        }
        state.options.pin_length = nd;
        storage::save(state.options);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_length_preset(move |len| {
        let mut state = c.borrow_mut();
        let new_len = usize::try_from(len).unwrap_or(16);
        if state.options.length == new_len {
            return;
        }
        state.options.length = new_len;
        storage::save(state.options);
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(true, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_set_length_slide(move |len| {
        let mut state = c.borrow_mut();
        let new_len = usize::try_from(len).unwrap_or(16);
        if state.options.length == new_len {
            return;
        }
        state.options.length = new_len;
        storage::save(state.options);
        let _ = state.regenerate(false, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_toggle_option(move |opt| {
        let mut state = c.borrow_mut();
        if !state.toggle_option(opt.as_str()) {
            return;
        }
        storage::save(state.options);
        sfx::play(sfx::Sound::Tap);
        let _ = state.regenerate(true, format_timestamp());
        if let Some(u) = uw.upgrade() {
            sync_all_ui(&u, &state);
        }
    });
}

fn wire_history_callbacks(
    ui: &MainWindow,
    ctrl: &Rc<RefCell<AppController>>,
    hist_reset_timer: &Rc<Timer>,
) {
    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    let timer = Rc::clone(hist_reset_timer);
    ui.on_copy_history_row(move |idx| {
        let Ok(index) = usize::try_from(idx) else {
            return;
        };
        let mut state = c.borrow_mut();
        let Some(val) = state.history.get(index).map(|h| h.value.clone()) else {
            return;
        };
        if copy_to_clipboard(&val) {
            sfx::play(sfx::Sound::Success);
            for item in &mut state.history {
                item.copied = false;
            }
            if let Some(item) = state.history.get_mut(index) {
                item.copied = true;
            }
            if let Some(u) = uw.upgrade() {
                sync_history_ui(&u, &state);
            }
            drop(state);

            let uw2 = uw.clone();
            let c2 = Rc::clone(&c);
            timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(1200),
                move || {
                    let mut st = c2.borrow_mut();
                    for item in &mut st.history {
                        item.copied = false;
                    }
                    if let Some(u) = uw2.upgrade() {
                        sync_history_ui(&u, &st);
                    }
                },
            );
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_clear_history(move || {
        let mut state = c.borrow_mut();
        state.clear_history();
        sfx::play(sfx::Sound::Tap);
        if let Some(u) = uw.upgrade() {
            sync_history_ui(&u, &state);
        }
    });
}

/// Applies and persists the Effects and Sounds switches.
fn wire_prefs(ui: &MainWindow) {
    let prefs = storage::load_prefs();
    ui.global::<Fx>().set_on(prefs.effects);
    ui.set_sounds_on(prefs.sounds);
    sfx::set_enabled(prefs.sounds);
    let weak = ui.as_weak();
    ui.on_set_effects(move |on| {
        let Some(ui) = weak.upgrade() else { return };
        ui.global::<Fx>().set_on(on);
        storage::save_prefs(storage::Prefs {
            effects: on,
            sounds: ui.get_sounds_on(),
        });
        sfx::play(sfx::Sound::Tap);
    });
    let weak = ui.as_weak();
    ui.on_set_sounds(move |on| {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_sounds_on(on);
        sfx::set_enabled(on);
        storage::save_prefs(storage::Prefs {
            effects: ui.global::<Fx>().get_on(),
            sounds: on,
        });
        sfx::play(sfx::Sound::Tap);
    });
}

fn wire_checker(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.on_check_changed(move |text| {
        let Some(ui) = weak.upgrade() else { return };
        if text.is_empty() {
            ui.set_check_level(-1);
            return;
        }
        let r = checker::check(&text);
        ui.set_check_level(r.tier.level());
        ui.set_check_tier(r.tier.label().into());
        ui.set_check_line(checker::crack_line(&r.crack_time).into());
        let rows: Vec<ChangeRow> = checker::findings(&text)
            .into_iter()
            .map(|(t, good)| ChangeRow {
                kind: 0,
                label: t.into(),
                detail: if good { "good" } else { "" }.into(),
            })
            .collect();
        ui.set_check_findings(ModelRc::new(VecModel::from(rows)));
    });
    ui.on_ui_tap(|| {
        sfx::play(sfx::Sound::Tap);
    });
}

#[cfg(windows)]
fn set_changelog(ui: &MainWindow, notes: &updater::ChangelogNotes) {
    let rows: Vec<ChangeRow> = updater::grouped_rows(&notes.simple)
        .into_iter()
        .map(|(kind, label, detail)| ChangeRow {
            kind,
            label: label.into(),
            detail: detail.into(),
        })
        .collect();
    ui.set_changelog_version(notes.version.as_str().into());
    ui.set_changelog_items(ModelRc::new(VecModel::from(rows)));
}

#[cfg(windows)]
fn spawn_update_check(tx: std::sync::mpsc::Sender<updater::UpdateEvent>, manual: bool) {
    std::thread::spawn(move || {
        let result = updater::check_latest_release();
        let _ = tx.send(updater::UpdateEvent::CheckDone { manual, result });
    });
}

/// Checks GitHub for a newer release at startup and drives the Updates tab.
#[cfg(windows)]
#[allow(clippy::too_many_lines)]
fn wire_updates(ui: &MainWindow) -> Rc<Timer> {
    use std::path::PathBuf;
    use std::sync::mpsc;
    use updater::{ReleaseInfo, UpdateEvent};

    set_changelog(ui, &updater::current_version_changelog());
    let (tx, rx) = mpsc::channel::<UpdateEvent>();
    spawn_update_check(tx.clone(), false);

    let pending: Rc<RefCell<Option<ReleaseInfo>>> = Rc::new(RefCell::new(None));
    let staged: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
    {
        let weak = ui.as_weak();
        let (pending, staged, tx) = (pending.clone(), staged.clone(), tx);
        ui.on_update_action(move || {
            let Some(ui) = weak.upgrade() else { return };
            sfx::play(sfx::Sound::Tap);
            ui.set_update_busy(true);
            if let Some(path) = staged.borrow().clone() {
                match updater::apply_staged_update_and_relaunch(&path) {
                    Ok(()) => {
                        let _ = ui.hide();
                        let _ = slint::quit_event_loop();
                    }
                    Err(e) => {
                        ui.set_update_status(e.into());
                        ui.set_update_busy(false);
                    }
                }
            } else if let Some(info) = pending.borrow().clone() {
                ui.set_update_status(format!("Downloading {}", info.tag).into());
                let tx = tx.clone();
                std::thread::spawn(move || {
                    let progress_tx = tx.clone();
                    let res = updater::download_and_stage_update(&info, move |done, total| {
                        let pct = if total == 0 {
                            0.0
                        } else {
                            done as f32 / total as f32
                        };
                        let _ = progress_tx.send(UpdateEvent::Progress {
                            pct,
                            downloaded_bytes: done,
                            total_bytes: total,
                        });
                    });
                    let _ = tx.send(UpdateEvent::DownloadDone(res));
                });
            } else {
                ui.set_update_status("Checking for updates".into());
                spawn_update_check(tx.clone(), true);
            }
        });
    }

    let weak = ui.as_weak();
    let timer = Rc::new(Timer::default());
    let tw = Rc::downgrade(&timer);
    timer.start(TimerMode::Repeated, Duration::from_millis(200), move || {
        let Some(ui) = weak.upgrade() else { return };
        // Poll fast only while a check or download runs; otherwise once a second.
        let want = Duration::from_millis(if ui.get_update_busy() { 100 } else { 1000 });
        if let Some(t) = tw.upgrade()
            && t.interval() != want
        {
            t.set_interval(want);
        }
        while let Ok(ev) = rx.try_recv() {
            match ev {
                UpdateEvent::CheckDone { manual, result } => {
                    ui.set_update_busy(false);
                    match result {
                        Ok(Some(info)) => {
                            ui.set_update_status(format!("{} is available", info.tag).into());
                            ui.set_update_action_label("Update now".into());
                            ui.set_update_can_install(true);
                            set_changelog(&ui, &info.changelog);
                            *pending.borrow_mut() = Some(info);
                        }
                        Ok(None) => {
                            ui.set_update_status("PassGen is up to date".into());
                            ui.set_update_action_label("Check again".into());
                        }
                        Err(e) => {
                            let msg = if manual {
                                e
                            } else {
                                "Could not reach GitHub".to_owned()
                            };
                            ui.set_update_status(msg.into());
                            ui.set_update_action_label("Try again".into());
                        }
                    }
                }
                UpdateEvent::Progress { pct, .. } => ui.set_update_progress(pct),
                UpdateEvent::DownloadDone(Ok(path)) => {
                    *staged.borrow_mut() = Some(path);
                    ui.set_update_progress(1.0);
                    ui.set_update_busy(false);
                    ui.set_update_status("Downloaded and verified".into());
                    ui.set_update_action_label("Restart to update".into());
                }
                UpdateEvent::DownloadDone(Err(e)) => {
                    ui.set_update_progress(0.0);
                    ui.set_update_busy(false);
                    ui.set_update_status(e.into());
                    ui.set_update_action_label("Try again".into());
                }
            }
        }
    });
    timer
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

    let ui = MainWindow::new()?;
    ui.set_version_label(SharedString::from(format!(
        "v{}",
        env!("CARGO_PKG_VERSION")
    )));

    let ctrl = Rc::new(RefCell::new(AppController::new(storage::load())));
    {
        let mut c = ctrl.borrow_mut();
        let _ = c.regenerate(false, "Just now".to_owned());
        sync_all_ui(&ui, &c);
    }

    let copy_reset_timer = Rc::new(Timer::default());
    let hist_reset_timer = Rc::new(Timer::default());
    wire_titlebar_callbacks(&ui);
    wire_generator_callbacks(&ui, &ctrl, &copy_reset_timer);
    wire_history_callbacks(&ui, &ctrl, &hist_reset_timer);
    wire_checker(&ui);
    wire_prefs(&ui);
    #[cfg(windows)]
    let _update_timer = wire_updates(&ui);

    #[cfg(windows)]
    let chrome_timer = {
        let t = Timer::default();
        t.start(TimerMode::SingleShot, Duration::from_millis(40), || {
            win_app::apply_rounded_corners_to_own_windows();
        });
        t
    };
    #[cfg(windows)]
    let _keep_chrome_timer = chrome_timer;
    #[cfg(windows)]
    let trim_timer = Timer::default();
    #[cfg(windows)]
    trim_timer.start(
        TimerMode::SingleShot,
        Duration::from_millis(1200),
        updater::trim_working_set,
    );
    sfx::warm();

    if ui.global::<Fx>().get_on() {
        ui.set_win_reveal(0.0);
        let uw = ui.as_weak();
        Timer::single_shot(Duration::from_millis(20), move || {
            if let Some(u) = uw.upgrade() {
                u.set_win_reveal(1.0);
            }
        });
    }

    ui.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_records_history_and_clears() {
        let mut ctrl = AppController::new(PasswordOptions::default());
        let first = ctrl.regenerate(false, "00:00:01".to_owned());
        assert!(first.is_some());
        assert!(ctrl.history.is_empty());

        let second = ctrl.regenerate(true, "00:00:02".to_owned());
        assert!(second.is_some());
        assert_eq!(ctrl.history.len(), 1);
        assert_eq!(
            ctrl.history.front().map(|h| h.value.as_str()),
            first.as_ref().map(|p| p.value.as_str())
        );

        ctrl.clear_history();
        assert!(ctrl.history.is_empty());
    }

    #[test]
    fn controller_prevents_disabling_last_charset() {
        let mut ctrl = AppController::new(PasswordOptions::default());
        assert!(ctrl.toggle_option("digits"));
        assert!(!ctrl.options.digits);
        assert!(!ctrl.toggle_option("lowercase"));
        assert!(ctrl.options.lowercase);
    }
}
