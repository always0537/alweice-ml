#[cfg(test)]
mod tests;

use gpui_kit::SharedString;
use gpui_kit::component::IndexPath;
use gpui_kit::component::searchable_list::{
    SearchableListChange, SearchableListDelegate, SearchableListItem,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Window, div};
use ml_label::BoxLabels;
use ml_session::Label;

use crate::colors::class_color;
use crate::paint::{dot, gray_dot, hollow_dot};
use crate::texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    All,
    Unlabeled,
    Class(u32),
}

pub fn matches(picks: &[Pick], label: Label<BoxLabels>) -> bool {
    let Label::Ready(labels) = label else {
        return false;
    };
    picks.iter().any(|pick| match pick {
        Pick::All => true,
        Pick::Unlabeled => labels.boxes.is_empty(),
        Pick::Class(class) => labels.boxes.iter().any(|label| label.class == *class),
    })
}

pub fn picks_after(before: &[Pick], clicked: Pick) -> Vec<Pick> {
    if clicked == Pick::All {
        return vec![Pick::All];
    }
    let mut picks: Vec<_> = before
        .iter()
        .copied()
        .filter(|pick| *pick != Pick::All && *pick != clicked)
        .collect();
    if !before.contains(&clicked) {
        picks.push(clicked);
    }
    if picks.is_empty() {
        picks.push(Pick::All);
    }
    picks
}

#[derive(Clone)]
pub struct Item {
    pick: Pick,
    class_name: SharedString,
}

impl SearchableListItem for Item {
    type Value = Pick;

    fn title(&self) -> SharedString {
        match self.pick {
            Pick::All => texts::all_images().into(),
            Pick::Unlabeled => texts::unlabeled().into(),
            Pick::Class(_) => self.class_name.clone(),
        }
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let dot = match self.pick {
            Pick::All => gray_dot().into_any_element(),
            Pick::Unlabeled => hollow_dot().into_any_element(),
            Pick::Class(class) => dot(class_color(class)).into_any_element(),
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(dot)
            .child(div().min_w_0().truncate().child(self.title()))
    }

    fn value(&self) -> &Pick {
        &self.pick
    }
}

pub struct Items(Vec<Item>);

impl Items {
    pub fn new(names: &[String]) -> Self {
        let item = |pick, class_name: &str| Item {
            pick,
            class_name: SharedString::from(class_name.to_string()),
        };
        let classes = (0..)
            .zip(names)
            .map(|(class, name)| item(Pick::Class(class), name));
        let others = [item(Pick::All, ""), item(Pick::Unlabeled, "")];
        Self(others.into_iter().chain(classes).collect())
    }
}

impl SearchableListDelegate for Items {
    type Item = Item;

    fn items_count(&self, _: usize) -> usize {
        self.0.len()
    }

    fn item(&self, at: IndexPath) -> Option<&Item> {
        self.0.get(at.row)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        let row = self.0.iter().position(|item| item.value() == value)?;
        Some(IndexPath::new(row))
    }

    fn on_will_change(
        &mut self,
        selection: &mut Vec<(IndexPath, Item)>,
        changes: &[SearchableListChange],
    ) {
        for change in changes {
            let (SearchableListChange::Select { index } | SearchableListChange::Deselect { index }) =
                change;
            let Some(clicked) = self.item(*index) else {
                continue;
            };
            let before: Vec<_> = selection.iter().map(|(_, item)| item.pick).collect();
            *selection = picks_after(&before, clicked.pick)
                .iter()
                .filter_map(|pick| {
                    let at = self.position(pick)?;
                    Some((at, self.item(at)?.clone()))
                })
                .collect();
        }
    }
}
