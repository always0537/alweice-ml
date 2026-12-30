//! The dialog with the numbers of a whole folder. What is counted is up to the mode.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::button::Button;
use gpui_kit::component::chart::PieChart;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Hsla, Pixels, SharedString, Subscription, Task,
    TestSupportExt, Window, div, px, rgb,
};

use crate::colors::Rgb;
use crate::dialog::closer;
use crate::labels::Labels;
use crate::texts;
use crate::totals::{Count, Totals};

const WIDTH: Pixels = px(640.0);
const MAX_GROUPS_HEIGHT: Pixels = px(420.0);
const PIE: Pixels = px(168.0);
/// Leaves room for the slice under the mouse, which moves out.
const PIE_RADIUS: f32 = 76.0;
const PIE_HOLE: f32 = 0.6;
const DOT: Pixels = px(10.0);
const SWATCH: Pixels = px(20.0);
const GRAY: u32 = 0x71717a;
const SECOND: Duration = Duration::from_secs(1);
/// Of the ids of the rows, for each group.
const ROWS: usize = 1000;

/// What the dialog shows, except for what is the same in every mode.
pub struct Statistics {
    pub title: &'static str,
    /// The name of the number, and the number.
    pub total: (&'static str, usize),
    /// The name of the rate, and what to divide by the hours.
    pub per_hour: (&'static str, usize),
    pub groups: Vec<Group>,
    pub uncounted: usize,
    /// Shown instead of the groups when all of their rows are 0. With `None` the
    /// groups are shown anyway.
    pub empty: Option<&'static str>,
}

/// Rows whose shares add up to 100%.
pub struct Group {
    pub heading: Option<Heading>,
    /// The names of the columns: what the rows are, and their numbers.
    pub columns: Option<(&'static str, &'static str)>,
    /// In the middle of the pie.
    pub center: Option<SharedString>,
    pub rows: Vec<Row>,
}

pub struct Heading {
    pub name: SharedString,
    pub kind: &'static str,
    /// The name of the sum of the rows.
    pub total: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: SharedString,
    /// `None` when it is not known.
    pub color: Option<Rgb>,
    /// Shows the color instead of the name.
    pub swatch: bool,
    pub count: usize,
}

/// The totals of the labels, calculated once after each change of them and not while
/// something is drawn.
pub struct Summary<K> {
    pub totals: Totals<K>,
    /// How many labels are read.
    pub read: usize,
    /// How many images there are, without the deleted ones.
    pub images: usize,
}

impl<K: Ord + 'static> Summary<K> {
    /// Everything is added up again each time. Adding only the difference would keep
    /// a number wrong forever after one mistake.
    pub fn watch<D: Clone + PartialEq + Default + Send + 'static>(
        labels: &Entity<Labels<D>>,
        count: impl Fn(&D) -> Count<K> + 'static,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            let this = Self::new(labels.read(cx), &count);
            cx.observe(labels, move |this, labels, cx| {
                *this = Self::new(labels.read(cx), &count);
                cx.notify();
            })
            .detach();
            this
        })
    }

    fn new<D: Clone + PartialEq + Default + Send + 'static>(
        labels: &Labels<D>,
        count: impl Fn(&D) -> Count<K>,
    ) -> Self {
        let set = labels.set();
        let (read, images) = labels.progress();
        Self {
            totals: Totals::new((0..set.count()).map(|index| set.get(index)), count),
            read,
            images,
        }
    }

    pub fn is_reading(&self) -> bool {
        self.read < self.images
    }
}

/// Opens the dialog, which stays up to date. `elapsed` is the one of the `Desk`, so
/// nothing of the main window may be updated during the call.
pub fn open<K: Ord + 'static>(
    summary: Entity<Summary<K>>,
    elapsed: Rc<dyn Fn(&App) -> Duration>,
    statistics: impl Fn(&Summary<K>, &App) -> Statistics + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let title = statistics(summary.read(cx), cx).title;
    let content = cx.new(|cx| Content::new(summary, elapsed, Box::new(statistics), cx));
    let close = closer(window, cx);
    let focus = cx.focus_handle();
    let body_focus = focus.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let [click, enter, escape] = [(); 3].map(|()| close.clone());
        dialog
            .w(WIDTH)
            .title(title)
            .close_button(false)
            .overlay_closable(false)
            .child(
                div()
                    .id("statistics")
                    .track_focus(&body_focus)
                    .child(content.clone())
                    .test_support(),
            )
            .footer(
                DialogFooter::new().child(
                    Button::new("statistics-close")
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
    focus.focus(window, cx);
}

#[allow(clippy::type_complexity)]
struct Content<K> {
    summary: Entity<Summary<K>>,
    elapsed: Rc<dyn Fn(&App) -> Duration>,
    statistics: Box<dyn Fn(&Summary<K>, &App) -> Statistics>,
    _summary_changed: Subscription,
    /// Shows the time that goes on. Ends with the dialog.
    _ticking: Task<()>,
}

impl<K: Ord + 'static> Content<K> {
    #[allow(clippy::type_complexity)]
    fn new(
        summary: Entity<Summary<K>>,
        elapsed: Rc<dyn Fn(&App) -> Duration>,
        statistics: Box<dyn Fn(&Summary<K>, &App) -> Statistics>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _summary_changed: cx.observe(&summary, |_, _, cx| cx.notify()),
            _ticking: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(SECOND).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }),
            summary,
            elapsed,
            statistics,
        }
    }
}

impl<K: Ord + 'static> Render for Content<K> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let summary = self.summary.read(cx);
        let statistics = (self.statistics)(summary, cx);
        let elapsed = (self.elapsed)(cx);
        let (total_name, total) = statistics.total;
        let (rate_name, rated) = statistics.per_hour;
        let numbers = [
            (
                "statistics-images",
                texts::image_total(),
                summary.images.to_string(),
            ),
            ("statistics-total", total_name, total.to_string()),
            ("statistics-time", texts::time_spent(), texts::time(elapsed)),
            (
                "statistics-rate",
                rate_name,
                texts::per_hour(rated, elapsed),
            ),
        ];
        let reading = summary
            .is_reading()
            .then(|| texts::still_reading(summary.read, summary.images));
        let uncounted = (statistics.uncounted > 0).then(|| texts::uncounted(statistics.uncounted));
        let is_empty = statistics
            .groups
            .iter()
            .all(|group| group.rows.iter().all(|row| row.count == 0));
        let groups = match statistics.empty.filter(|_| is_empty) {
            Some(text) => vec![message("statistics-empty", text.into(), cx).into_any_element()],
            None => statistics
                .groups
                .into_iter()
                .enumerate()
                .map(|(index, group)| group_view(index, group, cx).into_any_element())
                .collect(),
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .text_sm()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(numbers.map(|(id, name, value)| number(id, name, value, cx))),
            )
            .children(reading.map(|text| message("statistics-reading", text.into(), cx)))
            .children(uncounted.map(|text| message("statistics-uncounted", text.into(), cx)))
            .child(
                div()
                    .id("statistics-groups")
                    .max_h(MAX_GROUPS_HEIGHT)
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(groups),
            )
    }
}

fn number(id: &'static str, name: &'static str, value: String, cx: &App) -> impl IntoElement {
    div()
        .id(id)
        .aria_label(format!("{name} {value}"))
        .flex_1()
        .min_w_0()
        .px_3()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(name),
        )
        .child(div().text_lg().child(value))
        .test_support()
}

fn message(id: &'static str, text: SharedString, cx: &App) -> impl IntoElement {
    div()
        .id(id)
        .aria_label(text.clone())
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .test_support()
}

fn group_view(index: usize, group: Group, cx: &App) -> impl IntoElement {
    let sum = group.rows.iter().map(|row| row.count).sum();
    let muted = cx.theme().muted_foreground;
    let pie = if sum == 0 {
        div()
            .id(("statistics-no-data", index))
            .aria_label(texts::no_data())
            .flex_none()
            .size(PIE)
            .flex()
            .items_center()
            .justify_center()
            .text_color(muted)
            .child(texts::no_data())
            .test_support()
            .into_any_element()
    } else {
        pie(index, &group.rows, sum, group.center)
    };
    let columns = group.columns.map(|(name, count)| {
        div()
            .flex()
            .justify_between()
            .text_xs()
            .text_color(muted)
            .child(name)
            .child(count)
    });
    let rows = group
        .rows
        .into_iter()
        .enumerate()
        .map(|(row_index, row)| row_view(index * ROWS + row_index, row, sum, cx));
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap_2()
        .children(
            group
                .heading
                .map(|heading| heading_view(index, heading, sum, cx)),
        )
        .child(
            div().flex().items_start().gap_4().child(pie).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(columns)
                    .children(rows),
            ),
        )
}

fn heading_view(index: usize, heading: Heading, sum: usize, cx: &App) -> impl IntoElement {
    let Heading { name, kind, total } = heading;
    let total = format!("{total} {sum}");
    let muted = cx.theme().muted_foreground;
    div()
        .id(("statistics-group", index))
        .aria_label(format!("{name} {kind} {total}"))
        .flex()
        .items_center()
        .gap_2()
        .child(div().min_w_0().truncate().child(name))
        .child(div().flex_none().text_xs().text_color(muted).child(kind))
        .child(div().flex_1())
        .child(div().flex_none().text_xs().text_color(muted).child(total))
        .test_support()
}

fn pie(index: usize, rows: &[Row], sum: usize, center: Option<SharedString>) -> AnyElement {
    let slices: Vec<_> = rows.iter().filter(|row| row.count > 0).cloned().collect();
    let shares: Vec<_> = slices
        .iter()
        .map(|row| format!("{} {}", row.name, texts::percent(row.count, sum)))
        .collect();
    let chart = PieChart::new(slices)
        .id(("statistics-pie-chart", index))
        .value(|row| row.count as f32)
        .color(|row| color(row.color))
        .outer_radius(PIE_RADIUS)
        .inner_radius_ratio(PIE_HOLE)
        .tooltip_name(|row| row.name.clone())
        .tooltip_value(move |row, _, _| {
            format!("{} {}", row.count, texts::percent(row.count, sum)).into()
        })
        .appear(false);
    div()
        .id(("statistics-pie", index))
        .aria_label(shares.join(texts::separator()))
        .relative()
        .flex_none()
        .size(PIE)
        .child(chart)
        .children(center.map(|text| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(text)
        }))
        .test_support()
        .into_any_element()
}

fn row_view(id: usize, row: Row, sum: usize, cx: &App) -> impl IntoElement {
    let percent = texts::percent(row.count, sum);
    let name = row.name.clone();
    div()
        .id(("statistics-row", id))
        .aria_label(format!("{name} {} {percent}", row.count))
        .flex()
        .items_center()
        .gap_2()
        .map(|this| {
            if row.swatch {
                let swatch = div()
                    .id(("statistics-swatch", id))
                    .flex_none()
                    .size(SWATCH)
                    .rounded(SWATCH / 4.0)
                    .border_1()
                    .border_color(rgb(GRAY))
                    .when(row.color.is_some(), |this| this.bg(color(row.color)))
                    .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx));
                this.child(swatch).child(div().flex_1())
            } else {
                let dot = div()
                    .flex_none()
                    .size(DOT)
                    .rounded_full()
                    .bg(color(row.color));
                this.child(dot)
                    .child(div().flex_1().min_w_0().truncate().child(name))
            }
        })
        .child(div().flex_none().child(row.count.to_string()))
        .child(
            div()
                .flex_none()
                .w_16()
                .text_right()
                .text_color(cx.theme().muted_foreground)
                .child(percent),
        )
        .test_support()
}

/// Gray when it is not known.
fn color(color: Option<Rgb>) -> Hsla {
    let color = color.map_or(GRAY, |[red, green, blue]| {
        u32::from_be_bytes([0, red, green, blue])
    });
    rgb(color).into()
}
