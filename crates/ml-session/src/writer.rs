mod queue;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use ml_files::{AppState, folder_key, load_state, save_state, write_last_index};

use queue::{Queue, Write};

/// Writes the position and the app state on a thread of its own.
pub struct Writer {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    pub fn new(state_file: PathBuf) -> Self {
        let shared = Arc::new(Shared::default());
        let thread = thread::spawn({
            let shared = shared.clone();
            move || shared.write_until_closed(&state_file)
        });
        Self {
            shared,
            thread: Some(thread),
        }
    }

    pub fn save_position(&self, root: &Path, index: usize) {
        self.shared.push(Write::Position {
            key: folder_key(root),
            root: root.to_path_buf(),
            index,
        });
    }

    /// Saves only what is in `change`; the rest of the state file stays.
    pub fn save_state(&self, change: AppState) {
        self.shared.push(Write::State(change));
    }

    /// Returns a function that waits, on any thread, until no position of this
    /// folder is left to write.
    pub fn position_barrier(&self, root: &Path) -> impl FnOnce() + Send + use<> {
        let shared = self.shared.clone();
        let key = folder_key(root);
        move || shared.wait_while(|queue| queue.has_position(&key))
    }

    pub fn finish(&self) {
        self.shared.wait_while(|queue| !queue.is_done());
    }
}

/// Writes what is left first.
impl Drop for Writer {
    fn drop(&mut self) {
        self.shared.lock().close();
        self.shared.changed.notify_all();
        if let Some(thread) = self.thread.take() {
            // Panicking while dropping would end the app.
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap()
    }

    fn push(&self, write: Write) {
        self.lock().push(write);
        self.changed.notify_all();
    }

    fn wait_while(&self, condition: impl Fn(&Queue) -> bool) {
        let _queue = self
            .changed
            .wait_while(self.lock(), |queue| condition(queue))
            .unwrap();
    }

    fn write_until_closed(&self, state_file: &Path) {
        while let Some(write) = self.start_next() {
            // Failures are ignored on purpose, without a message or a log: all
            // that is lost is the last position or mode, and that is not worth
            // disturbing the user for.
            let _ = match write {
                Write::Position { root, index, .. } => write_last_index(&root, index),
                Write::State(change) => write_state(state_file, change),
            };
            self.lock().end_current();
            self.changed.notify_all();
        }
    }

    /// Waits for something to write. `None` when the writer was closed and
    /// everything is written.
    fn start_next(&self) -> Option<Write> {
        self.changed
            .wait_while(self.lock(), |queue| queue.should_wait())
            .unwrap()
            .start_next()
    }
}

/// Reads the file again, because another running app may have saved the mode of
/// another folder since. A file that cannot be read is not written, or those
/// modes would be lost.
fn write_state(file: &Path, change: AppState) -> std::io::Result<()> {
    let mut state = load_state(file)?;
    apply(&mut state, change);
    save_state(file, &state)
}

pub fn apply(state: &mut AppState, change: AppState) {
    if change.last_folder.is_some() {
        state.last_folder = change.last_folder;
    }
    state.modes.extend(change.modes);
}
