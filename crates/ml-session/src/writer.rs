mod queue;
#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use ml_files::{
    AppState, add_elapsed, folder_key, load_state, save_state, write_atomic, write_class_settings,
    write_last_index,
};

use queue::Queue;
pub use queue::Write;

use crate::saver::Saver;

/// Writes label files, class names, class settings, the position, the time spent
/// and the app state on one thread of its own, so that no two writes of a file
/// overlap.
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

    pub fn saver(&self) -> Saver {
        Saver::new(self.shared.clone())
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
pub struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
    /// Apart from the queue, because they look at the queue when they are called.
    listeners: Mutex<Vec<Box<dyn Fn() + Send>>>,
}

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap()
    }

    pub fn push(&self, write: Write) {
        self.lock().push(write);
        self.changed.notify_all();
    }

    pub fn retry(&self) {
        self.lock().retry();
        self.changed.notify_all();
    }

    /// See `Saver::settle`.
    pub fn settle_text(&self, file_key: &str) -> bool {
        self.retry_and_wait(
            |queue| queue.retry_text(file_key),
            |queue| queue.has_text(file_key),
        )
        .unwritten_text(file_key)
        .is_none()
    }

    /// See `Saver::settle_all`.
    pub fn settle_all(&self) {
        drop(self.retry_and_wait(Queue::retry, |queue| !queue.is_done()));
    }

    /// Keeps the lock from the retry until it waits. Otherwise a write that ends
    /// in between would be done again.
    fn retry_and_wait(
        &self,
        retry: impl FnOnce(&mut Queue),
        is_busy: impl Fn(&Queue) -> bool,
    ) -> MutexGuard<'_, Queue> {
        let mut queue = self.lock();
        retry(&mut queue);
        self.changed.notify_all();
        self.changed
            .wait_while(queue, |queue| is_busy(queue) && !queue.has_ended())
            .unwrap()
    }

    /// The time in the file, which `read` gets, and what is not in there yet. The
    /// file is read without the lock, or a slow disk would hold up everyone who
    /// saves. So time could move from the queue to the file meanwhile and count
    /// twice or not at all. When any did, this starts over.
    pub fn read_elapsed(
        &self,
        folder_key: &str,
        read: impl Fn() -> io::Result<u64>,
    ) -> io::Result<u64> {
        loop {
            let started = self
                .changed
                .wait_while(self.lock(), |queue| queue.is_writing_elapsed(folder_key))
                .unwrap()
                .elapsed_started();
            let in_file = read();
            let queue = self.lock();
            if queue.elapsed_started() == started {
                return Ok(in_file?.saturating_add(queue.unwritten_elapsed(folder_key)));
            }
        }
    }

    pub fn listen(&self, listener: Box<dyn Fn() + Send>) {
        self.listeners.lock().unwrap().push(listener);
    }

    fn wait_while(&self, condition: impl Fn(&Queue) -> bool) {
        let _queue = self
            .changed
            .wait_while(self.lock(), |queue| condition(queue))
            .unwrap();
    }

    fn write_until_closed(&self, state_file: &Path) {
        while let Some(write) = self.start_next() {
            let result = match write {
                // The queue does not report failures of these three, on purpose:
                // all that is lost is the last position or mode or some of the
                // time, and that is not worth disturbing the user for.
                Write::Position { root, index, .. } => write_last_index(&root, index),
                Write::State(change) => write_state(state_file, change),
                Write::Elapsed {
                    root, milliseconds, ..
                } => add_elapsed(&root, milliseconds),
                Write::Text { file, text, .. } => match text {
                    Some(text) => write_atomic(&file, &text),
                    None => delete(&file),
                },
                Write::ClassSettings { root, settings, .. } => {
                    write_class_settings(&root, &settings)
                }
            };
            // In one lock, so that whoever waits for the end of a write sees
            // whether it failed.
            let failures_changed = self.lock().end_current(result.is_ok());
            self.changed.notify_all();
            if failures_changed {
                for listener in self.listeners.lock().unwrap().iter() {
                    listener();
                }
            }
        }
        self.lock().end();
        self.changed.notify_all();
        // A listener may hold a `Saver`, and the two would keep each other alive.
        self.listeners.lock().unwrap().clear();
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
fn write_state(file: &Path, change: AppState) -> io::Result<()> {
    let mut state = load_state(file)?;
    apply(&mut state, change);
    save_state(file, &state)
}

/// A file that is not there counts as deleted, unless its folder is gone too.
fn delete(file: &Path) -> io::Result<()> {
    let result = fs::metadata(file).and_then(|metadata| {
        // `remove_file` deletes read-only files too, but writing one fails, and
        // someone protected it.
        if metadata.permissions().readonly() {
            Err(io::ErrorKind::PermissionDenied.into())
        } else {
            fs::remove_file(file)
        }
    });
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => check_folder(file),
        result => result,
    }
}

/// Fails when the folder of a missing file is missing too. Windows also says "not
/// found" when a drive or share dropped out. Taking its files for missing ones
/// would lose what is in them once it is back.
pub fn check_folder(file: &Path) -> io::Result<()> {
    match file.parent() {
        Some(folder) => fs::metadata(folder).map(drop),
        None => Ok(()),
    }
}

pub fn apply(state: &mut AppState, change: AppState) {
    if change.last_folder.is_some() {
        state.last_folder = change.last_folder;
    }
    state.modes.extend(change.modes);
}
