//! Tasks: their launch, progress (bytes written, time elapsed), abort.

use super::*;

/// The running task.
#[derive(Default)]
pub(super) struct TaskState {
    /// its context, and its thread when it runs without the device (the
    /// tasks on the device run on the device thread)
    pub(super) worker: Option<(Option<std::thread::JoinHandle<()>>, Context)>,
    pub(super) transfer: Option<Transfer>,
    /// the task computes the sizes
    pub(super) sizing: bool,
}

/// Bytes written to the device during an import, and since when.
pub(super) struct Transfer {
    start: Instant,
    /// bytes expected for the whole import
    total: u64,
    /// `Context::progress()` when the import started
    base: u64,
}

/// `12.3 MB / 85.0 MB · 72.7 MB left · 3 min 20 s`: measured, not
/// estimated (the writes pause during the audio conversions).
pub(crate) fn transfer_text(done: u64, total: u64, elapsed: Duration) -> String {
    let done = done.min(total);
    trf(
        "{} / {} · {} left · {}",
        &[
            &crate::i18n::size(done),
            &crate::i18n::size(total),
            &crate::i18n::size(total - done),
            &lunii_core::format::secs(elapsed.as_secs()),
        ],
    )
}

impl App {
    pub(super) fn launch(&self, task: Task) {
        if self.state.borrow().task.worker.is_some() {
            return;
        }
        let ctx = self.ctx();
        let device = self.device_handle();
        let audio = lunii_core::convert::audio::AudioOptions {
            normalize_volume: self.ui().get_normalize_volume(),
        };
        let handle = worker::spawn(task, device, audio, ctx.clone(), sink());
        self.state.borrow_mut().task.worker = Some((handle, ctx));
        let ui = self.ui();
        ui.set_busy(true);
        ui.set_abort_visible(true);
    }

    /// Bytes written by the running task.
    fn task_progress(&self) -> Option<u64> {
        let st = self.state.borrow();
        st.task.worker.as_ref().map(|(_, ctx)| ctx.progress())
    }

    /// Asks the running task to stop: `false` without one.
    pub(super) fn request_abort(&self) -> bool {
        match self.state.borrow().task.worker.as_ref() {
            Some((_, ctx)) => {
                ctx.request_abort();
                true
            }
            None => false,
        }
    }

    pub(super) fn start_transfer(self: &Rc<Self>, total: u64) {
        let Some(base) = self.task_progress() else {
            return;
        };
        if total == 0 {
            return;
        }
        // the total known so far, updated (podcast episodes)
        if let Some(transfer) = self.state.borrow_mut().task.transfer.as_mut() {
            transfer.total = total;
            return;
        }
        self.state.borrow_mut().task.transfer = Some(Transfer {
            start: Instant::now(),
            total,
            base,
        });
        self.update_transfer();
        let w = Rc::downgrade(self);
        self.transfer_timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(1),
            move || {
                if let Some(app) = w.upgrade() {
                    app.update_transfer();
                }
            },
        );
    }

    pub(super) fn update_transfer(&self) {
        let Some(written) = self.task_progress() else {
            return;
        };
        let text = {
            let st = self.state.borrow();
            let Some(transfer) = st.task.transfer.as_ref() else {
                return;
            };
            transfer_text(
                written.saturating_sub(transfer.base),
                transfer.total,
                transfer.start.elapsed(),
            )
        };
        self.ui().set_transfer_text(text.into());
    }

    pub(super) fn stop_transfer(&self) {
        self.transfer_timer.stop();
        self.state.borrow_mut().task.transfer = None;
        self.ui().set_transfer_text("".into());
    }

    pub(super) fn abort(&self) {
        if self.request_abort() {
            self.status(&tr("Abort requested, please wait..."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer() {
        // the catalog is shared by the tests: French for all of them
        assert!(crate::i18n::init("fr"));
        let mb = 1024 * 1024;
        assert_eq!(
            transfer_text(12 * mb, 85 * mb, Duration::from_secs(200)),
            "12,0 Mo / 85,0 Mo · reste 73,0 Mo · 3 min 20 s"
        );
        // more written than expected (index files...): nothing left
        assert_eq!(
            transfer_text(90 * mb, 85 * mb, Duration::from_secs(5)),
            "85,0 Mo / 85,0 Mo · reste 0,0 Mo · 5 s"
        );
    }
}
