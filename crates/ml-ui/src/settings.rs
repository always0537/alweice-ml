//! The dialog with the settings of the whole app.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme, Selectable, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Pixels, SharedString, Stateful, TestSupportExt,
    Window, div, px,
};
use ml_files::save_language;

use crate::dialog::Act;
use crate::language::{Language, language, set_language};
use crate::texts;

const WIDTH: Pixels = px(560.0);
const MAX_HEIGHT: Pixels = px(480.0);

const NAME: &str = "Alweice-ML";
const GITHUB: &str = "https://github.com/always0537/alweice-ml";

/// `file` is where the settings are saved. `close` has to close the dialog.
pub fn open(file: PathBuf, close: Act, window: &mut Window, cx: &mut App) {
    let settings = cx.new(|_| Settings::new(file));
    let focus = cx.focus_handle();
    let body_focus = focus.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let [click, enter, escape] = [(); 3].map(|()| close.clone());
        dialog
            .w(WIDTH)
            .title(texts::settings())
            .close_button(false)
            .overlay_closable(false)
            .child(
                div()
                    .id("settings")
                    .track_focus(&body_focus)
                    .child(settings.clone())
                    .test_support(),
            )
            .footer(
                DialogFooter::new().child(
                    Button::new("settings-close")
                        .label(texts::close())
                        .on_click(move |_, window, cx| click(window, cx)),
                ),
            )
            // `false`, because both close the dialog themselves.
            .on_ok(move |_, window, cx| {
                enter(window, cx);
                false
            })
            .on_cancel(move |_, window, cx| {
                escape(window, cx);
                false
            })
    });
    // Otherwise the dialog focuses its button.
    focus.focus(window, cx);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    About,
}

impl Tab {
    const ALL: [Self; 2] = [Self::General, Self::About];

    fn id(self) -> &'static str {
        match self {
            Self::General => "settings-general",
            Self::About => "settings-about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => texts::general(),
            Self::About => texts::about(),
        }
    }
}

/// Makes every text while it is drawn, because the language changes in here.
struct Settings {
    file: PathBuf,
    tab: Tab,
    /// Why the language was not saved.
    language_problem: Option<String>,
}

impl Settings {
    fn new(file: PathBuf) -> Self {
        Self {
            file,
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

    fn about(&self) -> AnyElement {
        let version = texts::version(env!("CARGO_PKG_VERSION"));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(line("about-name", NAME).test_support())
            .child(line("about-version", version).test_support())
            .child(line("about-license", texts::license()).test_support())
            .child(
                // The link of the components cannot be used with the keyboard.
                Button::new("about-github")
                    .link()
                    .label("GitHub")
                    .on_click(|_, _, cx| cx.open_url(GITHUB)),
            )
            .into_any_element()
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.tab {
            Tab::General => self.general(cx),
            Tab::About => self.about(),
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
    }
}

fn line(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    div().id(id).aria_label(text.clone()).child(text)
}
