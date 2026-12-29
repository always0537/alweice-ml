//! What the mouse and the commands of the user mean. It knows what is selected
//! and what is going on, but not the labels: it asks for edits, and whoever
//! makes them tells it how they went.

#[cfg(test)]
mod tests;

use std::mem;

use gpui_kit::CursorStyle;
use ml_label::LabelBox;
use ml_ui::Place;
use ml_ui::view::Point;

use crate::edit::Edit;
use crate::shape::{Handle, ROUNDING, Rect, box_at};
use crate::tag::{tag_area, tag_text};

/// In canvas pixels. A mouse that moved further is dragging, not clicking.
const CLICK_DISTANCE: f64 = 5.0;

/// In canvas pixels. A hand shakes this much during a click on a box or a handle.
/// It is less than `CLICK_DISTANCE`, so that small corrections stay possible.
const SHAKE_DISTANCE: f64 = 2.0;

/// The mouse comes in `f32` window coordinates, so distances are less exact than
/// the ones that only go through the view.
const MOUSE_ROUNDING: f64 = 1e-3;

/// In canvas pixels. A smaller box is an accident.
const MIN_SIZE: f64 = 6.0;

/// The image as it is now.
pub struct Picture<'a> {
    pub place: &'a Place,
    pub boxes: &'a [LabelBox],
    /// The names of the classes.
    pub names: &'a [String],
    pub can_edit: bool,
}

impl Picture<'_> {
    fn to_image(&self, at: Point) -> Point {
        self.place.view.to_image(at)
    }

    fn box_at(&self, at: Point) -> Option<usize> {
        box_at(at, self.boxes, self.place.view, self.place.image)
    }
}

/// What the user wants to happen.
#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    Edit(Edit),
    Undo,
    Redo,
    /// Give this box another class. `at` is the mouse, in canvas coordinates.
    ChooseBoxClass {
        index: usize,
        at: Point,
    },
    /// Choose the class of the boxes to come.
    ChooseDrawingClass {
        at: Point,
    },
}

/// What a key or a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// One step back: out of what is going on, the erasing or the selection.
    Leave,
    Undo,
    Redo,
    ToggleCrosshair,
    NextVisibility,
    Clear,
    Delete,
    SelectPrevious,
    SelectNext,
    ToggleErasing,
    SetClass(u32),
    /// Pauses the keys of the characters, or goes on with them.
    ToggleCharacters,
    /// For a key that nobody else may use either.
    Nothing,
}

/// Whether typing a character chooses the class with that name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterKeys {
    /// The mode does not have them.
    None,
    On,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    All,
    WithoutTags,
    /// The boxes cannot be reached with the mouse either.
    Hidden,
}

impl Visibility {
    fn next(self) -> Self {
        match self {
            Self::All => Self::WithoutTags,
            Self::WithoutTags => Self::Hidden,
            Self::Hidden => Self::All,
        }
    }
}

/// Where the left button went down.
#[derive(Debug, Clone, Copy)]
struct Start {
    /// The view may change before the button is released.
    image: Point,
    canvas: Point,
}

impl Start {
    fn is_click(self, at: Point) -> bool {
        is_within(CLICK_DISTANCE, self.canvas, at)
    }

    /// In image pixels.
    fn rect_to(self, at: Point, picture: &Picture) -> Rect {
        Rect::between(self.image, picture.to_image(at))
    }
}

/// Tells a drag of a box or a handle from a shaky click on it.
struct Drag {
    /// Where the button went down, in canvas coordinates.
    start: Point,
    has_begun: bool,
}

impl Drag {
    fn new(start: Point) -> Self {
        Self {
            start,
            has_begun: false,
        }
    }

    /// Once it has begun, it goes on also when the mouse comes back.
    fn reaches(&mut self, at: Point) -> bool {
        self.has_begun |= !is_within(SHAKE_DISTANCE, self.start, at);
        self.has_begun
    }
}

enum State {
    Idle,
    /// The button is down, and it is still open whether this is a click.
    Pressed(Start),
    Drawing(Start),
    /// The first corner was clicked.
    Placed(Start),
    Moving {
        index: usize,
        /// From the center of the box to the mouse, in image pixels.
        grab: Point,
        moved: LabelBox,
        drag: Drag,
    },
    Resizing {
        index: usize,
        handle: Handle,
        /// In image pixels.
        before: Rect,
        resized: Rect,
        drag: Drag,
    },
    Erasing(Start),
}

pub struct Gesture {
    state: State,
    selected: Option<usize>,
    hovered: Option<usize>,
    /// In canvas coordinates. `None` while it is somewhere else.
    mouse: Option<Point>,
    visibility: Visibility,
    crosshair: bool,
    erasing: bool,
    drawing_class: u32,
    character_keys: CharacterKeys,
}

impl Gesture {
    pub fn new(character_keys: CharacterKeys) -> Self {
        Self {
            state: State::Idle,
            selected: None,
            hovered: None,
            mouse: None,
            visibility: Visibility::All,
            crosshair: true,
            erasing: false,
            drawing_class: 0,
            character_keys,
        }
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn hovered(&self) -> Option<usize> {
        self.hovered
    }

    pub fn visibility(&self) -> Visibility {
        self.visibility
    }

    pub fn is_erasing(&self) -> bool {
        self.erasing
    }

    pub fn has_crosshair(&self) -> bool {
        self.crosshair
    }

    pub fn drawing_class(&self) -> u32 {
        self.drawing_class
    }

    pub fn character_keys(&self) -> CharacterKeys {
        self.character_keys
    }

    pub fn mouse(&self) -> Option<Point> {
        self.mouse
    }

    /// The left button.
    pub fn mouse_down(&mut self, at: Point, ctrl: bool, picture: &Picture) -> Option<Wish> {
        self.mouse = Some(at);
        if !picture.can_edit {
            return None;
        }
        let start = Start {
            image: picture.to_image(at),
            canvas: at,
        };
        if self.erasing {
            if !self.is_hidden() {
                self.state = State::Erasing(start);
            }
            return None;
        }
        if let State::Placed(first) = self.state {
            self.state = State::Idle;
            return self.draw(first, at, picture);
        }
        if !ctrl && !self.is_hidden() {
            if let Some((index, handle)) = self.handle_at(at, picture) {
                let before = Rect::of(&picture.boxes[index], picture.place.image);
                self.state = State::Resizing {
                    index,
                    handle,
                    before,
                    resized: before,
                    drag: Drag::new(at),
                };
                return None;
            }
            if let Some(index) = picture.box_at(at) {
                if self.selected == Some(index) {
                    self.state = moving(index, at, picture);
                } else {
                    self.selected = Some(index);
                }
                return None;
            }
        }
        self.selected = None;
        self.hovered = None;
        self.state = State::Pressed(start);
        None
    }

    pub fn mouse_move(&mut self, at: Point, ctrl: bool, picture: &Picture) {
        self.mouse = Some(at);
        self.follow(at, picture);
        if matches!(self.state, State::Idle | State::Placed(_)) {
            let can_hover = !ctrl && !self.erasing && !self.is_hidden();
            self.hovered = picture.box_at(at).filter(|_| can_hover);
        }
    }

    pub fn mouse_up(&mut self, at: Point, picture: &Picture) -> Option<Wish> {
        self.mouse = Some(at);
        self.follow(at, picture);
        let touched = self.touched(picture);
        match mem::replace(&mut self.state, State::Idle) {
            State::Idle => None,
            State::Pressed(start) | State::Placed(start) => {
                self.state = State::Placed(start);
                None
            }
            State::Drawing(start) => self.draw(start, at, picture),
            State::Moving { index, moved, .. } => Some(Wish::Edit(Edit::Reshape(index, moved))),
            State::Resizing { index, resized, .. } => {
                let class = picture.boxes.get(index)?.class;
                let shape = large_enough(resized, class, picture)?;
                Some(Wish::Edit(Edit::Reshape(index, shape)))
            }
            State::Erasing(_) => (!touched.is_empty()).then_some(Wish::Edit(Edit::Remove(touched))),
        }
    }

    /// Whether the right button is used up.
    pub fn right_down(&mut self) -> bool {
        let erases = matches!(self.state, State::Erasing(_));
        if erases {
            self.cancel();
        }
        erases
    }

    pub fn right_click(&mut self, at: Point, picture: &Picture) -> Option<Wish> {
        if !picture.can_edit {
            return None;
        }
        if !matches!(self.state, State::Idle) {
            self.cancel();
            return None;
        }
        let Some(index) = picture.box_at(at).filter(|_| !self.is_hidden()) else {
            self.selected = None;
            return Some(Wish::ChooseDrawingClass { at });
        };
        if self.selected.is_some_and(|selected| selected != index) {
            self.selected = Some(index);
            return None;
        }
        if self.is_on_tag(index, at, picture) {
            return Some(Wish::ChooseBoxClass { index, at });
        }
        Some(Wish::Edit(Edit::Remove(vec![index])))
    }

    /// The mouse came to a box, or left it, somewhere else than on the canvas.
    pub fn hover(&mut self, index: usize, is_over: bool) {
        if is_over && matches!(self.state, State::Idle | State::Placed(_)) {
            self.hovered = Some(index);
        } else if !is_over && self.hovered == Some(index) {
            // Not when the mouse is over another one already.
            self.hovered = None;
        }
    }

    /// Forgets what is going on.
    pub fn cancel(&mut self) {
        self.state = State::Idle;
    }

    pub fn mouse_left(&mut self) {
        self.mouse = None;
        self.hovered = None;
    }

    pub fn another_image(&mut self) {
        self.cancel();
        self.selected = None;
        self.hovered = None;
    }

    /// `boxes` are the ones of the current image.
    pub fn act(&mut self, action: Action, boxes: &[LabelBox]) -> Option<Wish> {
        match action {
            Action::Leave => {
                if !matches!(self.state, State::Idle) {
                    self.cancel();
                } else if self.erasing {
                    self.toggle_erasing();
                } else {
                    self.selected = None;
                }
                None
            }
            Action::Undo => {
                self.cancel();
                Some(Wish::Undo)
            }
            Action::Redo => {
                self.cancel();
                Some(Wish::Redo)
            }
            Action::ToggleCrosshair => {
                self.crosshair = !self.crosshair;
                None
            }
            Action::NextVisibility => {
                self.visibility = self.visibility.next();
                if self.is_hidden() {
                    self.hovered = None;
                }
                None
            }
            Action::Clear => {
                if boxes.is_empty() {
                    return None;
                }
                self.cancel();
                Some(Wish::Edit(Edit::Remove((0..boxes.len()).collect())))
            }
            Action::Delete => {
                self.cancel();
                Some(Wish::Edit(Edit::Remove(vec![self.selected?])))
            }
            Action::SelectPrevious => {
                let last = boxes.len().checked_sub(1)?;
                let previous = self.selected.and_then(|index| index.checked_sub(1));
                self.select(previous.unwrap_or(last));
                None
            }
            Action::SelectNext => {
                let last = boxes.len().checked_sub(1)?;
                let next = self.selected.filter(|index| *index < last);
                self.select(next.map_or(0, |index| index + 1));
                None
            }
            Action::ToggleErasing => {
                self.toggle_erasing();
                None
            }
            Action::SetClass(class) => self.set_class(class),
            Action::ToggleCharacters => {
                self.character_keys = match self.character_keys {
                    CharacterKeys::None => CharacterKeys::None,
                    CharacterKeys::On => CharacterKeys::Paused,
                    CharacterKeys::Paused => CharacterKeys::On,
                };
                None
            }
            Action::Nothing => None,
        }
    }

    pub fn set_drawing_class(&mut self, class: u32) {
        self.drawing_class = class;
    }

    /// Of the selected box, or else of the boxes to come. A box that is being
    /// drawn gets it too.
    pub fn set_class(&mut self, class: u32) -> Option<Wish> {
        if let Some(index) = self.selected {
            return Some(Wish::Edit(Edit::SetClass(index, class)));
        }
        self.set_drawing_class(class);
        None
    }

    /// The edit was made, and there are `count` boxes now.
    pub fn edited(&mut self, edit: &Edit, count: usize) {
        self.hovered = None;
        match edit {
            Edit::Add(_) => self.selected = count.checked_sub(1),
            Edit::Reshape(..) | Edit::SetClass(..) => {}
            Edit::Remove(_) => self.selected = None,
        }
    }

    /// An edit was undone or redone.
    pub fn restored(&mut self) {
        self.hovered = None;
        self.selected = None;
    }

    pub fn cursor(&self, at: Point, ctrl: bool, picture: &Picture) -> CursorStyle {
        if !picture.can_edit {
            return CursorStyle::Arrow;
        }
        if self.erasing {
            return CursorStyle::Crosshair;
        }
        match self.state {
            State::Moving { .. } => return CursorStyle::PointingHand,
            State::Resizing { handle, .. } => return handle_cursor(handle),
            State::Drawing(_) | State::Placed(_) => return CursorStyle::Crosshair,
            State::Idle | State::Pressed(_) | State::Erasing(_) => {}
        }
        if ctrl {
            return CursorStyle::Crosshair;
        }
        if let Some((_, handle)) = self.handle_at(at, picture) {
            return handle_cursor(handle);
        }
        match self.hovered {
            Some(_) => CursorStyle::PointingHand,
            None => CursorStyle::Crosshair,
        }
    }

    /// In image pixels, where the box is while it is moved or resized.
    pub fn rect_of(&self, index: usize, label: &LabelBox, image: (u32, u32)) -> Rect {
        match &self.state {
            State::Moving {
                index: moving,
                moved,
                ..
            } if *moving == index => Rect::of(moved, image),
            State::Resizing {
                index: resizing,
                resized,
                ..
            } if *resizing == index => *resized,
            _ => Rect::of(label, image),
        }
    }

    /// The box that is being drawn, in canvas pixels.
    pub fn drawn(&self, picture: &Picture) -> Option<Rect> {
        let (State::Drawing(start) | State::Placed(start)) = self.state else {
            return None;
        };
        let rect = start.rect_to(self.mouse?, picture);
        Some(rect.to_canvas(picture.place.view))
    }

    /// The part of the canvas that is being erased.
    pub fn erased(&self, picture: &Picture) -> Option<Rect> {
        let State::Erasing(start) = self.state else {
            return None;
        };
        let at = self.mouse.filter(|at| !start.is_click(*at))?;
        Some(start.rect_to(at, picture).to_canvas(picture.place.view))
    }

    /// The boxes that are erased when the button is released now.
    pub fn touched(&self, picture: &Picture) -> Vec<usize> {
        let Some(erased) = self.erased(picture).filter(|_| !self.is_hidden()) else {
            return Vec::new();
        };
        let Place { view, image, .. } = *picture.place;
        (0..picture.boxes.len())
            .filter(|index| {
                let rect = Rect::of(&picture.boxes[*index], image);
                rect.to_canvas(view).touches(erased)
            })
            .collect()
    }

    /// Lets the box follow the mouse.
    fn follow(&mut self, at: Point, picture: &Picture) {
        let mouse = picture.to_image(at);
        match &mut self.state {
            State::Pressed(start) if !start.is_click(at) => {
                self.state = State::Drawing(*start);
            }
            State::Moving {
                grab, moved, drag, ..
            } => {
                if drag.reaches(at) {
                    let (width, height) = picture.place.image;
                    moved.x = keep_inside(mouse.x - grab.x, moved.width, width);
                    moved.y = keep_inside(mouse.y - grab.y, moved.height, height);
                }
            }
            State::Resizing {
                handle,
                before,
                resized,
                drag,
                ..
            } => {
                if drag.reaches(at) {
                    *resized = handle.drag(*before, mouse).cut(picture.place.image);
                }
            }
            _ => {}
        }
    }

    fn draw(&self, start: Start, at: Point, picture: &Picture) -> Option<Wish> {
        let rect = start.rect_to(at, picture).cut(picture.place.image);
        let label = large_enough(rect, self.drawing_class, picture)?;
        Some(Wish::Edit(Edit::Add(label)))
    }

    pub fn select(&mut self, index: usize) {
        self.cancel();
        self.selected = Some(index);
    }

    fn toggle_erasing(&mut self) {
        self.cancel();
        self.erasing = !self.erasing;
        self.selected = None;
        self.hovered = None;
    }

    fn is_hidden(&self) -> bool {
        self.visibility == Visibility::Hidden
    }

    /// Only the selected box has handles.
    fn handle_at(&self, at: Point, picture: &Picture) -> Option<(usize, Handle)> {
        let index = self.selected.filter(|_| !self.is_hidden())?;
        let rect = Rect::of(picture.boxes.get(index)?, picture.place.image);
        let handle = Handle::at(at, rect.to_canvas(picture.place.view))?;
        Some((index, handle))
    }

    fn is_on_tag(&self, index: usize, at: Point, picture: &Picture) -> bool {
        let label = &picture.boxes[index];
        let rect = Rect::of(label, picture.place.image).to_canvas(picture.place.view);
        self.visibility == Visibility::All
            && tag_text(label, picture.names).is_some_and(|text| tag_area(rect, &text).contains(at))
    }
}

fn moving(index: usize, at: Point, picture: &Picture) -> State {
    let label = &picture.boxes[index];
    let (width, height) = picture.place.image;
    let mouse = picture.to_image(at);
    State::Moving {
        index,
        grab: Point {
            x: mouse.x - label.x * f64::from(width),
            y: mouse.y - label.y * f64::from(height),
        },
        moved: label.clone(),
        drag: Drag::new(at),
    }
}

fn is_within(distance: f64, a: Point, b: Point) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= distance + MOUSE_ROUNDING
}

/// `center` is in pixels, `length` and the result are fractions of `size`. Not
/// `f64::clamp`: a box in a file may be slightly larger than the image, and
/// `clamp` panics when the limits cross.
fn keep_inside(center: f64, length: f64, size: u32) -> f64 {
    let size = f64::from(size);
    let half = length * size / 2.0;
    center.min(size - half).max(half) / size
}

/// `rect` is in image pixels.
fn large_enough(rect: Rect, class: u32, picture: &Picture) -> Option<LabelBox> {
    let scale = picture.place.view.scale;
    let shown = rect.width().min(rect.height()) * scale;
    if shown < MIN_SIZE - ROUNDING {
        return None;
    }
    let Rect {
        left,
        top,
        right,
        bottom,
    } = rect;
    LabelBox::from_pixels(class, left, top, right, bottom, picture.place.image)
}

fn handle_cursor(handle: Handle) -> CursorStyle {
    match handle {
        Handle::TopLeft | Handle::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        Handle::TopRight | Handle::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
        Handle::Top | Handle::Bottom => CursorStyle::ResizeUpDown,
        Handle::Left | Handle::Right => CursorStyle::ResizeLeftRight,
    }
}
