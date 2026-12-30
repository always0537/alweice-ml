//! The dialog with the settings of the whole app.

mod draft;
mod shortcuts;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme, Selectable, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, FocusHandle, Pixels, SharedString, Stateful,
    Subscription, TestSupportExt, WeakEntity, Window, div, px,
};
use ml_files::save_language;

use crate::dialog::{Act, Buttons, on_enter};
use crate::keys::{Command, Keys};
use crate::language::{Language, language, set_language};
use crate::main_view::{MainView, about_update};
use crate::mode_view::ModeView;
use crate::texts;

use draft::Draft;
use shortcuts::Recording;

const WIDTH: Pixels = px(560.0);
const MAX_HEIGHT: Pixels = px(480.0);

const NAME: &str = "Alweice-ML";
const GITHUB: &str = "https://github.com/always0537/alweice-ml";

/// `file` is where the settings are saved, and `licenses` may be missing. `main_view`
/// knows about updates. `close` has to close the dialog.
pub fn open(
    modes: Vec<Arc<dyn ModeView>>,
    file: PathBuf,
    licenses: PathBuf,
    main_view: WeakEntity<MainView>,
    close: Act,
    window: &mut Window,
    cx: &mut App,
) {
    let settings = cx.new(|cx| Settings::new(modes, file, licenses, main_view, window, cx));
    let save: Act = Rc::new({
        let (settings, close) = (settings.clone(), close.clone());
        move |window, cx| {
            if settings.update(cx, |settings, cx| settings.save(cx)) {
                close(window, cx);
            }
        }
    });
    let focus = cx.focus_handle();
    let body_focus = focus.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let buttons = Buttons {
            cancel_id: "settings-close",
            cancel_label: texts::close(),
            cancel: close.clone(),
            escape: close.clone(),
            confirm_id: "settings-save",
            confirm_label: texts::save(),
            confirm: save.clone(),
        };
        let body = div()
            .id("settings")
            .track_focus(&body_focus)
            .capture_key_down(on_enter(&save))
            .child(settings.clone())
            .test_support();
        let dialog = dialog.w(WIDTH).title(texts::settings()).child(body);
        let settings = settings.read(cx);
        let conflict = settings.has_conflict().then(|| {
            line("settings-conflict", texts::keys_conflict())
                .flex_1()
                .text_sm()
                .text_color(cx.theme().danger)
                .test_support()
                .into_any_element()
        });
        buttons.add_with_note(dialog, settings.can_save(cx), conflict)
    });
    // Otherwise the dialog focuses the button that closes it.
    focus.focus(window, cx);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    Shortcuts,
    About,
}

impl Tab {
    const ALL: [Self; 3] = [Self::General, Self::Shortcuts, Self::About];

    fn id(self) -> &'static str {
        match self {
            Self::General => "settings-general",
            Self::Shortcuts => "settings-shortcuts",
            Self::About => "settings-about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => texts::general(),
            Self::Shortcuts => texts::shortcuts(),
            Self::About => texts::about(),
        }
    }
}

/// Makes every text while it is drawn, because the language changes in here.
struct Settings {
    modes: Vec<Arc<dyn ModeView>>,
    file: PathBuf,
    /// `None` when there is no such file.
    licenses: Option<PathBuf>,
    main_view: WeakEntity<MainView>,
    tab: Tab,
    /// Why the language was not saved.
    language_problem: Option<String>,
    draft: Draft,
    recording: Option<Recording>,
    /// Of the key of each command.
    focuses: [FocusHandle; Command::ALL.len()],
    /// Why the keys were not saved.
    save_problem: Option<String>,
    _focus_left: Vec<Subscription>,
}

impl Settings {
    fn new(
        modes: Vec<Arc<dyn ModeView>>,
        file: PathBuf,
        licenses: PathBuf,
        main_view: WeakEntity<MainView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focuses = Command::ALL.map(|_| cx.focus_handle().tab_stop(true));
        Self {
            _focus_left: Self::watch_focus(&focuses, window, cx),
            draft: Draft::new(Keys::current(cx)),
            recording: None,
            focuses,
            save_problem: None,
            modes,
            file,
            licenses: licenses.is_file().then_some(licenses),
            main_view,
            tab: Tab::General,
            language_problem: None,
        }
    }

    fn tabs(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let button = |tab: Tab| {
            Button::new(tab.id())
                .small()
                .ghost()
                .label(tab.label())
                .selected(self.tab == tab)
                .toggled(self.tab == tab)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
        };
        div().flex().gap_1().children(Tab::ALL.map(button))
    }

    fn choose_language(&mut self, language: Language, cx: &mut Context<Self>) {
        set_language(language, cx);
        let saved = save_language(&self.file, language.code());
        self.language_problem = saved.err().map(|error| error.to_string());
        cx.notify();
    }

    fn general(&self, cx: &Context<Self>) -> AnyElement {
        const LANGUAGES: [Language; 2] = [Language::Chinese, Language::English];
        let current = LANGUAGES.iter().position(|other| *other == language());
        let radio = |language: Language| {
            Radio::new(SharedString::from(format!("language-{}", language.code())))
                .label(texts::language_name(language))
        };
        let problem = self.language_problem.as_ref().map(|reason| {
            let text = texts::language_not_saved(reason);
            line("language-problem", text).text_color(cx.theme().danger)
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(texts::language())
            .child(
                RadioGroup::vertical("languages")
                    .selected_index(current)
                    .on_click(cx.listener(|this, index: &usize, _, cx| {
                        this.choose_language(LANGUAGES[*index], cx);
                    }))
                    .children(LANGUAGES.map(radio)),
            )
            .children(problem.map(TestSupportExt::test_support))
            .into_any_element()
    }

    fn about(&self, cx: &App) -> AnyElement {
        let main_view = self.main_view.upgrade();
        let version = main_view.as_ref().map(|main_view| {
            let version = texts::version(&main_view.read(cx).version());
            line("about-version", version).test_support()
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(line("about-name", NAME).test_support())
            .children(version)
            .children(main_view.map(|main_view| {
                let keys_changed = self.draft.is_changed(Keys::current(cx));
                about_update(&main_view, keys_changed, cx)
            }))
            .child(line("about-license", texts::license()).test_support())
            .child(
                // The link of the components cannot be used with the keyboard.
                Button::new("about-github")
                    .link()
                    .label("GitHub")
                    .on_click(|_, _, cx| cx.open_url(GITHUB)),
            )
            .children(self.licenses.clone().map(|file| {
                Button::new("about-licenses")
                    .link()
                    .label(texts::package_licenses())
                    .on_click(move |_, _, cx| cx.open_with_system(&file))
            }))
            .into_any_element()
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.tab {
            Tab::General => self.general(cx),
            Tab::Shortcuts => self.shortcuts(cx),
            Tab::About => self.about(cx),
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .text_sm()
            .child(self.tabs(cx))
            .child(
                // Each tab scrolls on its own.
                div()
                    .id(("settings-content", self.tab as usize))
                    .max_h(MAX_HEIGHT)
                    .overflow_y_scroll()
                    .child(content),
            )
            .children(self.save_problem.as_ref().map(|reason| {
                line("settings-problem", texts::settings_not_saved(reason))
                    .text_color(cx.theme().danger)
                    .test_support()
            }))
    }
}

fn line(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    div().id(id).aria_label(text.clone()).child(text)
}
