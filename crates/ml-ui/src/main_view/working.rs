//! The work of the current mode in the open folder.

use std::rc::Rc;

use gpui_kit::{AnyView, App, Context, KeyContext, KeyDownEvent, Subscription, Window};
use ml_session::{Session, is_deleted_folder};

use super::{KEY_CONTEXT, MainView};
use crate::keys::{Command, Keys, key_text, without_alt_gr};
use crate::mode_view::{Desk, Work};
use crate::tool::Tool;

/// The views are kept, because the work must not be asked while this window is
/// being updated, and drawing it is an update.
pub struct Working {
    pub work: Rc<dyn Work>,
    pub right_panel: AnyView,
    pub toolbar: Option<AnyView>,
    pub filter_panel: Option<AnyView>,
    pub tool: Option<Rc<dyn Tool>>,
}

impl MainView {
    /// Drops the work so far and starts the one of the current folder and mode.
    pub(super) fn start_work(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.use_work(None, cx);
        let (Some(folder), Some(mode)) = (self.session.folder(), self.mode().cloned()) else {
            return;
        };
        if folder.images.is_empty() {
            return;
        }
        let thumbnails = self.thumbnails.entity_id();
        let desk = Desk {
            // Deleted images have no class names or other files of their own.
            root: match &self.outside {
                Some(outside) => outside.root.clone(),
                None => folder.root.clone(),
            },
            images: folder.images.clone(),
            removed: (0..folder.images.len())
                .filter(|index| {
                    self.session.is_removed(*index)
                        || self.lost_labels.contains(&(folder.opened, *index))
                })
                .collect(),
            read_only: is_deleted_folder(&folder.root),
            saver: self.session.saver(),
            canvas: self.canvas.clone(),
            marks_changed: Rc::new(move |cx| cx.notify(thumbnails)),
            list_only: Self::lister(folder.opened, window, cx),
            elapsed: Rc::new({
                let this = cx.weak_entity();
                move |cx| {
                    this.read_with(cx, |this, _| this.time.total())
                        .unwrap_or_default()
                }
            }),
        };
        let wanted = self.opened_mode();
        let this = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            let Some(this) = this.upgrade() else {
                return;
            };
            if this.read(cx).opened_mode() != wanted {
                return;
            }
            let work = mode.start(desk, window, cx);
            let working = Working {
                right_panel: work.right_panel(),
                toolbar: work.toolbar(),
                filter_panel: work.filter_panel(),
                tool: work.tool(),
                work: work.clone(),
            };
            let index = this.update(cx, |this, cx| {
                this.use_work(Some(working), cx);
                this.session.folder()?.index
            });
            if let Some(index) = index {
                work.show(index, window, cx);
            }
        });
    }

    /// Drops the work so far.
    pub(super) fn use_work(&mut self, working: Option<Working>, cx: &mut Context<Self>) {
        let work = working.as_ref().map(|working| working.work.clone());
        let tool = working.as_ref().and_then(|working| working.tool.clone());
        self.canvas
            .update(cx, |canvas, cx| canvas.set_tool(tool, cx));
        self.thumbnails
            .update(cx, |thumbnails, cx| thumbnails.set_work(work, cx));
        self.working = working;
        cx.notify();
    }

    /// What `Desk::list_only` is for the folder that was opened this time.
    #[allow(clippy::type_complexity)]
    fn lister(
        opened: u64,
        window: &Window,
        cx: &Context<Self>,
    ) -> Rc<dyn Fn(Option<Vec<usize>>, &mut App)> {
        let this = cx.weak_entity();
        let window = window.window_handle();
        Rc::new(move |matches, cx| {
            let this = this.clone();
            // The work calls this in the middle of its own updates, and it hears of
            // another current image.
            cx.defer(move |cx| {
                let listed = window.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| this.list_only(opened, matches, window, cx))
                });
                // Without the window there is no list any more.
                drop(listed);
            });
        })
    }

    pub(super) fn list_only(
        &mut self,
        opened: u64,
        matches: Option<Vec<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(moving) = &mut self.moving {
            moving.list_later(opened, matches);
            return;
        }
        self.change_session(|session| session.list_only(opened, matches), window, cx);
    }

    /// Tells the work which image is the current one. A work that is still to
    /// start finds out by itself.
    pub(super) fn show_in_work(&self, window: &Window, cx: &mut Context<Self>) {
        let index = self.session.folder().and_then(|folder| folder.index);
        if let (Some(working), Some(index)) = (&self.working, index) {
            let work = working.work.clone();
            window.defer(cx, move |window, cx| work.show(index, window, cx));
        }
    }

    /// Lets the work have each key before the key bindings. Any key in this window
    /// also tells that the user is there.
    pub(super) fn offer_keys(window: &Window, cx: &mut Context<Self>) -> Subscription {
        let this = cx.weak_entity();
        let own_window = window.window_handle();
        // This hears the keys of all windows.
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != own_window {
                return;
            }
            let is_covered = this.update(cx, |this, cx| {
                this.touch(cx);
                this.moving.is_some() || this.updating.is_installing()
            });
            if is_covered.unwrap_or(false) {
                cx.stop_propagation();
                return;
            }
            if !has_focus(&event.context_stack) {
                return;
            }
            let work = this.read_with(cx, |this, _| {
                let working = this.working.as_ref().filter(|_| !this.is_busy())?;
                Some(working.work.clone())
            });
            if let Ok(Some(work)) = work
                && work.key(&without_alt_gr(&event.keystroke), window, cx)
            {
                cx.stop_propagation();
            }
        })
    }

    /// Does what the user chose the key for, as far as that is up to the main window.
    /// Unlike the other keys, these may be held down, and work before the image is on
    /// the screen: the user has to get past one that cannot be shown.
    pub(super) fn obey_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() || !has_focus(&window.context_stack()) {
            return;
        }
        match Keys::current(cx).command(&without_alt_gr(&event.keystroke)) {
            Some(Command::Previous) => self.go(Session::previous, window, cx),
            Some(Command::Next) => self.go(Session::next, window, cx),
            Some(Command::Brighter) => self.change_brightness(1, cx),
            Some(Command::Darker) => self.change_brightness(-1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The key of the command for the text of a button. `None` while the work keeps
    /// that key for itself.
    pub(super) fn shown_key(&self, command: Command, cx: &App) -> Option<String> {
        let key = Keys::current(cx).key(command);
        let is_taken = self
            .working
            .as_ref()
            .is_some_and(|working| working.work.takes_key(key, cx));
        (!is_taken).then(|| key_text(key))
    }

    /// Whether a key that acts on the image on the screen may do that now. The work did
    /// not want it.
    pub(super) fn is_key_for_image(&self, event: &KeyDownEvent, window: &Window, cx: &App) -> bool {
        !event.is_held
            && !self.is_busy()
            && has_focus(&window.context_stack())
            // The user has to see what happens.
            && self.canvas.read(cx).image_size().is_some()
    }

    /// Opens or closes the filter panel of the work with a key.
    pub(super) fn filter_by_key(
        cx: &Context<Self>,
    ) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        let this = cx.weak_entity();
        move |event, window, cx| {
            let key = &event.keystroke;
            let modifiers = key.modifiers;
            if !key.key.eq_ignore_ascii_case("f")
                || modifiers.control
                || modifiers.alt
                || modifiers.platform
            {
                return;
            }
            let work = this.read_with(cx, |this, cx| {
                let working = this.working.as_ref()?;
                this.is_key_for_image(event, window, cx)
                    .then(|| working.work.clone())
            });
            if let Ok(Some(work)) = work
                && work.toggle_filter(cx)
            {
                cx.stop_propagation();
            }
        }
    }
}

/// Whether the focus is in no context further in than the main window: a text field,
/// a dialog or a menu has its own, so none of them has to be listed here.
pub fn has_focus(contexts: &[KeyContext]) -> bool {
    contexts
        .last()
        .is_some_and(|context| context.contains(KEY_CONTEXT))
}
