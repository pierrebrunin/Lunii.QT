//! Development tool: renders the main screens to PNG files without a display
//! (software renderer). Built with `--features screenshot`, run with
//! `LUNII_SCREENSHOT=<output dir>` and `LUNII_DEVICES=<fake device>`. The
//! configuration is a new temporary directory, unless `LUNII_CFG_DIR` is set.
//! `LUNII_SHOT_SIZE=500x400`: another window size (the smallest one: the
//! interface with its text enlarged).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slint::Rgb8Pixel;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{EventLoopProxy, Platform, PlatformError, WindowAdapter};
use slint::{ComponentHandle, Model, PhysicalSize};

use crate::app::App;
use crate::i18n::{tr, trf};
use crate::{DialogKind, MainWindow};

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

thread_local! {
    static WINDOWS: RefCell<Vec<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(Vec::new()) };
}

struct ShotPlatform {
    queue: Queue,
    start: Instant,
}

struct Proxy(Queue);

impl EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

impl Platform for ShotPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        WINDOWS.with(|ws| ws.borrow_mut().push(w.clone()));
        Ok(w)
    }
    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Proxy(self.queue.clone())))
    }
}

/// Processes queued events and timers for `ms` milliseconds.
fn pump(queue: &Queue, ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        let events: Vec<_> = std::mem::take(&mut *queue.lock().unwrap());
        for e in events {
            e();
        }
        slint::platform::update_timers_and_animations();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn render(window: usize, path: &Path) {
    WINDOWS.with(|ws| {
        let w = ws.borrow()[window].clone();
        w.request_redraw();
        let size = w.size();
        let mut buffer = vec![Rgb8Pixel::default(); (size.width * size.height) as usize];
        w.draw_if_needed(|renderer| {
            renderer.render(&mut buffer, size.width as usize);
        });
        let raw: Vec<u8> = buffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::RgbImage::from_raw(size.width, size.height, raw)
            .unwrap()
            .save(path)
            .unwrap();
        println!("{}", path.display());
    });
}

/// Vertical center of a row of the story list (main window, 1000x650).
fn row_center(row: usize) -> f32 {
    124.0 + 26.0 * row as f32
}

/// Mouse press at `from`, moved to `to` (in steps), kept pressed.
fn press_move(ui: &MainWindow, from: (f32, f32), to: (f32, f32)) {
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    let window = ui.window();
    let at = |(x, y)| LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position: at(from) });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(from),
        button: PointerEventButton::Left,
    });
    for step in 1..=5 {
        let t = step as f32 / 5.0;
        let p = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        window.dispatch_event(WindowEvent::PointerMoved { position: at(p) });
    }
}

fn release(ui: &MainWindow, at: (f32, f32)) {
    use slint::platform::{PointerEventButton, WindowEvent};
    ui.window().dispatch_event(WindowEvent::PointerReleased {
        position: slint::LogicalPosition::new(at.0, at.1),
        button: PointerEventButton::Left,
    });
}

/// Right button pressed and released at `at`.
fn right_click(ui: &MainWindow, at: (f32, f32)) {
    click(ui, at, slint::platform::PointerEventButton::Right);
}

/// `button` pressed and released at `at`.
fn click(ui: &MainWindow, at: (f32, f32), button: slint::platform::PointerEventButton) {
    use slint::platform::WindowEvent;
    let window = ui.window();
    let position = slint::LogicalPosition::new(at.0, at.1);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// A key pressed and released (`Key::…` or a character).
fn press_key(ui: &MainWindow, text: impl Into<slint::SharedString>) {
    use slint::platform::WindowEvent;
    let text = text.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

/// Escape: the popup shown closed.
fn close_popup(ui: &MainWindow) {
    press_key(ui, slint::platform::Key::Escape);
}

/// Mouse press at `from`, moved to `to`, released there.
fn drag(ui: &MainWindow, from: (f32, f32), to: (f32, f32)) {
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    let window = ui.window();
    let at = |(x, y)| LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: at(from) });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(from),
        button,
    });
    window.dispatch_event(WindowEvent::PointerMoved { position: at(to) });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: at(to),
        button,
    });
}

pub fn run(out: PathBuf) -> anyhow::Result<()> {
    let queue: Queue = Arc::default();
    slint::platform::set_platform(Box::new(ShotPlatform {
        queue: queue.clone(),
        start: Instant::now(),
    }))
    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    std::fs::create_dir_all(&out)?;
    // settings and followed podcasts of a run of its own, unless one is given:
    // the real ones are left alone
    let temp_cfg = std::env::var_os("LUNII_CFG_DIR")
        .is_none()
        .then(|| std::env::temp_dir().join(format!("lunii-screenshot-{}", std::process::id())));
    if let Some(cfg) = &temp_cfg {
        let _ = std::fs::remove_dir_all(cfg);
        std::fs::create_dir_all(cfg)?;
        lunii_core::constants::set_cfg_dir(cfg);
    }

    let ui = MainWindow::new()?;
    let lang = crate::i18n::apply_language();
    let (width, height) = std::env::var("LUNII_SHOT_SIZE")
        .ok()
        .and_then(|size| {
            let (w, h) = size.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1000, 650));
    ui.window().set_size(PhysicalSize::new(width, height));
    let app = App::new(&ui);
    ui.show()?;
    app.start();
    // the usual path, not the one of the (temporary) configuration directory
    ui.set_log_file_path("~/.lunii/logs/lunii.log".into());
    // search in progress: the waiting indicator
    pump(&queue, 0);
    render(0, &out.join(format!("{lang}-00-searching.png")));
    pump(&queue, 300);
    if ui.get_device_index() < 0 && app_devices(&ui) > 0 {
        ui.set_device_index(0);
        app.select_device(0);
    }
    pump(&queue, 500);
    let shot = |name: &str| out.join(format!("{lang}-{name}.png"));
    render(0, &shot("01-main"));

    app.row_pointer(0, false, false, false);
    pump(&queue, 500);
    render(0, &shot("02-details"));

    // panel edge dragged 150 px to the left: a wider panel
    let ratio = ui.get_details_ratio();
    // the handle: left of the panel (as `details-shown-width` in main.slint)
    let window = ui.window().size().to_logical(ui.window().scale_factor());
    let panel = (window.width * ratio).clamp(280.0, (window.width - 420.0).max(280.0));
    let x = window.width - 6.0 - panel - 3.0;
    drag(&ui, (x, 350.0), (x - 150.0, 350.0));
    pump(&queue, 100);
    render(0, &shot("02-details-wide"));
    // album of a podcast: its first episode dragged after the second one
    if ui.get_album_podcast() && ui.get_album_rows().row_count() >= 2 {
        press_move(&ui, (700.0, 96.0), (700.0, 134.0));
        release(&ui, (700.0, 134.0));
        pump(&queue, 100);
        render(0, &shot("02-podcast-album-moved"));
        ui.invoke_album_revert();
    }
    ui.set_details_ratio(ratio);

    // the keyboard focus in the filter (the story greyed): Delete is its
    // own, the story is not removed
    click(
        &ui,
        (600.0, 61.0),
        slint::platform::PointerEventButton::Left,
    );
    press_key(&ui, slint::platform::Key::Delete);
    pump(&queue, 100);
    render(0, &shot("02-focus-filter"));
    // back on the list: Delete asks to remove the story
    click(
        &ui,
        (200.0, row_center(0)),
        slint::platform::PointerEventButton::Left,
    );
    press_key(&ui, slint::platform::Key::Delete);
    pump(&queue, 100);
    render(0, &shot("02-focus-list-delete"));
    ui.set_dialog(DialogKind::None);
    pump(&queue, 100);

    app.row_pointer(2, true, false, false);
    pump(&queue, 200);
    render(0, &shot("03-multi-selection"));

    // the 2 selected stories dragged after the 4th one: drop point shown,
    // then dropped
    if ui.get_rows().row_count() >= 4 {
        let (from, to) = (row_center(0), row_center(3) + 8.0);
        press_move(&ui, (200.0, from), (200.0, to));
        pump(&queue, 100);
        render(0, &shot("03-drag"));
        release(&ui, (200.0, to));
        pump(&queue, 300);
        render(0, &shot("03-dropped"));
    }

    // right click on a row: its context menu
    right_click(&ui, (200.0, row_center(1)));
    pump(&queue, 200);
    render(0, &shot("03-context-menu"));
    close_popup(&ui);
    pump(&queue, 100);

    ui.set_filter("studio".into());
    ui.invoke_filter_edited();
    pump(&queue, 200);
    render(0, &shot("04-filter"));
    ui.set_filter("".into());
    ui.invoke_filter_edited();

    ui.set_show_size(true);
    ui.set_show_nm(true);
    app.action(crate::Action::ShowSize);
    pump(&queue, 800);
    render(0, &shot("05-sizes"));

    app.row_pointer(1, false, false, false);
    app.action(crate::Action::Remove);
    pump(&queue, 200);
    render(0, &shot("06-confirm-remove"));
    ui.set_dialog(DialogKind::None);

    app.action(crate::Action::NightModeSettings);
    pump(&queue, 200);
    render(0, &shot("07-night-mode"));
    ui.set_dialog(DialogKind::None);

    // "Unfollow" of a podcast whose album is on the device
    ui.set_confirm_message(
        format!(
            "{}- {}\n{}",
            trf("'{}' is on the device :\n", &["Podcast"]),
            "Podcast",
            tr("\nRemove it from the device too ?")
        )
        .into(),
    );
    ui.set_dialog(DialogKind::UnfollowPodcast);
    pump(&queue, 200);
    render(0, &shot("06-unfollow-podcast"));
    ui.set_dialog(DialogKind::None);

    app.action(crate::Action::About);
    pump(&queue, 200);
    render(0, &shot("08-about"));
    ui.set_dialog(DialogKind::None);

    app.action(crate::Action::DeviceInfo);
    pump(&queue, 200);
    render(0, &shot("08-device-info"));
    ui.set_dialog(DialogKind::None);

    app.action(crate::Action::GetFirmware);
    pump(&queue, 200);
    render(0, &shot("09-login"));
    ui.set_dialog(DialogKind::None);

    app.show_log();
    pump(&queue, 300);
    render(0, &shot("10-log"));

    // lost stories search (Device / Lost stories / Find): its log,
    // in a taller panel
    let log_height = ui.get_log_height();
    let details = ui.get_show_details();
    ui.set_show_details(false);
    ui.set_log_height(320.0);
    app.action(crate::Action::FindLost);
    let end = Instant::now() + Duration::from_secs(30);
    pump(&queue, 100);
    while ui.get_busy() && Instant::now() < end {
        pump(&queue, 100);
    }
    pump(&queue, 200);
    render(0, &shot("10-lost-stories"));
    ui.set_log_height(log_height);
    ui.set_show_details(details);

    // a long task: progress bars
    app.row_pointer(0, false, false, false);
    app.action(crate::Action::Hide);
    pump(&queue, 300);
    render(0, &shot("11-hidden-story"));

    // progress area layout (events as sent by a running task)
    ui.set_busy(true);
    ui.set_abort_visible(true);
    app.handle_event(crate::worker::Event::Total(1, 3));
    app.handle_event(crate::worker::Event::Story("1A2B3C4D".into(), 4, 10));
    app.handle_event(crate::worker::Event::File("1,234 KB/s".into(), 60, 100));
    ui.set_transfer_text(
        crate::app::transfer_text(12_897_484, 89_128_960, std::time::Duration::from_secs(200))
            .into(),
    );
    pump(&queue, 100);
    render(0, &shot("12-progress"));
    app.handle_event(crate::worker::Event::Finished);

    // Podcasts view, a followed podcast from a feed file (LUNII_SHOT_FEED)
    if let Some(feed) = std::env::var_os("LUNII_SHOT_FEED") {
        let xml = std::fs::read_to_string(feed)?;
        let url = "https://example.org/feed.xml";
        let podcast = lunii_core::podcast::parse_feed(url, &xml)?;
        // the followed podcasts are kept on the (first) device
        let root = std::env::var_os("LUNII_DEVICES")
            .and_then(|list| std::env::split_paths(&list).next())
            .ok_or_else(|| anyhow::anyhow!("LUNII_SHOT_FEED needs LUNII_DEVICES"))?;
        lunii_core::podcast::follow(&root, &podcast)?;
        app.handle_event(crate::worker::Event::Feed(
            url.into(),
            Ok(Box::new(podcast)),
        ));
        ui.set_view(1);
        ui.invoke_view_changed();
        pump(&queue, 200);
        render(0, &shot("14-podcasts"));
        let index = lunii_core::podcast::saved_podcasts(&root)
            .iter()
            .position(|p| p.feed_url == url)
            .unwrap_or(0);
        ui.invoke_podcast_select(index as i32);
        let n = ui.get_podcast_rows().row_count();
        for row in [0, 2, n - 1] {
            let index = ui.get_podcast_rows().row_data(row).unwrap().index;
            ui.invoke_podcast_toggle(index);
        }
        pump(&queue, 300);
        render(0, &shot("14-podcast-episodes"));
        // keyboard: the 4th row clicked (selected, not checked), the next one
        // reached by Down and checked by Space
        click(
            &ui,
            (500.0, 284.0),
            slint::platform::PointerEventButton::Left,
        );
        press_key(&ui, slint::platform::Key::DownArrow);
        press_key(&ui, " ");
        pump(&queue, 200);
        render(0, &shot("14-podcast-keyboard"));
        // End: the last row, scrolled into view
        press_key(&ui, slint::platform::Key::End);
        pump(&queue, 300);
        render(0, &shot("14-podcast-keyboard-end"));
        // edge of the followed podcasts dragged 100 px to the right
        let ratio = ui.get_podcast_followed_ratio();
        // the handle: right of the followed podcasts (as
        // `followed-shown-width` in podcasts.slint), in the view padded 6 px
        let view = ui
            .window()
            .size()
            .to_logical(ui.window().scale_factor())
            .width
            - 12.0;
        let followed = (view * ratio).clamp(150.0, (view - 420.0).max(150.0));
        let x = 6.0 + followed + 2.0 + 3.0;
        drag(&ui, (x, 350.0), (x + 100.0, 350.0));
        pump(&queue, 100);
        render(0, &shot("14-podcast-followed-wide"));
        ui.set_podcast_followed_ratio(ratio);
        // episodes filtered by title, then none matching
        for (filter, name) in [
            ("ium", "14-podcast-filter"),
            ("xyz", "14-podcast-filter-none"),
        ] {
            ui.set_podcast_filter(filter.into());
            ui.invoke_podcast_filter_edited();
            pump(&queue, 200);
            render(0, &shot(name));
        }
        ui.set_podcast_filter("".into());
        ui.invoke_podcast_filter_edited();

        // "+": a real search (network) of LUNII_SHOT_SEARCH, a result checked
        if let Ok(term) = std::env::var("LUNII_SHOT_SEARCH") {
            ui.invoke_podcast_add();
            pump(&queue, 200);
            render(0, &shot("16-add-podcast"));
            let wait = |queue: &Queue| {
                let end = Instant::now() + Duration::from_secs(20);
                pump(queue, 100);
                while ui.get_podcast_add_working() && Instant::now() < end {
                    pump(queue, 100);
                }
                // covers
                pump(queue, 1500);
            };
            ui.set_podcast_add_query(term.as_str().into());
            ui.invoke_podcast_add_submit();
            wait(&queue);
            render(0, &shot("16-add-podcast-results"));
            let results = ui.get_podcast_add_results();
            if let Some(i) =
                (0..results.row_count()).find(|&i| results.row_data(i).is_some_and(|r| r.available))
            {
                ui.invoke_podcast_add_choose(i as i32);
                wait(&queue);
                render(0, &shot("16-add-podcast-checked"));
                ui.invoke_podcast_add_follow();
                pump(&queue, 300);
                render(0, &shot("16-add-podcast-followed"));
            }
            // the same search, not only children's podcasts
            ui.invoke_podcast_add();
            ui.set_podcast_add_query(term.into());
            ui.set_podcast_add_kids_only(false);
            ui.invoke_podcast_add_kids_toggled();
            wait(&queue);
            render(0, &shot("16-add-podcast-all"));
            ui.set_dialog(DialogKind::None);
        }
        ui.set_view(0);
        ui.invoke_view_changed();
    }

    // real import through the UI
    if let Some(list) = std::env::var_os("LUNII_SHOT_IMPORT") {
        app.import(std::env::split_paths(&list).collect());
        let end = Instant::now() + Duration::from_secs(30);
        pump(&queue, 100);
        while ui.get_busy() && Instant::now() < end {
            pump(&queue, 100);
        }
        render(0, &shot("13-import-done"));

        // an imported album: its tracks in the details panel, edited there
        let last = ui.get_rows().row_count();
        if last > 0 {
            ui.invoke_row_pointer(last as i32 - 1, false, false, false);
            pump(&queue, 300);
            render(0, &shot("15-album-details"));
            if ui.get_album_editable() {
                ui.set_album_current(2);
                ui.invoke_album_move(-1);
                ui.invoke_album_remove();
                pump(&queue, 100);
                render(0, &shot("16-album-modified"));
                ui.invoke_album_apply();
                pump(&queue, 100);
                let end = Instant::now() + Duration::from_secs(30);
                while ui.get_busy() && Instant::now() < end {
                    pump(&queue, 100);
                }
                pump(&queue, 300);
                render(0, &shot("17-album-edited"));
            }
        }
    }

    // second device (Flam)
    if app_devices(&ui) > 1 {
        ui.set_device_index(1);
        app.select_device(1);
        pump(&queue, 300);
        render(0, &shot("14-second-device"));
    }

    // Device / Eject: a folder (LUNII_DEVICES) is not a mounted drive, the
    // device is opened again and the log tells why (once the tasks are done)
    let end = Instant::now() + Duration::from_secs(30);
    while ui.get_busy() && Instant::now() < end {
        pump(&queue, 100);
    }
    app.action(crate::Action::Eject);
    let end = Instant::now() + Duration::from_secs(10);
    pump(&queue, 100);
    while (ui.get_scanning() || !ui.get_device_ready()) && Instant::now() < end {
        pump(&queue, 100);
    }
    pump(&queue, 200);
    render(0, &shot("18-eject-failed"));

    if let Some(cfg) = temp_cfg {
        let _ = std::fs::remove_dir_all(cfg);
    }
    Ok(())
}

fn app_devices(ui: &MainWindow) -> usize {
    use slint::Model;
    ui.get_devices().row_count()
}
