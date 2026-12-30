#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checker;
mod clip;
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
#[cfg(windows)]
#[allow(unsafe_code)]
mod single;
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
    GeneratedPassword, GeneratorError, GeneratorMode, PasswordOptions, Separator, Strength,
    generate_batch,
};
use slint::{
    ComponentHandle, Model, ModelRc, PhysicalPosition, SharedString, Timer, TimerMode, VecModel,
};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::error::Error;
use std::rc::Rc;
use std::time::Duration;
use ui_gen::{BulkRow, ChangeRow, CharCell, CharLine, Fx, HistoryRow, MainWindow};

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
    /// Shows "Copied" for a moment.
    copied: bool,
    /// Was copied at some point, so it may be in use somewhere.
    used: bool,
}

struct AppController {
    options: PasswordOptions,
    bulk_count: usize,
    current: Option<GeneratedPassword>,
    batch: Vec<BatchItem>,
    current_timestamp: String,
    history: VecDeque<HistoryItem>,
    /// Why the current rules cannot produce a password.
    error: Option<GeneratorError>,
    clip: clip::Clip,
    save_timer: Timer,
}

impl AppController {
    fn new(options: PasswordOptions) -> Self {
        Self {
            options,
            bulk_count: 1,
            current: None,
            batch: Vec::new(),
            current_timestamp: String::new(),
            history: VecDeque::new(),
            error: None,
            clip: clip::Clip::new(0),
            save_timer: Timer::default(),
        }
    }

    /// Saves settings shortly after the last change, so dragging a slider writes once.
    fn save_soon(&self) {
        let options = self.options.clone();
        self.save_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(500),
            move || {
                storage::save(&options);
            },
        );
    }

    /// Records a password once. Copying one that is already listed marks it as used.
    fn push_history(&mut self, pw: &GeneratedPassword, timestamp: String, used: bool) {
        if let Some(known) = self.history.iter_mut().find(|h| h.value == pw.value) {
            known.used |= used;
            return;
        }
        self.history.push_front(HistoryItem {
            value: pw.value.clone(),
            entropy_bits: pw.entropy_bits,
            timestamp,
            copied: false,
            used,
        });
        while self.history.len() > MAX_HISTORY {
            // Drop passwords nobody copied first; those are the safe ones to lose.
            let oldest_unused = self.history.iter().rposition(|h| !h.used);
            self.history
                .remove(oldest_unused.unwrap_or(self.history.len() - 1));
        }
    }

    fn regenerate(&mut self, record_previous: bool, timestamp: String) {
        if record_previous
            && self.bulk_count == 1
            && let Some(prev) = self.current.take()
        {
            let made_at = self.current_timestamp.clone();
            self.push_history(&prev, made_at, false);
        }
        self.batch.clear();
        match generate_batch(&self.options, self.bulk_count) {
            Ok(items) => {
                self.current = items.first().cloned();
                if self.bulk_count > 1 {
                    self.batch = items
                        .into_iter()
                        .map(|pw| BatchItem { pw, copied: false })
                        .collect();
                }
                self.error = None;
            }
            Err(e) => {
                self.current = None;
                self.error = Some(e);
            }
        }
        self.current_timestamp = timestamp;
    }

    /// Copies the current password, or the whole batch, and records it in History.
    fn copy_current(&mut self) -> bool {
        let items: Vec<GeneratedPassword> = if self.batch.is_empty() {
            self.current.iter().cloned().collect()
        } else {
            self.batch.iter().map(|b| b.pw.clone()).collect()
        };
        let values: Vec<&str> = items.iter().map(|p| p.value.as_str()).collect();
        if !self.clip.copy(&values.join("\r\n")) {
            return false;
        }
        for pw in items.iter().rev() {
            self.push_history(pw, self.current_timestamp.clone(), true);
        }
        true
    }

    /// Flips a Random option. The last character set stays on.
    fn toggle_option(&mut self, key: &str) -> bool {
        let o = &mut self.options;
        let sets_on = [o.lowercase, o.uppercase, o.digits, o.symbols]
            .into_iter()
            .filter(|&on| on)
            .count();
        let (field, is_set) = match key {
            "lowercase" => (&mut o.lowercase, true),
            "uppercase" => (&mut o.uppercase, true),
            "digits" => (&mut o.digits, true),
            "symbols" => (&mut o.symbols, true),
            "excludeAmbiguous" => (&mut o.exclude_ambiguous, false),
            "startWithLetter" => (&mut o.start_with_letter, false),
            _ => return false,
        };
        if is_set && *field && sets_on <= 1 {
            return false;
        }
        *field = !*field;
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

/// Splits a password into colored rows of at most 32 characters.
fn build_char_lines(value: &str) -> ModelRc<CharLine> {
    let cells: Vec<CharCell> = value
        .chars()
        .map(|c| CharCell {
            ch: c.to_string().into(),
            kind: if c.is_ascii_digit() {
                1
            } else if c.is_ascii_alphabetic() {
                0
            } else {
                2
            },
        })
        .collect();
    let lines: Vec<CharLine> = cells
        .chunks(32)
        .map(|row| CharLine {
            cells: ModelRc::new(VecModel::from(row.to_vec())),
        })
        .collect();
    ModelRc::new(VecModel::from(lines))
}

/// Largest size at which the password fits the well.
const fn password_font_size(chars: usize) -> f32 {
    match chars {
        0..=20 => 26.0,
        21..=26 => 22.0,
        27..=64 => 20.0,
        _ => 16.0,
    }
}

/// Updates rows in place when the count is unchanged. Replacing the model would destroy the
/// focused row, and keyboard shortcuts with it.
fn update_rows<T: Clone + PartialEq + 'static>(
    model: &ModelRc<T>,
    rows: Vec<T>,
) -> Option<ModelRc<T>> {
    if model.row_count() != rows.len() {
        return Some(ModelRc::new(VecModel::from(rows)));
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
    None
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
            used: h.used,
        })
        .collect();
    ui.set_history_count(i32::try_from(rows.len()).unwrap_or(0));
    if let Some(model) = update_rows(&ui.get_history_items(), rows) {
        ui.set_history_items(model);
    }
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
    if let Some(model) = update_rows(&ui.get_bulk_items(), rows) {
        ui.set_bulk_items(model);
    }
}

fn sync_all_ui(ui: &MainWindow, ctrl: &AppController) {
    let opts = &ctrl.options;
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

    ui.set_symbol_set(opts.symbol_set.as_str().into());
    ui.set_never_use(opts.never_use.as_str().into());
    ui.set_min_digits(i32::try_from(opts.min_digits).unwrap_or(1));
    ui.set_min_symbols(i32::try_from(opts.min_symbols).unwrap_or(1));
    ui.set_opt_start_letter(opts.start_with_letter);
    ui.set_preset(opts.matching_preset());
    let default_rules = PasswordOptions::default();
    ui.set_rules_custom(
        opts.symbol_set != default_rules.symbol_set
            || opts.never_use != default_rules.never_use
            || opts.min_digits != default_rules.min_digits
            || opts.min_symbols != default_rules.min_symbols
            || opts.start_with_letter,
    );

    ui.set_password_error(ctrl.error.map_or_default(|e| e.to_string()).into());
    if let Some(pw) = &ctrl.current {
        ui.set_password_text(pw.value.as_str().into());
        ui.set_password_lines(build_char_lines(&pw.value));
        ui.set_password_size(password_font_size(pw.value.len()));
        ui.set_strength_level(strength_level(pw.strength));
        ui.set_strength_text(strength_label(pw.strength).into());
        ui.set_entropy_sub(if opts.mode == GeneratorMode::Pin {
            format!(
                "{} bits. Only for devices that lock after wrong tries",
                pw.entropy_bits
            )
            .into()
        } else {
            format!("{} bits", pw.entropy_bits).into()
        });
    } else {
        ui.set_password_text(SharedString::default());
        ui.set_strength_level(0);
        ui.set_strength_text(SharedString::default());
        ui.set_entropy_sub(SharedString::default());
    }

    sync_bulk_ui(ui, ctrl);
    sync_history_ui(ui, ctrl);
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
            let _ = u.hide();
        }
        let _ = slint::quit_event_loop();
    });

    ui.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
}

type Shared = Rc<RefCell<AppController>>;

/// Runs a settings change; if it changed something, saves, regenerates and refreshes the UI.
fn edit_options(
    ui: &slint::Weak<MainWindow>,
    ctrl: &Shared,
    sound: bool,
    edit: impl FnOnce(&mut AppController) -> bool,
) {
    let mut state = ctrl.borrow_mut();
    if !edit(&mut state) {
        return;
    }
    state.save_soon();
    if sound {
        sfx::play(sfx::Sound::Tap);
    }
    state.regenerate(false, format_timestamp());
    if let Some(u) = ui.upgrade() {
        u.set_copied_main(false);
        sync_all_ui(&u, &state);
    }
}

fn replace<T: PartialEq>(slot: &mut T, value: T) -> bool {
    let changed = *slot != value;
    *slot = value;
    changed
}

fn to_usize(v: i32) -> usize {
    usize::try_from(v).unwrap_or(0)
}

fn wire_option_callbacks(ui: &MainWindow, ctrl: &Shared) {
    macro_rules! wire {
        ($on:ident, $sound:expr, |$state:ident, $value:ident| $edit:expr) => {
            let (uw, c) = (ui.as_weak(), Rc::clone(ctrl));
            ui.$on(move |$value| edit_options(&uw, &c, $sound, |$state| $edit));
        };
    }
    wire!(on_set_mode, true, |s, m| replace(
        &mut s.options.mode,
        match m {
            1 => GeneratorMode::Passphrase,
            2 => GeneratorMode::Pin,
            _ => GeneratorMode::Random,
        }
    ));
    wire!(on_set_bulk_count, true, |s, n| replace(
        &mut s.bulk_count,
        to_usize(n).clamp(1, 25)
    ));
    wire!(on_set_length_preset, true, |s, v| replace(
        &mut s.options.length,
        to_usize(v)
    ));
    wire!(on_set_length_slide, false, |s, v| replace(
        &mut s.options.length,
        to_usize(v)
    ));
    wire!(on_set_word_count_preset, true, |s, v| replace(
        &mut s.options.passphrase.word_count,
        to_usize(v)
    ));
    wire!(on_set_word_count_slide, false, |s, v| replace(
        &mut s.options.passphrase.word_count,
        to_usize(v)
    ));
    wire!(on_set_pp_sep, true, |s, v| replace(
        &mut s.options.passphrase.separator,
        Separator::from_index(v)
    ));
    wire!(on_toggle_pp_option, true, |s, key| {
        let pp = &mut s.options.passphrase;
        let field = if key == "capitalize" {
            &mut pp.capitalize
        } else {
            &mut pp.add_number
        };
        *field = !*field;
        true
    });
    wire!(on_set_pin_preset, true, |s, v| replace(
        &mut s.options.pin_length,
        to_usize(v)
    ));
    wire!(on_set_pin_slide, false, |s, v| replace(
        &mut s.options.pin_length,
        to_usize(v)
    ));
    wire!(on_toggle_option, true, |s, key| s.toggle_option(&key));
    wire!(on_set_min_digits, true, |s, v| replace(
        &mut s.options.min_digits,
        to_usize(v).min(generator::MAX_MINIMUM)
    ));
    wire!(on_set_min_symbols, true, |s, v| replace(
        &mut s.options.min_symbols,
        to_usize(v).min(generator::MAX_MINIMUM)
    ));
    wire!(on_set_preset, true, |s, v| {
        s.options.apply_preset(v);
        true
    });
    // Always refresh after typing, so characters that do not count disappear from the field.
    wire!(on_edit_symbol_set, false, |s, text| {
        s.options.symbol_set = generator::clean_symbols(&text);
        true
    });
    wire!(on_edit_never_use, false, |s, text| {
        s.options.never_use = generator::clean_never_use(&text);
        true
    });
}

fn wire_generator_callbacks(ui: &MainWindow, ctrl: &Shared) {
    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_copy_bulk_row(move |idx| {
        let mut state = c.borrow_mut();
        let index = to_usize(idx);
        let Some(pw) = state.batch.get(index).map(|b| b.pw.clone()) else {
            return;
        };
        if state.clip.copy(&pw.value) {
            sfx::play(sfx::Sound::Success);
            state.batch[index].copied = true;
            state.push_history(&pw, format_timestamp(), true);
            if let Some(u) = uw.upgrade() {
                u.set_copied_main(false);
                sync_bulk_ui(&u, &state);
                sync_history_ui(&u, &state);
                sync_clip_ui(&u, &mut state);
            }
        }
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    let flash = Timer::default();
    ui.on_regenerate(move || {
        let mut state = c.borrow_mut();
        state.regenerate(true, format_timestamp());
        sfx::play(sfx::Sound::Tap);
        let Some(u) = uw.upgrade() else { return };
        u.set_copied_main(false);
        sync_all_ui(&u, &state);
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
    });

    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    let reset = Timer::default();
    ui.on_copy_current(move || {
        let mut state = c.borrow_mut();
        if !state.copy_current() {
            return;
        }
        sfx::play(sfx::Sound::Success);
        let Some(u) = uw.upgrade() else { return };
        u.set_copied_main(true);
        sync_history_ui(&u, &state);
        sync_clip_ui(&u, &mut state);
        let uw2 = uw.clone();
        reset.start(
            TimerMode::SingleShot,
            Duration::from_millis(1400),
            move || {
                if let Some(u) = uw2.upgrade() {
                    u.set_copied_main(false);
                }
            },
        );
    });
}

fn sync_clip_ui(ui: &MainWindow, state: &mut AppController) {
    let left = state.clip.tick();
    ui.set_clip_left(i32::try_from(left).unwrap_or(0));
    ui.set_clip_total(i32::try_from(state.clip.clear_after).unwrap_or(0));
}

/// Counts down to the clipboard clear and handles "Clear now".
fn wire_clipboard(ui: &MainWindow, ctrl: &Shared) -> Timer {
    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_clear_clipboard(move || {
        let mut state = c.borrow_mut();
        state.clip.clear_now();
        sfx::play(sfx::Sound::Tap);
        if let Some(u) = uw.upgrade() {
            sync_clip_ui(&u, &mut state);
        }
    });
    let uw = ui.as_weak();
    let c = Rc::clone(ctrl);
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(500), move || {
        if let Some(u) = uw.upgrade()
            && u.get_clip_left() > 0
        {
            sync_clip_ui(&u, &mut c.borrow_mut());
        }
    });
    timer
}

fn wire_history_callbacks(ui: &MainWindow, ctrl: &Shared, hist_reset_timer: &Rc<Timer>) {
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
        if state.clip.copy(&val) {
            sfx::play(sfx::Sound::Success);
            for item in &mut state.history {
                item.copied = false;
            }
            if let Some(item) = state.history.get_mut(index) {
                item.copied = true;
                item.used = true;
            }
            if let Some(u) = uw.upgrade() {
                sync_history_ui(&u, &state);
                sync_clip_ui(&u, &mut state);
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

/// Applies the saved preferences and persists every change to them.
fn wire_prefs(ui: &MainWindow, ctrl: &Shared) {
    let prefs = storage::load_prefs();
    ui.global::<Fx>().set_on(prefs.effects);
    ui.set_sounds_on(prefs.sounds);
    ui.set_pinned(prefs.always_on_top);
    ui.set_capture_hidden(prefs.hide_from_capture);
    ui.set_clip_secs(i32::try_from(prefs.clipboard_secs).unwrap_or(30));
    sfx::set_enabled(prefs.sounds);
    ctrl.borrow_mut().clip.set_clear_after(prefs.clipboard_secs);

    let weak = ui.as_weak();
    let c = Rc::clone(ctrl);
    ui.on_prefs_changed(move || {
        let Some(ui) = weak.upgrade() else { return };
        let prefs = storage::Prefs {
            effects: ui.global::<Fx>().get_on(),
            sounds: ui.get_sounds_on(),
            always_on_top: ui.get_pinned(),
            hide_from_capture: ui.get_capture_hidden(),
            clipboard_secs: u32::try_from(ui.get_clip_secs()).unwrap_or(30),
        };
        sfx::set_enabled(prefs.sounds);
        sfx::play(sfx::Sound::Tap);
        #[cfg(windows)]
        win_app::set_hidden_from_capture(prefs.hide_from_capture);
        let mut state = c.borrow_mut();
        state.clip.set_clear_after(prefs.clipboard_secs);
        sync_clip_ui(&ui, &mut state);
        storage::save_prefs(prefs);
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
        if !single::claim(single::NAME, Duration::from_secs(5)) {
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
        c.regenerate(false, format_timestamp());
        sync_all_ui(&ui, &c);
    }

    let hist_reset_timer = Rc::new(Timer::default());
    wire_titlebar_callbacks(&ui);
    wire_option_callbacks(&ui, &ctrl);
    wire_generator_callbacks(&ui, &ctrl);
    let _clip_timer = wire_clipboard(&ui, &ctrl);
    wire_history_callbacks(&ui, &ctrl, &hist_reset_timer);
    wire_checker(&ui);
    wire_prefs(&ui, &ctrl);
    #[cfg(windows)]
    let _update_timer = wire_updates(&ui);

    #[cfg(windows)]
    let chrome_timer = {
        let t = Timer::default();
        let hidden = ui.get_capture_hidden();
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(40),
            move || {
                win_app::apply_rounded_corners_to_own_windows();
                win_app::set_hidden_from_capture(hidden);
            },
        );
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

    let result = ui.run();
    let mut state = ctrl.borrow_mut();
    state.clip.clear_now();
    storage::save(&state.options);
    result?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(ctrl: &AppController) -> String {
        ctrl.current.as_ref().map_or_default(|p| p.value.clone())
    }

    #[test]
    fn controller_records_history_and_clears() {
        let mut ctrl = AppController::new(PasswordOptions::default());
        ctrl.regenerate(false, "00:00:01".to_owned());
        let first = value(&ctrl);
        assert!(ctrl.history.is_empty());

        ctrl.regenerate(true, "00:00:02".to_owned());
        assert_ne!(value(&ctrl), first);
        assert_eq!(ctrl.history.len(), 1);
        assert_eq!(ctrl.history[0].value, first);
        assert_eq!(ctrl.history[0].timestamp, "00:00:01");

        ctrl.clear_history();
        assert!(ctrl.history.is_empty());
    }

    #[test]
    fn copied_passwords_outlive_unused_ones() {
        let mut ctrl = AppController::new(PasswordOptions::default());
        ctrl.regenerate(false, String::new());
        let used = value(&ctrl);
        if let Some(pw) = ctrl.current.clone() {
            ctrl.push_history(&pw, String::new(), true);
        }
        for _ in 0..MAX_HISTORY * 2 {
            ctrl.regenerate(true, String::new());
        }
        assert_eq!(ctrl.history.len(), MAX_HISTORY);
        assert_eq!(ctrl.history.iter().filter(|h| h.value == used).count(), 1);
    }

    #[test]
    fn impossible_rules_clear_the_old_password() {
        let mut ctrl = AppController::new(PasswordOptions::default());
        ctrl.regenerate(false, String::new());
        ctrl.options.symbol_set.clear();
        ctrl.regenerate(false, String::new());
        assert!(ctrl.current.is_none() && ctrl.error.is_some());
        ctrl.options.symbols = false;
        ctrl.regenerate(false, String::new());
        assert!(ctrl.current.is_some() && ctrl.error.is_none());
    }

    #[test]
    fn controller_prevents_disabling_last_charset() {
        let mut ctrl = AppController::new(PasswordOptions::default());
        for key in ["digits", "uppercase", "symbols"] {
            assert!(ctrl.toggle_option(key));
        }
        assert!(!ctrl.toggle_option("lowercase"));
        assert!(ctrl.options.lowercase);
    }
}
