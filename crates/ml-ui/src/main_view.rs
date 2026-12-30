mod mode_picker;
mod moving;
mod moving_files;
mod notice;
mod opening;
mod packing;
#[cfg(test)]
mod test_screen;
mod toolbar;
mod trash;
mod unsaved;
mod updating;
mod work_time;
mod working;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, Theme, ThemeMode, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, KeyBinding, Pixels, Subscription, Task, TestSupportExt,
    Window, actions, div, px,
};
use ml_files::load_settings;
use ml_session::{Mode, Session};

use crate::canvas::Canvas;
use crate::dialog::{self, Act};
use crate::keys::{Keys, set_keys};
use crate::language::{Language, set_language};
use crate::mode_view::ModeView;
use crate::settings;
use crate::texts;
use crate::thumbnails::{Empty, List, Picked, Thumbnails};
use crate::updates::Updates;

pub use notice::show as show_notice;
pub use updating::about as about_update;

use moving_files::{Deleted, Moving};
use opening::Scanning;
use packing::Packing;
use toolbar::tool;
use trash::Outside;
use updating::Updating;
use work_time::WorkTime;
use working::Working;

actions!(
    main_view,
    [CancelScan, OpenFolder, First, Last, GoTo, ToggleInfo]
);

const KEY_CONTEXT: &str = "MainView";

const LEFT_WIDTH: Pixels = px(180.0);
const RIGHT_WIDTH: Pixels = px(200.0);
const MIN_PANEL_WIDTH: Pixels = px(150.0);
const MAX_PANEL_WIDTH: Pixels = px(600.0);

/// Where the app keeps what it remembers, and what was installed with it.
pub struct Files {
    pub state: PathBuf,
    pub settings: PathBuf,
    /// The licenses of the packages in the app. Only an installed app has them.
    pub licenses: PathBuf,
}

pub struct MainView {
    modes: Vec<Arc<dyn ModeView>>,
    session: Session,
    settings_file: PathBuf,
    licenses_file: PathBuf,
    canvas: Entity<Canvas>,
    thumbnails: Entity<Thumbnails>,
    /// `None` without images.
    working: Option<Working>,
    /// The folder to go back to, while its deleted images are shown.
    outside: Option<Outside>,
    focus: FocusHandle,
    left_open: bool,
    right_open: bool,
    system_dialog_open: bool,
    /// Whether the dialog about files that could not be saved is open.
    asking_to_close: bool,
    scanning: Option<Scanning>,
    moving: Option<Moving>,
    packing: Option<Packing>,
    updating: Updating,
    /// What was deleted since the folder was opened and can be restored, the last one
    /// at the end.
    deleted: Vec<Deleted>,
    /// Images whose label went to `.deleted` without them and could not be moved
    /// back. Reading it again would find none, and the next edit would make a second
    /// one. So nobody can edit these until the folder is opened again.
    lost_labels: Vec<(u64, usize)>,
    time: WorkTime,
    window_opened: Instant,
    reading_time: Option<Task<()>>,
    _subscriptions: [Subscription; 4],
}

impl MainView {
    pub fn new(
        modes: Vec<Arc<dyn ModeView>>,
        files: Files,
        updates: Arc<dyn Updates>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Before anything asks for a text. The app works without the settings, so the
        // user is not told when they cannot be read.
        let settings = load_settings(&files.settings).unwrap_or_default();
        set_language(Language::from_code(settings.language.as_deref()), cx);
        set_keys(Keys::new(&settings.shortcuts), cx);
        Theme::change(ThemeMode::Dark, Some(window), cx);
        bind_keys(cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // Without focus the keys would stop working when the focused control
        // goes away, for example a notice that was closed.
        let focus_lost = cx.on_focus_lost(window, |this, window, cx| {
            if !window.has_active_dialog(cx) {
                this.focus.focus(window, cx);
            }
        });
        let thumbnails = cx.new(|_| Thumbnails::new());
        let picked = cx.subscribe_in(
            &thumbnails,
            window,
            |this, _, &Picked(index), window, cx| {
                if !this.is_busy() {
                    this.go(|session| session.go_to(index), window, cx);
                }
            },
        );
        let keys = Self::offer_keys(window, cx);
        let data_modes = modes
            .iter()
            .map(|mode| mode.clone() as Arc<dyn Mode>)
            .collect();
        window.on_window_should_close(cx, {
            let this = cx.weak_entity();
            move |window, cx| {
                this.update(cx, |this, cx| this.may_close(window, cx))
                    .unwrap_or(true)
            }
        });
        // Logging off does not close the window first, and nobody can be asked then.
        let quit = cx.on_app_quit(|this, cx| {
            // Nothing waits for it to stop. What it may leave behind is never packed.
            this.cancel_packing(cx);
            this.updating.cancel_download();
            this.save_place_outside();
            this.save_all_time(cx);
            this.session.finish();
            async {}
        });
        let mut this = Self {
            modes,
            session: Session::new(data_modes, files.state),
            settings_file: files.settings,
            licenses_file: files.licenses,
            canvas: cx.new(|cx| Canvas::new(window, cx)),
            thumbnails,
            working: None,
            outside: None,
            focus,
            left_open: true,
            right_open: true,
            system_dialog_open: false,
            asking_to_close: false,
            scanning: None,
            moving: None,
            packing: None,
            updating: Updating::new(updates),
            deleted: Vec::new(),
            lost_labels: Vec::new(),
            time: WorkTime::default(),
            window_opened: cx.background_executor().now(),
            reading_time: None,
            _subscriptions: [focus_lost, picked, keys, quit],
        };
        this.watch_failed_saves(window, cx);
        Self::count_time(cx);
        Self::check_after_start(window, cx);
        if let Some(folder) = this.session.folder_to_reopen() {
            this.open_folder(folder, window, cx);
        }
        this
    }

    /// Whether a folder is on its way, files are being moved or an update installs.
    /// Nothing else may happen meanwhile: the position of the new folder is read before
    /// it opens, so moving in the same folder now would be undone.
    fn is_busy(&self) -> bool {
        self.system_dialog_open
            || self.scanning.is_some()
            || self.moving.is_some()
            || self.updating.is_installing()
    }

    /// A listener for a button or a key that does nothing while the window is busy.
    /// What covers it then stops the mouse, but not a focused button.
    fn on_free<E: 'static>(
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _: &E, window, cx| {
            if !this.is_busy() {
                act(this, window, cx);
            }
        })
    }

    /// The window gets the focus, and not the button that opened the dialog.
    fn close_dialog(&self, window: &mut Window, cx: &mut App) {
        dialog::close(Some(&self.focus), window, cx);
    }

    fn dialog_closer(&self, cx: &Context<Self>) -> Act {
        let this = cx.weak_entity();
        Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_dialog(window, cx))
                .ok();
        })
    }

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        settings::open(
            self.modes.clone(),
            self.settings_file.clone(),
            self.licenses_file.clone(),
            cx.weak_entity(),
            self.dialog_closer(cx),
            window,
            cx,
        );
    }

    /// The version of the app that runs.
    pub fn version(&self) -> String {
        self.updating.current().to_string()
    }

    fn mode(&self) -> Option<&Arc<dyn ModeView>> {
        let id = self.session.folder()?.mode?;
        self.modes.iter().find(|mode| mode.id() == id)
    }

    /// Shows the current image of the session everywhere.
    fn show_current(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.session.folder() else {
            return;
        };
        let (images, shown) = (folder.images.clone(), folder.shown.clone());
        let (opened, index) = (folder.opened, folder.index);
        self.canvas.update(cx, |canvas, cx| {
            canvas.show(images.clone(), shown.clone(), opened, index, cx);
        });
        let list = List {
            images,
            shown,
            all: self.image_count(),
            opened,
            current: index,
            empty: self.empty(),
        };
        self.thumbnails
            .update(cx, |thumbnails, cx| thumbnails.show(list, cx));
        cx.notify();
    }

    fn message(&self) -> Option<&'static str> {
        match self.session.folder() {
            None => Some(texts::no_folder()),
            Some(folder) if folder.shown.is_empty() => Some(self.empty().text()),
            Some(_) => None,
        }
    }

    /// Why no image is listed, when none is.
    fn empty(&self) -> Empty {
        if self.session.is_trash() {
            Empty::Trash
        } else if self.image_count() > 0 {
            Empty::Filter
        } else {
            Empty::Folder
        }
    }

    /// How many images are not deleted, listed or not.
    fn image_count(&self) -> usize {
        let count = self
            .session
            .folder()
            .map_or(0, |folder| folder.images.len());
        (0..count)
            .filter(|index| !self.session.is_removed(*index))
            .count()
    }

    fn change_brightness(&mut self, steps: i32, cx: &mut Context<Self>) {
        self.canvas
            .update(cx, |canvas, cx| canvas.change_brightness(steps, cx));
    }

    fn toggle_info(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.canvas.update(cx, |canvas, cx| canvas.toggle_info(cx));
    }

    fn center(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_image = self.current().is_some();
        div()
            .relative()
            .size_full()
            .child(self.canvas.clone())
            .when(has_image, |this| {
                this.child(
                    // Otherwise a click on the button is also one on the canvas.
                    div()
                        .absolute()
                        .top_2()
                        .right_2()
                        .flex()
                        .gap_1()
                        .occlude()
                        .when(self.session.is_trash(), |this| {
                            this.child(
                                Button::new("canvas-restore")
                                    .small()
                                    .icon(IconName::ArchiveRestore)
                                    .label(texts::restore_image())
                                    .when(self.is_packing(), |this| {
                                        this.disabled(true).tooltip(texts::no_move_while_packing())
                                    })
                                    .on_click(Self::on_free(cx, Self::restore_current)),
                            )
                        })
                        .child(
                            tool("canvas-fit", texts::fit())
                                .icon(IconName::Maximize)
                                .on_click(Self::on_free(cx, |this, _, cx| {
                                    this.canvas.update(cx, |canvas, cx| canvas.fit(cx));
                                })),
                        ),
                )
            })
            .when_some(self.message(), |this, message| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .id("main-message")
                                .aria_label(message)
                                .child(message)
                                .test_support(),
                        ),
                )
            })
    }

    fn panels(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode_panel = self
            .working
            .as_ref()
            .filter(|_| self.current().is_some())
            .map(|working| working.right_panel.clone());
        // Also without an image: the user needs it to find some again.
        let filter_panel = self
            .working
            .as_ref()
            .and_then(|working| working.filter_panel.clone());
        let side_panel = |width: Pixels| {
            resizable_panel()
                .fixed()
                .size(width)
                .size_range(MIN_PANEL_WIDTH..MAX_PANEL_WIDTH)
        };
        h_resizable("panels")
            .child(
                side_panel(LEFT_WIDTH).visible(self.left_open).child(
                    div()
                        .id("left-panel")
                        .size_full()
                        .child(self.thumbnails.clone())
                        .test_support(),
                ),
            )
            .child(
                resizable_panel().child(
                    div()
                        .size_full()
                        .flex()
                        .child(div().flex_1().min_w_0().h_full().child(self.center(cx)))
                        .children(filter_panel),
                ),
            )
            .child(
                side_panel(RIGHT_WIDTH).visible(self.right_open).child(
                    div()
                        .id("right-panel")
                        .size_full()
                        .children(mode_panel)
                        .test_support(),
                ),
            )
    }
}

fn bind_keys(cx: &mut App) {
    // A mode can put a text field into this window. It is further in, but it
    // leaves letters to the bindings out here.
    let context = format!("{KEY_CONTEXT} && !Input");
    let context = Some(context.as_str());
    cx.bind_keys([
        KeyBinding::new("escape", CancelScan, context),
        KeyBinding::new("ctrl-o", OpenFolder, context),
        KeyBinding::new("home", First, context),
        KeyBinding::new("end", Last, context),
        KeyBinding::new("ctrl-f", GoTo, context),
        KeyBinding::new("i", ToggleInfo, context),
        KeyBinding::new("shift-i", ToggleInfo, context),
    ]);
}

impl Render for MainView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("main")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &CancelScan, _, cx| this.cancel_scan(cx)))
            .on_action(Self::on_free::<OpenFolder>(cx, Self::choose_folder))
            .on_action(Self::on_free::<First>(cx, |this, window, cx| {
                this.go(Session::first, window, cx)
            }))
            .on_action(Self::on_free::<Last>(cx, |this, window, cx| {
                this.go(Session::last, window, cx)
            }))
            .on_action(Self::on_free::<GoTo>(cx, Self::ask_for_image))
            .on_action(Self::on_free::<ToggleInfo>(cx, Self::toggle_info))
            .on_key_down(cx.listener(Self::obey_key))
            .on_key_down(cx.listener(Self::delete_by_key))
            .on_key_down(Self::filter_by_key(cx))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(Self::mouse_watcher(cx))
            .child(self.toolbar(cx))
            .child(div().flex_1().min_h_0().child(self.panels(cx)))
            .children(self.scan_screen(cx))
            .children(self.move_screen())
            .children(self.update_screen(cx))
    }
}
