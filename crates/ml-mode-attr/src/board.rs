//! What the panel, the toolbar and the keys share.

use std::mem;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity};
use ml_label::{Choices, Plate, parse_plates};
use ml_session::{Label, LabelSet};
use ml_ui::{Canvas, Desk, ImageFile, Labels};

use crate::attributes::{Attributes, format};
use crate::{PLATES_FILE, texts};

/// Makes the edits of the current image.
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

/// Starts anew with each folder and each mode. Observers are also notified when a
/// label changes.
pub struct State {
    /// Of the current image.
    pub index: usize,
    /// The thumbnails on the screen.
    visible: Vec<usize>,
    pub stage: Stage,
}

pub enum Stage {
    /// `plate.names` is being read. There are no labels before that, so this keeps
    /// what happened to the images meanwhile.
    Reading(Vec<Change>),
    /// Nothing can be labeled, and this is why. Stays like this until the folder
    /// is opened again.
    Failed(String),
    Ready(Sheet),
}

/// Something that happened to the images of the folder.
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

/// What can be chosen, and what was chosen for each image.
#[derive(Clone)]
pub struct Sheet {
    pub plates: Arc<[Plate]>,
    pub labels: Entity<Labels<Attributes>>,
}

impl State {
    fn new(desk: Desk, cx: &mut Context<Self>) -> Self {
        let reading = cx.background_spawn({
            let file = desk.root.join(PLATES_FILE);
            let saver = desk.saver.clone();
            async move {
                let Ok(Some(text)) = saver.read(&file) else {
                    return Err(texts::PLATES_UNREADABLE.to_string());
                };
                parse_plates(&text).map_err(|error| texts::broken_plates(error.line))
            }
        });
        cx.spawn(async move |this, cx| {
            let plates = reading.await;
            // By then the user may have left the folder.
            this.update(cx, |this, cx| {
                let stage = match plates {
                    Ok(plates) => Stage::Ready(Sheet::new(plates.into(), desk, cx)),
                    Err(reason) => Stage::Failed(reason),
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
            visible: Vec::new(),
            stage: Stage::Reading(Vec::new()),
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
        match &mut self.stage {
            Stage::Reading(changes) => changes.push(change),
            // There are no labels, and there will be none.
            Stage::Failed(_) => {}
            Stage::Ready(sheet) => sheet.labels.update(cx, |labels, cx| {
                labels.change(cx, |set| change.apply(set));
            }),
        }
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
        cx.observe(&labels, |_, _, cx| cx.notify()).detach();
        Self { plates, labels }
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

    /// Returns whether the current image can be edited, even when there was nothing
    /// to undo or clear.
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

    /// Whether the action would change the current image.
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

    /// Lets the user choose for an image whose label is in another format. The
    /// file stays as it is until the first choice.
    pub fn start_over(&self, index: usize, cx: &mut App) {
        if let Stage::Ready(sheet) = &self.state.read(cx).stage {
            let labels = sheet.labels.clone();
            labels.update(cx, |labels, cx| {
                labels.change(cx, |set| set.start_over(index));
            });
        }
    }

    /// The number of the current image, once its picture and its label are ready.
    /// Every change goes through here.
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

    /// Returns whether the current image can be edited.
    fn change(
        &self,
        cx: &mut App,
        change: impl FnOnce(&mut LabelSet<Attributes>, usize, &[Plate]),
    ) -> bool {
        let Some((index, Sheet { plates, labels })) = self.editable(cx) else {
            return false;
        };
        labels.update(cx, |labels, cx| {
            labels.change(cx, |set| change(set, index, &plates));
        });
        true
    }
}
