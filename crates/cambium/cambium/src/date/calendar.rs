//! A month of days to pick one from.
//!
//! The arrow keys go from day to day and from week to week, Page Up and Page Down from month to
//! month, and with Shift from year to year.
use meristem::ViewSequence;

use super::{Date, DateFormat, Weekday};
use crate::runner::ItemFocus;
use crate::{
    AnyView, El, FocusEvent, FocusPhase, GenetCtx, GenetElement, ItemEvent, Key, KeyEvent, Keyed,
    NamedKey, PointerClick, button, el, focusable, on_click, on_focus, on_key, part, request_focus,
    with_ids,
};

pub type CalendarView = Box<dyn AnyView<Calendar, ItemEvent<Date>, GenetCtx, GenetElement>>;

#[derive(Clone, Debug)]
pub struct Calendar {
    pub format: DateFormat,
    /// The day that it is now. The calendar marks it, and starts there.
    pub today: Option<Date>,
    first: Date,
    last: Date,
    value: Option<Date>,
    /// The day that the keys have come to. The calendar shows its month.
    active: Date,
    /// Asks for the focus, until a day has it.
    pub(super) takes_focus: bool,
}

impl Calendar {
    /// Holds the days from the first to the last.
    ///
    /// # Panics
    ///
    /// If the last day comes before the first.
    pub fn new(first: Date, last: Date, today: Option<Date>) -> Self {
        assert!(first <= last, "a calendar has days in it");
        Self {
            format: DateFormat::default(),
            today,
            first,
            last,
            value: None,
            active: today.unwrap_or(first).clamp(first, last),
            takes_focus: false,
        }
    }

    #[must_use]
    pub fn with_format(self, format: DateFormat) -> Self {
        Self { format, ..self }
    }

    #[must_use]
    pub fn with_value(mut self, value: Option<Date>) -> Self {
        self.set(value);
        self
    }

    pub const fn first(&self) -> Date {
        self.first
    }

    pub const fn last(&self) -> Date {
        self.last
    }

    pub const fn value(&self) -> Option<Date> {
        self.value
    }

    /// The day that the keys have come to.
    pub const fn active(&self) -> Date {
        self.active
    }

    /// Picks a day and shows its month.
    pub fn set(&mut self, value: Option<Date>) {
        self.value = value;
        if let Some(day) = value {
            self.show(day);
        }
    }

    /// Goes to a day, or to the first or the last if it lies beyond them.
    pub fn show(&mut self, day: Date) {
        self.active = day.clamp(self.first, self.last);
    }

    /// How many days lie before one in its week.
    fn place_in_week(&self, day: Date) -> i64 {
        day.weekday().days_after(self.format.first_day)
    }

    fn leads_to(&self, event: &KeyEvent) -> Option<Date> {
        let mods = event.mods;
        let Key::Named(key) = event.key else {
            return None;
        };
        if event.is_shortcut() {
            return None;
        }
        let day = self.active;
        let months = if mods.shift { 12 } else { 1 };
        Some(match key {
            NamedKey::PageUp => day.plus_months(-months),
            NamedKey::PageDown => day.plus_months(months),
            _ if mods.shift => return None,
            NamedKey::ArrowLeft => day.plus_days(-1),
            NamedKey::ArrowRight => day.plus_days(1),
            NamedKey::ArrowUp => day.plus_days(-7),
            NamedKey::ArrowDown => day.plus_days(7),
            NamedKey::Home => day.plus_days(-self.place_in_week(day)),
            NamedKey::End => day.plus_days(6 - self.place_in_week(day)),
            _ => return None,
        })
    }

    fn key(&mut self, event: &KeyEvent, can_pick: bool) -> Option<ItemEvent<Date>> {
        if event.presses() {
            event.prevent_default();
            return can_pick.then(|| self.pick(self.active, ItemEvent::Entered));
        }
        let day = self.leads_to(event)?;
        event.prevent_default();
        self.show(day);
        event.prop.request_item_focus(ItemFocus::Stop);
        None
    }

    fn pick(&mut self, day: Date, how: fn(Date) -> ItemEvent<Date>) -> ItemEvent<Date> {
        self.set(Some(day));
        how(day)
    }

    fn day(&self, day: Date, is_usable: bool) -> CalendarView {
        let is_active = day == self.active;
        let is_picked = self.value == Some(day);
        let mut cell = el::<_, Self, ItemEvent<Date>>("div", day.day().to_string())
            .attr("class", "calendar-day")
            .attr("role", "gridcell")
            .attr("aria-label", self.format.say(day))
            .attr("aria-selected", if is_picked { "true" } else { "false" })
            .attr("tabindex", if is_active { "0" } else { "-1" });
        if self.today == Some(day) {
            cell = cell.attr("aria-current", "date");
        }
        if !is_usable {
            cell = cell.attr("aria-disabled", "true");
        }
        let cell = on_click(cell, move |calendar: &mut Self, _: PointerClick| {
            is_usable.then(|| calendar.pick(day, ItemEvent::Pressed))
        });
        let cell = on_focus(cell, move |calendar: &mut Self, focus: FocusEvent| {
            if focus.phase == FocusPhase::Gained {
                calendar.active = day;
                calendar.takes_focus = false;
            }
        });
        Box::new(request_focus(
            focusable(cell),
            is_active && self.takes_focus,
        ))
    }

    /// The days of the month in their weeks, with nothing where those of others would be.
    fn weeks(&self, usable: &dyn Fn(Date) -> bool) -> Keyed<Date, CalendarView> {
        let blank = || {
            let blank = el::<_, Self, ItemEvent<Date>>("div", ()).attr("role", "gridcell");
            Box::new(blank.attr("class", "calendar-blank")) as CalendarView
        };
        let first = self.active.first_of_month();
        let days = i64::from(self.active.last_of_month().day());
        let before = self.place_in_week(first);
        let week = |week: i64| {
            let cells: Vec<_> = (0..7)
                .map(|column| {
                    let at = week * 7 + column - before;
                    if !(0..days).contains(&at) {
                        return blank();
                    }
                    let day = first.plus_days(at);
                    let is_there = (self.first..=self.last).contains(&day);
                    self.day(day, is_there && usable(day))
                })
                .collect();
            let start = first.plus_days((week * 7 - before).max(0));
            let row = el::<_, Self, ItemEvent<Date>>("div", cells)
                .attr("class", "calendar-week")
                .attr("role", "row");
            (start, Box::new(row) as CalendarView)
        };
        (0..(before + days + 6) / 7).map(week).collect()
    }

    /// Goes to another month, if there are days of it to pick.
    fn way(&self, months: i32) -> CalendarView {
        let words = &self.format.words;
        let (sign, name) = match months {
            -12 => ("\u{ab}", &words.previous_year),
            -1 => ("\u{2039}", &words.previous_month),
            1 => ("\u{203a}", &words.next_month),
            _ => ("\u{bb}", &words.next_year),
        };
        let there = self.active.plus_months(months);
        let is_there = match months < 0 {
            true => there.last_of_month() >= self.first && there != self.active,
            false => there.first_of_month() <= self.last && there != self.active,
        };
        let way = button(sign, move |calendar: &mut Self, _: PointerClick| {
            calendar.show(calendar.active.plus_months(months));
        });
        Box::new(
            way.attr("class", "calendar-way")
                .attr("aria-label", name.clone())
                .disabled(!is_there),
        )
    }
}

/// The calendar, with a way to the months and years around the one that it shows. `usable` says
/// which of its days can be picked.
pub fn calendar(
    state: &Calendar,
    label: impl Into<String>,
    usable: impl Fn(Date) -> bool,
) -> CalendarView {
    let days = days(state, &usable).attr("role", "group");
    Box::new(with_ids(days.attr("aria-label", label.into())))
}

/// The calendar without a name of its own, for what has one around it.
pub(super) fn days(
    state: &Calendar,
    usable: &dyn Fn(Date) -> bool,
) -> El<
    impl ViewSequence<Calendar, ItemEvent<Date>, GenetCtx, GenetElement> + use<>,
    Calendar,
    ItemEvent<Date>,
> {
    // Screen readers say the month when it changes.
    let title = el::<_, Calendar, ItemEvent<Date>>("div", state.format.say_month(state.active))
        .attr("class", "calendar-title")
        .attr("id", part("title"))
        .attr("aria-live", "polite");
    let header = el::<_, Calendar, ItemEvent<Date>>(
        "div",
        (
            state.way(-12),
            state.way(-1),
            title,
            state.way(1),
            state.way(12),
        ),
    )
    .attr("class", "calendar-header");
    let start = state.format.first_day as usize;
    let names = (0..7).map(|column| {
        let weekday = Weekday::ALL[(start + column) % 7] as usize;
        el::<_, Calendar, ItemEvent<Date>>(
            "div",
            state.format.words.weekdays_short[weekday].clone(),
        )
        .attr("class", "calendar-weekday")
        .attr("role", "columnheader")
        .attr("aria-label", state.format.words.weekdays[weekday].clone())
    });
    let names = el::<_, Calendar, ItemEvent<Date>>("div", names.collect::<Vec<_>>())
        .attr("class", "calendar-week")
        .attr("role", "row");
    let can_pick = usable(state.active);
    let grid = el("div", (names, state.weeks(usable)))
        .attr("class", "calendar-grid")
        .attr("role", "grid")
        .attr("aria-labelledby", part("title"));
    let grid = on_key(grid, move |calendar: &mut Calendar, event: KeyEvent| {
        calendar.key(&event, can_pick)
    })
    .focusable(false);
    el("div", (header, grid)).attr("class", "calendar")
}

#[cfg(test)]
mod tests {
    use genet_scripted_dom::NodeId;

    use super::*;
    use crate::test_page::{Page, PageView};
    use crate::{Modifiers, lens, map_action};

    #[derive(Debug)]
    struct Picker {
        calendar: Calendar,
        heard: Vec<ItemEvent<Date>>,
    }

    fn date(text: &str) -> Date {
        Date::from_iso(text).unwrap_or_else(|| panic!("{text} is a date"))
    }

    /// Nobody can pick a Sunday.
    fn view(_: &Picker) -> PageView<Picker> {
        let calendar = lens(
            |state: &mut Calendar| {
                calendar(state, "Birthday", |day| day.weekday() != Weekday::Sunday)
            },
            |picker: &mut Picker| &mut picker.calendar,
        );
        Box::new(map_action(calendar, |picker: &mut Picker, event| {
            picker.heard.push(event);
        }))
    }

    fn page(format: DateFormat) -> Page<Picker> {
        let calendar = Calendar::new(
            date("2024-01-10"),
            date("2027-01-20"),
            Some(date("2026-12-25")),
        );
        let picker = Picker {
            calendar: calendar.with_format(format),
            heard: Vec::new(),
        };
        Page::new(picker, view)
    }

    impl Page<Picker> {
        fn on(&self) -> String {
            let focus = self.runner.focus().expect("a day has the focus");
            assert_eq!(self.role(focus).as_deref(), Some("gridcell"));
            self.name(focus)
        }

        fn day(&self, name: &str) -> NodeId {
            self.find("gridcell", name)
        }

        fn title(&self) -> String {
            self.name(self.the("grid"))
        }
    }

    #[test]
    fn it_lays_a_month_out_in_weeks() {
        let page_from = |first_day| {
            page(DateFormat {
                first_day,
                ..DateFormat::default()
            })
        };
        let weeks = |page: &Page<Picker>| {
            let rows = page.all("row");
            let words = |row: &NodeId| {
                let cells = page.within(*row);
                let mut words = Vec::new();
                for cell in cells {
                    if matches!(
                        page.role(cell).as_deref(),
                        Some("gridcell" | "columnheader")
                    ) {
                        words.push(page.text(cell));
                    }
                }
                words.join(" ")
            };
            rows.iter().map(words).collect::<Vec<_>>()
        };
        let monday = page_from(Weekday::Monday);
        assert_eq!(monday.title(), "December 2026");
        assert_eq!(
            weeks(&monday),
            [
                "Mo Tu We Th Fr Sa Su",
                " 1 2 3 4 5 6",
                "7 8 9 10 11 12 13",
                "14 15 16 17 18 19 20",
                "21 22 23 24 25 26 27",
                "28 29 30 31   ",
            ]
        );
        let sunday = page_from(Weekday::Sunday);
        assert_eq!(weeks(&sunday)[..2], ["Su Mo Tu We Th Fr Sa", "  1 2 3 4 5"]);
        assert_eq!(sunday.name(sunday.all("columnheader")[0]), "Sunday");
    }

    #[test]
    fn its_days_say_what_they_are() {
        let page = page(DateFormat::default());
        assert_eq!(page.name(page.the("group")), "Birthday");
        let today = page.day("Friday 25 December 2026");
        assert_eq!(page.attr(today, "aria-current").as_deref(), Some("date"));
        let sunday = page.day("Sunday 27 December 2026");
        assert_eq!(page.attr(sunday, "aria-disabled").as_deref(), Some("true"));
        let stops = page.runner.tab_stops();
        assert_eq!(stops.last(), Some(&today), "one stop for all the days");
        assert_eq!(stops.len(), 1 + 3, "there is no next year");
    }

    #[test]
    fn keys_go_from_day_to_day_and_from_month_to_month() {
        use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, End, Home, PageDown, PageUp};
        let mut page = page(DateFormat::default());
        let today = page.day("Friday 25 December 2026");
        page.focus(today);
        for (key, day) in [
            (Home, "Monday 21 December 2026"),
            (End, "Sunday 27 December 2026"),
            (ArrowRight, "Monday 28 December 2026"),
            (ArrowDown, "Monday 4 January 2027"),
            (ArrowLeft, "Sunday 3 January 2027"),
            (ArrowUp, "Sunday 27 December 2026"),
            (PageUp, "Friday 27 November 2026"),
            (PageDown, "Sunday 27 December 2026"),
            (PageDown, "Wednesday 20 January 2027"),
            (PageDown, "Wednesday 20 January 2027"),
        ] {
            assert!(page.press(key));
            assert_eq!(page.on(), day, "{key:?}");
        }
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        page.press_with(PageUp, shift);
        assert_eq!(page.on(), "Tuesday 20 January 2026");
        assert_eq!(page.title(), "January 2026");
        page.press_with(PageUp, shift);
        page.press_with(PageUp, shift);
        page.press(ArrowUp);
        assert_eq!(page.on(), "Saturday 13 January 2024");
        page.press(ArrowUp);
        assert_eq!(page.on(), "Wednesday 10 January 2024", "the first there is");
    }

    #[test]
    fn a_day_is_picked_by_a_press_and_by_enter() {
        let mut page = page(DateFormat::default());
        page.click(page.day("Sunday 6 December 2026"));
        assert!(page.state().heard.is_empty());
        page.click(page.day("Monday 7 December 2026"));
        page.focus(*page.runner.tab_stops().last().expect("the days"));
        assert_eq!(page.on(), "Monday 7 December 2026");
        page.press(NamedKey::ArrowLeft);
        assert!(page.press(NamedKey::Enter), "a Sunday still takes the key");
        page.press(NamedKey::ArrowLeft);
        page.press(NamedKey::Space);
        let [seventh, fifth] = ["2026-12-07", "2026-12-05"].map(date);
        let heard = [ItemEvent::Pressed(seventh), ItemEvent::Entered(fifth)];
        assert_eq!(page.state().heard, heard);
        let picked = page.day("Saturday 5 December 2026");
        assert_eq!(page.attr(picked, "aria-selected").as_deref(), Some("true"));
    }

    #[test]
    fn its_buttons_go_as_far_as_there_are_days() {
        let mut page = page(DateFormat::default());
        let button = |page: &Page<Picker>, name| page.find("button", name);
        let is_off =
            |page: &Page<Picker>, name| page.attr(button(page, name), "disabled").is_some();
        assert!(is_off(&page, "Next year"));
        page.click(button(&page, "Next month"));
        assert_eq!(page.title(), "January 2027");
        assert!(is_off(&page, "Next month"));
        for title in ["January 2026", "January 2025", "January 2024"] {
            page.click(button(&page, "Previous year"));
            assert_eq!(page.title(), title);
        }
        assert!(is_off(&page, "Previous month"));
        assert!(is_off(&page, "Previous year"));
    }
}
