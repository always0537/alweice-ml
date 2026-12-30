//! The list in the toolbar where the user chooses the classes to filter by.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, IndexPath, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, Pixels, Role, SharedString, TestSupportExt, Toggled, Window, div, px,
};
use ml_label::BoxLabels;
use ml_session::Label;
use ml_ui::{Filter, Matches};

use crate::board::{Board, State};
use crate::filter::{Items, Pick, matches};
use crate::texts;

const BUTTON_WIDTH: Pixels = px(130.0);
const MENU_WIDTH: Pixels = px(220.0);

pub struct FilterMenu {
    board: Board,
    choices: Entity<ComboboxState<Items>>,
    /// The classes in the list.
    names: Vec<String>,
    filter: Filter<BoxLabels>,
    #[allow(clippy::type_complexity)]
    list_only: Rc<dyn Fn(Option<Vec<usize>>, &mut App)>,
}

impl FilterMenu {
    #[allow(clippy::type_complexity)]
    pub fn new(
        board: Board,
        list_only: Rc<dyn Fn(Option<Vec<usize>>, &mut App)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let names = board.state.read(cx).classes.names.clone();
        let items = Items::new(&names);
        let choices = cx.new(|cx| {
            // The first item is the one for all images.
            ComboboxState::new(items, vec![IndexPath::new(0)], window, cx).multiple(true)
        });
        cx.subscribe_in(&choices, window, |this, _, event, window, cx| match event {
            ComboboxEvent::Change(picks) => this.change(picks.clone(), cx),
            // The list keeps the focus after it closes, and the main window would not
            // hear of any key. A dialog that took the focus has to keep it.
            ComboboxEvent::Confirm(_) => {
                if !window.has_active_dialog(cx) {
                    window.blur(cx);
                }
            }
        })
        .detach();
        cx.observe_in(&board.state, window, Self::update_names)
            .detach();
        cx.observe(&board.labels, |this, labels, cx| {
            if !this.filter.is_waiting() {
                return;
            }
            let found = this.filter.labels_changed(labels.read(cx).set());
            if found.is_some() {
                (this.list_only)(found, cx);
            }
            cx.notify();
        })
        .detach();
        Self {
            board,
            choices,
            names,
            filter: Filter::default(),
            list_only,
        }
    }

    fn change(&mut self, picks: Vec<Pick>, cx: &mut Context<Self>) {
        let wanted = (!picks.contains(&Pick::All)).then(|| {
            Box::new(move |label: Label<BoxLabels>| matches(&picks, label)) as Matches<BoxLabels>
        });
        let set = self.board.labels.read(cx).set();
        if let Some(list) = self.filter.change(wanted, set) {
            (self.list_only)(list, cx);
        }
        cx.notify();
    }

    /// The state also tells of every move of the mouse.
    fn update_names(&mut self, state: Entity<State>, window: &mut Window, cx: &mut Context<Self>) {
        let names = &state.read(cx).classes.names;
        if *names == self.names {
            return;
        }
        self.names = names.clone();
        let items = Items::new(&self.names);
        // This keeps what is chosen.
        self.choices
            .update(cx, |choices, cx| choices.set_items(items, window, cx));
    }
}

fn button(titles: &[SharedString], is_on: bool, cx: &App) -> impl IntoElement + use<> {
    let text = match titles {
        [title] => title.clone(),
        titles => texts::chosen(titles.len()).into(),
    };
    let theme = cx.theme();
    let toggled = if is_on { Toggled::True } else { Toggled::False };
    div()
        .id("labels-filter")
        .role(Role::Button)
        .aria_label(text.clone())
        .aria_toggled(toggled)
        .flex()
        .items_center()
        .gap_1()
        .w_full()
        .h_6()
        .px_2()
        .rounded(theme.radius)
        .hover(|style| style.bg(theme.secondary_hover))
        .when(is_on, |this| this.bg(theme.secondary_active))
        .tooltip(|window, cx| Tooltip::new(texts::filter()).build(window, cx))
        .child(Icon::new(IconName::Funnel).small())
        .child(div().min_w_0().truncate().child(text))
        .test_support()
}

impl Render for FilterMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reading = self.filter.is_waiting().then(|| {
            let (read, all) = self.board.labels.read(cx).progress();
            let text = SharedString::from(texts::reading_labels(read, all));
            div()
                .id("labels-filter-reading")
                .aria_label(text.clone())
                .flex_none()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(text)
                .test_support()
        });
        let menu = Combobox::new(&self.choices)
            .small()
            .appearance(false)
            .px_0()
            .menu_width(MENU_WIDTH)
            .render_trigger(|trigger, _, cx| {
                let selection = trigger.selection();
                let titles: Vec<_> = selection.iter().map(|(_, item)| item.title()).collect();
                let is_on = selection.iter().all(|(_, item)| *item.value() != Pick::All);
                button(&titles, is_on, cx)
            });
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(div().flex_none().w(BUTTON_WIDTH).child(menu))
            .children(reading)
    }
}
