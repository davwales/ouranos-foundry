use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::files::SlotFiles;
use crate::{FinishedSave, SaveError};

/// A save that is ready to be written.
#[derive(Debug)]
pub(crate) struct PreparedSave {
    pub files: SlotFiles,
    pub bytes: Vec<u8>,
}

impl PreparedSave {
    pub fn write(&self) -> Result<(), SaveError> {
        self.files.write(&self.bytes)
    }
}

/// Writes saves on a thread of its own, one after the other in the order they came. Dropping it
/// waits for the last.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    shared: Arc<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    state: Mutex<State>,
    idle: Condvar,
}

#[derive(Debug, Default)]
struct State {
    queue: VecDeque<(String, Result<PreparedSave, SaveError>)>,
    /// A thread is at work. It stops when the queue is empty.
    is_working: bool,
    finished: Vec<FinishedSave>,
}

impl Writer {
    /// A save that couldn't be prepared takes its turn too, so that results come in order.
    pub fn push(&self, slot: String, save: Result<PreparedSave, SaveError>) {
        {
            let mut state = self.shared.lock();
            state.queue.push_back((slot, save));
            if state.is_working {
                return;
            }
            state.is_working = true;
        }

        let shared = Arc::clone(&self.shared);
        let worker = thread::Builder::new().name("saves".to_owned());
        if worker.spawn(move || shared.work()).is_err() {
            // The system has no thread to give. A hitch is better than no save.
            self.shared.work();
        }
    }

    pub fn wait(&self) {
        let state = self.shared.lock();
        let _idle = self
            .shared
            .idle
            .wait_while(state, |state| state.is_working)
            .unwrap_or_else(PoisonError::into_inner);
    }

    pub fn take_finished(&self) -> Vec<FinishedSave> {
        std::mem::take(&mut self.shared.lock().finished)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.wait();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        while let Some((slot, save)) = self.next() {
            let result = save.and_then(|save| save.write());
            if let Err(problem) = &result {
                // The game may be quitting, and never ask.
                log::error!("saving in the background failed: {problem}");
            }
            self.lock().finished.push(FinishedSave { slot, result });
        }
    }

    fn next(&self) -> Option<(String, Result<PreparedSave, SaveError>)> {
        let mut state = self.lock();
        let next = state.queue.pop_front();
        if next.is_none() {
            state.is_working = false;
            self.idle.notify_all();
        }
        next
    }
}
