use std::collections::BTreeSet;
use std::mem;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity};
use ml_label::{Choices, Plate, parse_plates};
use ml_session::{Label, LabelSet};
use ml_ui::statistics::Summary;
use ml_ui::{Canvas, Desk, Filter, ImageFile, Labels, Matches};

use crate::attributes::{Attributes, format};
use crate::filter::Conditions;
use crate::statistics::{Kind, count};
use crate::{PLATES_FILE, texts};

#[derive(Clone)]
pub struct Board {
    pub canvas: Entity<Canvas>,
    pub state: Entity<State>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Undo,
    Redo,
    Clear,
}

pub struct State {
    pub index: usize,
    images: usize,
    removed: BTreeSet<usize>,
    visible: Vec<usize>,
    pub stage: Stage,
    pub is_filter_open: bool,
    conditions: Conditions,
    filter: Filter<Attributes>,
    #[allow(clippy::type_complexity)]
    list_only: Rc<dyn Fn(Option<Vec<usize>>, &mut App)>,
    pub elapsed: Rc<dyn Fn(&App) -> Duration>,
}

pub enum Stage {
    Reading(Vec<Change>),
    Failed(PlatesProblem),
    Ready(Sheet),
}

#[derive(Debug, Clone, Copy)]
pub enum PlatesProblem {
    Unreadable,
    Line(usize),
}

impl PlatesProblem {
    pub fn text(self) -> String {
        match self {
            Self::Unreadable => texts::plates_unreadable().to_string(),
            Self::Line(line) => texts::broken_plates(line),
        }
    }
}

pub enum FilterResult {
    Off,
    Reading(usize, usize),
    Found(usize),
}

pub enum Change {
    Removed(usize),
    Returned(usize),
    Added(Arc<[ImageFile]>),
}

impl Change {
    fn apply(self, set: &mut LabelSet<Attributes>) {
        match self {
            Self::Removed(index) => set.remove(index),
            Self::Returned(index) => set.put_back(index),
            Self::Added(images) => set.add(images),
        }
    }
}

#[derive(Clone)]
pub struct Sheet {
    pub plates: Arc<[Plate]>,
    pub labels: Entity<Labels<Attributes>>,
    pub summary: Entity<Summary<Kind>>,
}

impl State {
    fn new(desk: Desk, cx: &mut Context<Self>) -> Self {
        let (list_only, elapsed) = (desk.list_only.clone(), desk.elapsed.clone());
        let images = desk.images.len();
        let removed = desk.removed.iter().copied().collect();
        let reading = cx.background_spawn({
            let file = desk.root.join(PLATES_FILE);
            let saver = desk.saver.clone();
            async move {
                let Ok(Some(text)) = saver.read(&file) else {
                    return Err(PlatesProblem::Unreadable);
                };
                parse_plates(&text).map_err(|error| PlatesProblem::Line(error.line))
            }
        });
        cx.spawn(async move |this, cx| {
            let plates = reading.await;
            this.update(cx, |this, cx| {
                let stage = match plates {
                    Ok(plates) => Stage::Ready(Sheet::new(plates.into(), desk, cx)),
                    Err(problem) => Stage::Failed(problem),
                };
                if let Stage::Reading(changes) = mem::replace(&mut this.stage, stage) {
                    for change in changes {
                        this.change(change, cx);
                    }
                }
                this.read_first(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            index: 0,
            images,
            removed,
            visible: Vec::new(),
            stage: Stage::Reading(Vec::new()),
            is_filter_open: false,
            conditions: Conditions::default(),
            filter: Filter::default(),
            list_only,
            elapsed,
        }
    }

    pub fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        self.index = index;
        self.read_first(cx);
        cx.notify();
    }

    pub fn see(&mut self, visible: &[usize], cx: &mut Context<Self>) {
        self.visible = visible.to_vec();
        self.read_first(cx);
    }

    pub fn change(&mut self, change: Change, cx: &mut Context<Self>) {
        match &change {
            Change::Removed(index) => {
                self.removed.insert(*index);
            }
            Change::Returned(index) => {
                self.removed.remove(index);
            }
            Change::Added(images) => self.images = images.len(),
        }
        cx.notify();
        match &mut self.stage {
            Stage::Reading(changes) => changes.push(change),
            Stage::Failed(_) => {}
            Stage::Ready(sheet) => sheet.labels.update(cx, |labels, cx| {
                labels.change(cx, |set| change.apply(set));
            }),
        }
    }

    pub fn image_count(&self) -> usize {
        self.images - self.removed.len()
    }

    pub fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    pub fn filter_result(&self, cx: &App) -> FilterResult {
        match (&self.stage, self.filter.found()) {
            (_, Some(count)) => FilterResult::Found(count),
            (Stage::Ready(sheet), None) if self.filter.is_waiting() => {
                let (read, all) = sheet.labels.read(cx).progress();
                FilterResult::Reading(read, all)
            }
            _ => FilterResult::Off,
        }
    }

    fn change_filter(
        &mut self,
        change: impl FnOnce(&mut Conditions, &[Plate]),
        cx: &mut Context<Self>,
    ) {
        let Stage::Ready(Sheet { plates, labels, .. }) = &self.stage else {
            return;
        };
        let before = self.conditions.clone();
        change(&mut self.conditions, plates);
        if self.conditions == before {
            return;
        }
        let wanted = (!self.conditions.is_empty()).then(|| {
            let (conditions, plates) = (self.conditions.clone(), plates.clone());
            let matches = move |label: Label<Attributes>| conditions.matches(&plates, &label);
            Box::new(matches) as Matches<Attributes>
        });
        if let Some(list) = self.filter.change(wanted, labels.read(cx).set()) {
            (self.list_only)(list, cx);
        }
        cx.notify();
    }

    fn labels_changed(&mut self, labels: Entity<Labels<Attributes>>, cx: &mut Context<Self>) {
        let found = self.filter.labels_changed(labels.read(cx).set());
        if found.is_some() {
            (self.list_only)(found, cx);
        }
        cx.notify();
    }

    fn read_first(&self, cx: &mut Context<Self>) {
        if let Stage::Ready(sheet) = &self.stage {
            let (current, visible) = (self.index, self.visible.clone());
            sheet
                .labels
                .update(cx, |labels, _| labels.first(current, visible));
        }
    }
}

impl Sheet {
    fn new(plates: Arc<[Plate]>, desk: Desk, cx: &mut Context<State>) -> Self {
        let format = format(plates.clone());
        let mut set = LabelSet::new(desk.images, desk.saver, format, desk.read_only);
        for index in desk.removed {
            set.remove(index);
        }
        let labels = cx.new(|cx| Labels::new(set, cx));
        cx.observe(&labels, State::labels_changed).detach();
        let summary = Summary::watch(
            &labels,
            {
                let plates = plates.clone();
                move |attributes| count(&plates, attributes)
            },
            cx,
        );
        Self {
            plates,
            labels,
            summary,
        }
    }
}

impl Board {
    pub fn new(desk: Desk, cx: &mut App) -> Self {
        Self {
            canvas: desk.canvas.clone(),
            state: cx.new(|cx| State::new(desk, cx)),
        }
    }

    pub fn can_edit(&self, cx: &App) -> bool {
        self.editable(cx).is_some()
    }

    pub fn toggle(&self, plate: usize, item: usize, cx: &mut App) {
        self.edit(cx, |choices, plates| choices.toggled(plates, plate, item));
    }

    pub fn act(&self, action: Action, cx: &mut App) -> bool {
        let undo_or_redo = match action {
            Action::Clear => return self.edit(cx, |choices, _| choices.cleared()),
            Action::Undo => LabelSet::undo,
            Action::Redo => LabelSet::redo,
        };
        self.change(cx, |set, index, _| {
            undo_or_redo(set, index);
        })
    }

    pub fn has_effect(&self, action: Action, cx: &App) -> bool {
        let Some((index, sheet)) = self.editable(cx) else {
            return false;
        };
        let set = sheet.labels.read(cx).set();
        match action {
            Action::Undo => set.can_undo(index),
            Action::Redo => set.can_redo(index),
            Action::Clear => match set.get(index) {
                Label::Ready(attributes) => attributes.choices.chosen.contains(&true),
                _ => false,
            },
        }
    }

    pub fn toggle_filter(&self, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.is_filter_open = !state.is_filter_open;
            cx.notify();
        });
    }

    pub fn change_filter(&self, cx: &mut App, change: impl FnOnce(&mut Conditions, &[Plate])) {
        self.state
            .update(cx, |state, cx| state.change_filter(change, cx));
    }

    pub fn start_over(&self, index: usize, cx: &mut App) {
        if let Stage::Ready(sheet) = &self.state.read(cx).stage {
            let labels = sheet.labels.clone();
            labels.update(cx, |labels, cx| {
                labels.change(cx, |set| set.start_over(index));
            });
        }
    }

    fn editable(&self, cx: &App) -> Option<(usize, Sheet)> {
        self.canvas.read(cx).image_size()?;
        let state = self.state.read(cx);
        let Stage::Ready(sheet) = &state.stage else {
            return None;
        };
        let can_edit = sheet.labels.read(cx).set().can_edit(state.index);
        can_edit.then(|| (state.index, sheet.clone()))
    }

    fn edit(&self, cx: &mut App, edit: impl FnOnce(&Choices, &[Plate]) -> Choices) -> bool {
        self.change(cx, |set, index, plates| {
            if let Label::Ready(before) = set.get(index) {
                let new = edit(&before.choices, plates);
                set.edit(index, new.into());
            }
        })
    }

    fn change(
        &self,
        cx: &mut App,
        change: impl FnOnce(&mut LabelSet<Attributes>, usize, &[Plate]),
    ) -> bool {
        let Some((index, Sheet { plates, labels, .. })) = self.editable(cx) else {
            return false;
        };
        labels.update(cx, |labels, cx| {
            labels.change(cx, |set| change(set, index, &plates));
        });
        true
    }
}
