//! Renders every tab offscreen (no window) to catch layout breaks. With `PASSGEN_HEADLESS_OUT`
//! set, writes BMP screenshots there; `PASSGEN_HEADLESS_SCALE=2` makes them 2x.
use super::{AppController, MainWindow, sync_all_ui, wire_checker};
use crate::generator::{GeneratorMode, PasswordOptions};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};
use std::rc::Rc;

struct Headless(Rc<MinimalSoftwareWindow>);
impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn save_bmp(path: &std::path::Path, w: u32, h: u32, px: &[Rgb8Pixel]) {
    let stride = (w * 3).div_ceil(4) * 4;
    let mut out = Vec::new();
    out.extend_from_slice(b"BM");
    for v in [54 + stride * h, 0, 54, 40, w] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(-i32::try_from(h).unwrap_or(0)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    for _ in 0..6 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    for row in px.chunks(w as usize) {
        for p in row {
            out.extend_from_slice(&[p.b, p.g, p.r]);
        }
        out.resize(out.len() + (stride - w * 3) as usize, 0);
    }
    std::fs::write(path, out).ok();
}

#[test]
fn renders_every_tab() {
    let scale: u32 = std::env::var("PASSGEN_HEADLESS_SCALE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let (w, h) = (680 * scale, 568 * scale);
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let _ = slint::platform::set_platform(Box::new(Headless(win.clone())));
    let Ok(ui) = MainWindow::new() else { return };
    win.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: scale as f32,
    });
    win.set_size(PhysicalSize::new(w, h));
    let mut ctrl = AppController::new(PasswordOptions {
        length: 20,
        ..PasswordOptions::default()
    });
    for t in ["14:02:11", "14:02:15", "14:03:40", "14:03:52"] {
        ctrl.regenerate(true, t.to_owned());
    }
    ctrl.history[1].used = true;
    sync_all_ui(&ui, &ctrl);
    wire_checker(&ui);
    ui.set_check_text("Summer2024!".into());
    ui.set_check_reveal(true);
    ui.invoke_check_changed("Summer2024!".into());
    super::set_changelog(&ui, &crate::updater::current_version_changelog());
    ui.set_version_label(concat!("v", env!("CARGO_PKG_VERSION")).into());
    ui.set_clip_left(22);
    ui.set_update_status("PassGen is up to date".into());
    ui.set_update_busy(false);
    ui.set_update_action_label("Check again".into());
    ui.global::<super::Fx>().set_on(false);
    let _ = ui.show();
    let out = std::env::var("PASSGEN_HEADLESS_OUT").ok();
    let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
    let mut shot = |tab: i32, name: &str| {
        ui.set_active_tab(tab);
        // The first frame settles layouts that depend on text size.
        for _ in 0..2 {
            slint::platform::update_timers_and_animations();
            win.request_redraw();
            let drawn = win.draw_if_needed(|r| {
                r.render(&mut buf, w as usize);
            });
            assert!(drawn, "{name} did not render");
        }
        if let Some(dir) = &out {
            save_bmp(
                &std::path::Path::new(dir).join(format!("{name}.bmp")),
                w,
                h,
                &buf,
            );
        }
    };
    shot(0, "pg_generator");
    shot(1, "pg_history");
    shot(2, "pg_check");
    shot(3, "pg_updates");

    ui.set_rules_open(true);
    shot(0, "pg_rules");
    ui.set_rules_open(false);
    ctrl.options.symbol_set.clear();
    ctrl.regenerate(false, String::new());
    sync_all_ui(&ui, &ctrl);
    shot(0, "pg_error");
    ctrl.options = PasswordOptions::default();
    for (length, name) in [(32, "pg_len32"), (64, "pg_len64"), (128, "pg_len128")] {
        ctrl.options.length = length;
        ctrl.regenerate(false, String::new());
        sync_all_ui(&ui, &ctrl);
        shot(0, name);
    }
    ctrl.options.mode = GeneratorMode::Passphrase;
    ctrl.options.passphrase.word_count = 8;
    ctrl.regenerate(false, String::new());
    sync_all_ui(&ui, &ctrl);
    shot(0, "pg_passphrase");
    ctrl.options.mode = GeneratorMode::Pin;
    ctrl.regenerate(false, String::new());
    sync_all_ui(&ui, &ctrl);
    shot(0, "pg_pin");
    ctrl.options.mode = GeneratorMode::Random;
    ctrl.options.length = 32;
    ctrl.bulk_count = 25;
    ctrl.regenerate(false, String::new());
    sync_all_ui(&ui, &ctrl);
    shot(0, "pg_bulk");
    ctrl.bulk_count = 1;
    ctrl.regenerate(false, String::new());
    sync_all_ui(&ui, &ctrl);

    // Keyboard: shortcuts work, Tab reaches controls, Space activates, Escape closes the rules.
    let press = |key: &str| {
        for event in [
            WindowEvent::KeyPressed { text: key.into() },
            WindowEvent::KeyReleased { text: key.into() },
        ] {
            win.dispatch_event(event);
        }
    };
    let ctrl_press = |key: &str| {
        let control: slint::SharedString = slint::platform::Key::Control.into();
        win.dispatch_event(WindowEvent::KeyPressed {
            text: control.clone(),
        });
        press(key);
        win.dispatch_event(WindowEvent::KeyReleased { text: control });
    };
    let key = |k: slint::platform::Key| slint::SharedString::from(k);
    let calls = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let log = |name: &'static str| {
        let calls = calls.clone();
        move || calls.borrow_mut().push(name.to_owned())
    };
    ui.on_regenerate(log("regenerate"));
    ui.on_copy_current(log("copy"));
    let modes = calls.clone();
    ui.on_set_mode(move |m| modes.borrow_mut().push(format!("mode {m}")));
    win.dispatch_event(WindowEvent::WindowActiveChanged(true));

    ctrl_press("3");
    assert_eq!(ui.get_active_tab(), 2);
    ctrl_press("1");
    assert_eq!(ui.get_active_tab(), 0);
    press(&key(slint::platform::Key::F5));
    ctrl_press("c");
    assert_eq!(*calls.borrow(), ["regenerate", "copy"]);
    calls.borrow_mut().clear();
    for tabs in 1..35 {
        ui.set_rules_open(false);
        ui.set_active_tab(0);
        ctrl_press("1");
        for _ in 0..tabs {
            press(&key(slint::platform::Key::Tab));
        }
        press(" ");
    }
    ui.set_active_tab(0);
    ctrl_press("1");
    for expected in ["mode 0", "mode 1", "mode 2", "regenerate", "copy"] {
        assert!(
            calls.borrow().iter().any(|c| c == expected),
            "Tab and Space never reached {expected}: {:?}",
            calls.borrow()
        );
    }
    // Marking a bulk row as copied must not drop focus from it.
    ctrl.bulk_count = 5;
    ctrl.regenerate(false, String::new());
    sync_all_ui(&ui, &ctrl);
    let rows = calls.clone();
    ui.on_copy_bulk_row(move |_| rows.borrow_mut().push("row".to_owned()));
    for _ in 0..20 {
        press(&key(slint::platform::Key::Tab));
        press(" ");
        ui.set_active_tab(0);
        if calls.borrow().last().is_some_and(|c| c == "row") {
            break;
        }
    }
    assert!(calls.borrow().last().is_some_and(|c| c == "row"));
    calls.borrow_mut().clear();
    ctrl.batch[0].copied = true;
    super::sync_bulk_ui(&ui, &ctrl);
    press(&key(slint::platform::Key::F5));
    assert_eq!(*calls.borrow(), ["regenerate"]);

    ctrl_press("1");
    ui.set_rules_open(true);
    press(&key(slint::platform::Key::Escape));
    assert!(!ui.get_rules_open());
    ctrl_press("4");
    assert_eq!(ui.get_active_tab(), 3);
    assert!(ui.get_check_level() >= 0, "checker ran");
}
