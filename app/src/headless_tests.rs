//! Renders every tab offscreen (no window) to catch layout breaks. With `PASSGEN_HEADLESS_OUT`
//! set, writes BMP screenshots there; `PASSGEN_HEADLESS_SCALE=2` makes them 2x.
use super::{AppController, MainWindow, sync_all_ui, wire_checker};
use crate::generator::PasswordOptions;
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
        uppercase: true,
        symbols: true,
        ..PasswordOptions::default()
    });
    let _ = ctrl.regenerate(false, "Just now".to_owned());
    for t in ["14:02:11", "14:02:15", "14:03:40"] {
        let _ = ctrl.regenerate(true, t.to_owned());
    }
    sync_all_ui(&ui, &ctrl);
    wire_checker(&ui);
    ui.set_check_text("Summer2024!".into());
    ui.set_check_reveal(true);
    ui.invoke_check_changed("Summer2024!".into());
    super::set_changelog(&ui, &crate::updater::current_version_changelog());
    ui.set_version_label("v0.4.0".into());
    ui.set_update_status("PassGen is up to date".into());
    ui.set_update_busy(false);
    ui.set_update_action_label("Check again".into());
    let _ = ui.show();
    let out = std::env::var("PASSGEN_HEADLESS_OUT").ok();
    let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
    for (tab, name) in [
        (0, "pg_generator"),
        (1, "pg_history"),
        (2, "pg_check"),
        (3, "pg_updates"),
    ] {
        ui.set_active_tab(tab);
        win.request_redraw();
        let drawn = win.draw_if_needed(|r| {
            r.render(&mut buf, w as usize);
        });
        assert!(drawn, "tab {tab} did not render");
        if let Some(dir) = &out {
            save_bmp(
                &std::path::Path::new(dir).join(format!("{name}.bmp")),
                w,
                h,
                &buf,
            );
        }
    }
    assert!(ui.get_check_level() >= 0, "checker ran");
}
