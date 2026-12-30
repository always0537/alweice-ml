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

    pub fn save_state(&self, change: AppState) {
        self.shared.push(Write::State(change));
    }

    pub fn saver(&self) -> Saver {
        Saver::new(self.shared.clone())
    }

    pub fn position_barrier(&self, root: &Path) -> impl FnOnce() + Send + use<> {
        let shared = self.shared.clone();
        let key = folder_key(root);
        move || shared.wait_while(|queue| queue.has_position(&key))
    }

    pub fn finish(&self) {
        self.shared.wait_while(|queue| !queue.is_done());
    }
}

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

    pub fn settle_text(&self, file_key: &str) -> bool {
        self.retry_and_wait(
            |queue| queue.retry_text(file_key),
            |queue| queue.has_text(file_key),
        )
        .unwritten_text(file_key)
        .is_none()
    }

    pub fn settle_all(&self) {
        drop(self.retry_and_wait(Queue::retry, |queue| !queue.is_done()));
    }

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
        self.listeners.lock().unwrap().clear();
    }

    fn start_next(&self) -> Option<Write> {
        self.changed
            .wait_while(self.lock(), |queue| queue.should_wait())
            .unwrap()
            .start_next()
    }
}

fn write_state(file: &Path, change: AppState) -> io::Result<()> {
    let mut state = load_state(file)?;
    apply(&mut state, change);
    save_state(file, &state)
}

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

/// Windows also says "not found" when a drive or share dropped out, so a missing folder fails.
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
