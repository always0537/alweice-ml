//! What the tool, the keys and the toolbar share.

use std::io;
use std::path::PathBuf;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, Keystroke, Pixels, Point, WeakEntity};
use ml_files::ClassSettings;
use ml_label::{BoxLabels, LabelBox};
use ml_session::{Label, LabelSet, Saver};
use ml_ui::keys::{Command, Keys, key_text};
use ml_ui::{Canvas, Labels, Place};

use crate::classes::{Classes, add_class, classes_file};
use crate::edit::{Edit, apply};
use crate::gesture::{Action, CharacterKeys, Gesture, Picture, Wish};
use crate::keys::{action, keystroke};
use crate::paint::in_window;
use crate::settings::drawing_class;
use crate::texts;

/// Makes the edits of the current image and keeps what is seen of them up to
/// date.
#[derive(Clone)]
pub struct Board {
    /// The canvas owns the tool, and the tool has a board.
    canvas: WeakEntity<Canvas>,
    pub labels: Entity<Labels<BoxLabels>>,
    pub state: Entity<State>,
}

/// Starts anew with each folder and each mode.
pub struct State {
    /// Of the current image.
    pub index: usize,
    pub gesture: Gesture,
    pub classes: Classes,
    pub root: PathBuf,
    pub saver: Saver,
}

/// What gets the class that the user chooses.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Box {
        /// The number of the image.
        image: usize,
        index: usize,
        /// As it was when the user was asked.
        label: LabelBox,
    },
    /// The boxes to come.
    Drawing,
}

/// Why a class was not added.
#[derive(Debug, Clone, Copy)]
pub enum ClassProblem {
    /// The file of the classes cannot be read.
    Unreadable,
    /// It does not begin with the known classes any more.
    Changed,
}

impl ClassProblem {
    pub fn text(self) -> &'static str {
        match self {
            Self::Unreadable => texts::classes_unreadable(),
            Self::Changed => texts::classes_changed(),
        }
    }
}

/// The user wants to choose a class.
pub struct ChooseClass {
    pub target: Target,
    /// The mouse, in window coordinates.
    pub at: Point<Pixels>,
}

impl EventEmitter<ChooseClass> for State {}

impl State {
    pub fn new(
        root: PathBuf,
        saver: Saver,
        character_keys: CharacterKeys,
        cx: &mut Context<Self>,
    ) -> Self {
        let reading = cx.background_spawn({
            let (root, saver) = (root.clone(), saver.clone());
            async move { Classes::read(&root, &saver) }
        });
        cx.spawn(async move |this, cx| {
            let classes = reading.await;
            this.update(cx, |this, cx| {
                this.classes = classes;
                // Until now only the redaction could be chosen, and it stays.
                this.check_drawing_class();
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            index: 0,
            gesture: Gesture::new(character_keys),
            classes: Classes::default(),
            root,
            saver,
        }
    }

    /// What the key does now, as long as there is a picture.
    pub fn action(&self, key: &Keystroke, cx: &App) -> Option<Action> {
        let characters = self.gesture.character_keys();
        action(key, &self.classes, characters, Keys::current(cx))
    }

    /// The key of the command for the text of its button. `None` while the key does
    /// something else than `wanted`.
    pub fn shown_key(&self, command: Command, wanted: Action, cx: &App) -> Option<String> {
        let key = Keys::current(cx).key(command);
        (self.action(&keystroke(key), cx) == Some(wanted)).then(|| key_text(key))
    }

    /// Call it when the settings change. After that the user can still choose a
    /// disabled class with its shortcut.
    fn check_drawing_class(&mut self) {
        let class = self.gesture.drawing_class();
        let class = drawing_class(class, &self.classes.names, &self.classes.settings);
        self.gesture.set_drawing_class(class);
    }
}

impl Board {
    pub fn new(
        canvas: &Entity<Canvas>,
        labels: Entity<Labels<BoxLabels>>,
        state: Entity<State>,
    ) -> Self {
        Self {
            canvas: canvas.downgrade(),
            labels,
            state,
        }
    }

    /// Whether the picture is ready. Nothing can be edited before.
    pub fn has_picture(&self, cx: &App) -> bool {
        self.image_size(cx).is_some()
    }

    pub fn can_edit(&self, cx: &App) -> bool {
        let index = self.state.read(cx).index;
        self.has_picture(cx) && self.labels.read(cx).set().can_edit(index)
    }

    /// Lets the gesture see the current image.
    pub fn look<R>(
        &self,
        place: &Place,
        cx: &App,
        look: impl FnOnce(&Gesture, &Picture) -> R,
    ) -> R {
        let state = self.state.read(cx);
        let picture = self.picture(state.index, &state.classes.names, place, cx);
        look(&state.gesture, &picture)
    }

    /// Lets the gesture hear of the mouse and does what it asks for.
    pub fn hear(
        &self,
        place: &Place,
        cx: &mut App,
        hear: impl FnOnce(&mut Gesture, &Picture) -> Option<Wish>,
    ) {
        let wish = self.state.update(cx, |state, cx| {
            cx.notify();
            let picture = self.picture(state.index, &state.classes.names, place, cx);
            hear(&mut state.gesture, &picture)
        });
        if let Some(wish) = wish {
            self.grant(wish, Some(place), cx);
        }
    }

    /// For what the gesture does without looking at the image.
    pub fn tell<R>(&self, cx: &mut App, tell: impl FnOnce(&mut Gesture) -> R) -> R {
        self.state.update(cx, |state, cx| {
            cx.notify();
            tell(&mut state.gesture)
        })
    }

    /// Whether there was something to do, as far as that matters to others:
    /// without a selection, the key that deletes is free for them.
    pub fn act(&self, action: Action, cx: &mut App) -> bool {
        let wish = self.state.update(cx, |state, cx| {
            cx.notify();
            let boxes = boxes(self.labels.read(cx).set(), state.index);
            state.gesture.act(action, boxes)
        });
        let is_done = action != Action::Delete || wish.is_some();
        if let Some(wish) = wish {
            self.grant(wish, None, cx);
        }
        is_done
    }

    /// Asks the user for the class.
    pub fn choose_class(&self, target: Target, at: Point<Pixels>, cx: &mut App) {
        self.state
            .update(cx, |_, cx| cx.emit(ChooseClass { target, at }));
    }

    /// Does nothing when the box is not there any more or has changed since.
    pub fn give_class(&self, class: u32, target: &Target, cx: &mut App) {
        match target {
            Target::Drawing => self.tell(cx, |gesture| gesture.set_drawing_class(class)),
            Target::Box { index, .. } => {
                if self.box_target(*index, cx).as_ref() == Some(target) {
                    self.grant(Wish::Edit(Edit::SetClass(*index, class)), None, cx);
                }
            }
        }
    }

    pub fn save_class_settings(&self, settings: ClassSettings, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state
                .saver
                .save_class_settings(&state.root, settings.clone());
            state.classes.settings = settings;
            state.check_drawing_class();
            cx.notify();
        });
    }

    /// Adds a class to `text`, which is what the file of the classes says now,
    /// and returns its number.
    pub fn add_class(
        &self,
        text: io::Result<Option<String>>,
        name: &str,
        cx: &mut App,
    ) -> Result<u32, ClassProblem> {
        let text = text.map_err(|_| ClassProblem::Unreadable)?;
        self.state.update(cx, |state, cx| {
            let known = &state.classes.names;
            let added =
                add_class(&text.unwrap_or_default(), known, name).ok_or(ClassProblem::Changed)?;
            if added.text.is_some() {
                state.saver.save(&classes_file(&state.root), added.text);
            }
            state.classes.names = added.names;
            cx.notify();
            Ok(added.class)
        })
    }

    /// A box of the current image.
    pub fn box_target(&self, index: usize, cx: &App) -> Option<Target> {
        let image = self.state.read(cx).index;
        let label = boxes(self.labels.read(cx).set(), image).get(index)?;
        Some(Target::Box {
            image,
            index,
            label: label.clone(),
        })
    }

    /// `place` is there when the wish came from the mouse on the canvas.
    fn grant(&self, wish: Wish, place: Option<&Place>, cx: &mut App) {
        let Some(image) = self.image_size(cx) else {
            return;
        };
        let index = self.state.read(cx).index;
        match wish {
            Wish::Edit(edit) => {
                let set = self.labels.read(cx).set();
                let Label::Ready(before) = set.get(index) else {
                    return;
                };
                let Some(new) = apply(&edit, before, image) else {
                    return;
                };
                let count = new.boxes.len();
                if self.change(cx, |set| set.edit(index, new)) {
                    self.tell(cx, |gesture| gesture.edited(&edit, count));
                }
            }
            Wish::Undo => {
                if self.change(cx, |set| set.undo(index)) {
                    self.tell(cx, Gesture::restored);
                }
            }
            Wish::Redo => {
                if self.change(cx, |set| set.redo(index)) {
                    self.tell(cx, Gesture::restored);
                }
            }
            Wish::ChooseBoxClass { index, at } => {
                if let (Some(place), Some(target)) = (place, self.box_target(index, cx)) {
                    self.choose_class(target, in_window(at, place.area), cx);
                }
            }
            Wish::ChooseDrawingClass { at } => {
                if let Some(place) = place {
                    self.choose_class(Target::Drawing, in_window(at, place.area), cx);
                }
            }
        }
    }

    /// Lets the user draw on an image whose label is not one with boxes. The file
    /// stays as it is until the first edit.
    pub fn start_over(&self, index: usize, cx: &mut App) {
        self.labels.update(cx, |labels, cx| {
            labels.change(cx, |set| set.start_over(index));
        });
    }

    /// The set itself refuses to change labels that cannot be edited.
    fn change(&self, cx: &mut App, change: impl FnOnce(&mut LabelSet<BoxLabels>) -> bool) -> bool {
        self.labels
            .update(cx, |labels, cx| labels.change(cx, change))
    }

    fn picture<'a>(
        &self,
        index: usize,
        names: &'a [String],
        place: &'a Place,
        cx: &'a App,
    ) -> Picture<'a> {
        let set = self.labels.read(cx).set();
        Picture {
            place,
            boxes: boxes(set, index),
            names,
            can_edit: set.can_edit(index),
        }
    }

    fn image_size(&self, cx: &App) -> Option<(u32, u32)> {
        self.canvas.upgrade()?.read(cx).image_size()
    }
}

pub fn boxes(set: &LabelSet<BoxLabels>, index: usize) -> &[LabelBox] {
    match set.get(index) {
        Label::Ready(labels) => &labels.boxes,
        _ => &[],
    }
}
