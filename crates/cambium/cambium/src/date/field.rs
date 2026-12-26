//! A field for a date: three parts that a person types or steps, and a calendar to pick a day
//! from.
use super::calendar::days;
use super::{Calendar, Date, DateFormat, DatePart};
use crate::controls::{
    FieldSpec, SINGLE_LINE_FIELD_STYLE, TextFieldMode, TextInput, field_element,
};
use crate::pod::GenetElement;
use crate::styled_field::{FieldLook, field_children_with};
use crate::{
    AnyView, DISABLED_ATTRIBUTE, FocusEvent, FocusPhase, FocusWithin, GenetCtx, ItemEvent, Key,
    KeyEvent, NamedKey, Popover, PopoverEvent, PopoverState, PopoverView, StepEvent, TextCommand,
    ValueEvent, el, map_action, map_state, on_focus, on_focus_within, on_key, on_step, on_value,
    popover_with_icon, request_focus, with_ids,
};

pub type DateFieldView = Box<dyn AnyView<DateField, (), GenetCtx, GenetElement>>;

const PARTS: [DatePart; 3] = [DatePart::Year, DatePart::Month, DatePart::Day];

#[derive(Clone, Debug)]
pub struct DateField {
    /// Holds the format, the days that there are to choose from, and the one that was chosen.
    pub calendar: Calendar,
    /// What stands in the parts, in the order of [`PARTS`].
    texts: [TextInput; 3],
    /// It was left with something in it that is no date.
    refused: bool,
    /// The part that has the focus, and the one that is to get it.
    focused: Option<DatePart>,
    wanted: Option<DatePart>,
    popover: PopoverState,
}

impl DateField {
    /// Starts with the day that the calendar holds.
    pub fn new(calendar: Calendar) -> Self {
        let mut field = Self {
            texts: Default::default(),
            refused: false,
            focused: None,
            wanted: None,
            popover: PopoverState::default(),
            calendar,
        };
        field.set(field.calendar.value());
        field
    }

    /// The day, once the field holds a whole one that the calendar has.
    pub const fn value(&self) -> Option<Date> {
        self.calendar.value()
    }

    /// Whether the field was left with something in it that is no date.
    pub const fn is_refused(&self) -> bool {
        self.refused
    }

    pub const fn is_open(&self) -> bool {
        self.popover.open
    }

    pub fn is_empty(&self) -> bool {
        self.texts.iter().all(|text| text.text().is_empty())
    }

    pub fn is_read_only(&self) -> bool {
        self.texts[0].is_read_only()
    }

    /// A date that can only be read can still be copied.
    pub fn set_read_only(&mut self, on: bool) {
        for text in &mut self.texts {
            text.set_read_only(on);
        }
    }

    /// The text that is being edited, for what a host does with it.
    pub fn focused_text(&mut self) -> Option<&mut TextInput> {
        self.focused.map(|part| &mut self.texts[part as usize])
    }

    pub fn set(&mut self, value: Option<Date>) {
        for part in PARTS {
            let text = value.map(|day| DateFormat::write_part(part, part.of(day)));
            self.write(part, text.unwrap_or_default());
        }
        self.follow();
    }

    fn write(&mut self, part: DatePart, text: String) {
        let field = &mut self.texts[part as usize];
        let fixed = field.is_read_only();
        field.set_read_only(false);
        field.apply(TextCommand::ReplaceAll(text));
        field.set_read_only(fixed);
    }

    fn text(&self, part: DatePart) -> &str {
        self.texts[part as usize].text()
    }

    /// The number in a part, once it has all its digits.
    fn number(&self, part: DatePart) -> Option<i32> {
        let text = self.text(part);
        text.parse().ok().filter(|_| text.len() == part.digits())
    }

    /// The date that the parts make, wherever it lies.
    fn date(&self) -> Option<Date> {
        let [year, month, day] = PARTS.map(|part| self.number(part));
        Date::new(year?, month? as u8, day? as u8)
    }

    /// The parts have changed.
    fn follow(&mut self) {
        let days = self.calendar.first()..=self.calendar.last();
        self.calendar
            .set(self.date().filter(|day| days.contains(day)));
        self.refused = false;
    }

    /// The numbers that a part can hold.
    fn span(&self, part: DatePart) -> (i32, i32) {
        match part {
            DatePart::Year => (self.calendar.first().year(), self.calendar.last().year()),
            DatePart::Month => (1, 12),
            DatePart::Day => {
                // In a year that nobody has typed yet February may have 29 days.
                let year = self.number(DatePart::Year).unwrap_or(2000);
                let month = self.number(DatePart::Month).unwrap_or(1).clamp(1, 12);
                (1, i32::from(Date::days_in(year, month as u8)))
            },
        }
    }

    fn put(&mut self, part: DatePart, number: i32) {
        self.write(part, DateFormat::write_part(part, number));
        // The month that a step leads to may be shorter.
        if part != DatePart::Day && self.number(DatePart::Day) > Some(self.span(DatePart::Day).1) {
            let last = self.span(DatePart::Day).1;
            self.write(DatePart::Day, DateFormat::write_part(DatePart::Day, last));
        }
        self.follow();
    }

    /// Goes on from the number in the part, or starts with that of the day in the calendar. Steps
    /// of one go round, except through the years.
    fn step(&mut self, part: DatePart, by: i32) {
        let (first, last) = self.span(part);
        let next = match self.number(part) {
            None => part.of(self.calendar.active()),
            Some(number) if by.abs() == 1 && part != DatePart::Year => {
                first + (number - first + by).rem_euclid(last - first + 1)
            },
            Some(number) => number + by,
        };
        self.put(part, next.clamp(first, last));
        self.texts[part as usize].apply(TextCommand::SelectAll);
    }

    fn go(&mut self, from: DatePart, by: isize) {
        let parts = self.calendar.format.order.parts();
        let at = parts.iter().position(|part| *part == from);
        let there = at.and_then(|at| at.checked_add_signed(by));
        self.wanted = there.and_then(|there| parts.get(there)).copied();
    }

    fn key(&mut self, part: DatePart, event: &KeyEvent) {
        use NamedKey::{
            ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Backspace, Delete, End, Home, PageDown,
            PageUp,
        };
        let text = &self.texts[part as usize];
        let fixed = text.is_read_only();
        let alt = event.mods.alt && !event.mods.ctrl && !event.mods.meta;
        let key = match event.key {
            Key::Named(ArrowDown) if alt && !fixed => {
                self.open(PopoverEvent::Toggle);
                event.prevent_default();
                return;
            },
            Key::Named(key)
                if text.composition().is_none() && !event.is_shortcut() && !event.mods.shift =>
            {
                Some(key)
            },
            _ => None,
        };
        let page = match part {
            DatePart::Year => 10,
            DatePart::Month => 3,
            DatePart::Day => 7,
        };
        match key {
            Some(ArrowLeft) => self.go(part, -1),
            Some(ArrowRight) => self.go(part, 1),
            Some(ArrowUp) if !fixed => self.step(part, 1),
            Some(ArrowDown) if !fixed => self.step(part, -1),
            Some(PageUp) if !fixed => self.step(part, page),
            Some(PageDown) if !fixed => self.step(part, -page),
            Some(Home) if !fixed => self.put(part, self.span(part).0),
            Some(End) if !fixed => self.put(part, self.span(part).1),
            Some(Backspace) if !fixed && text.text().is_empty() => self.go(part, -1),
            Some(Backspace | Delete) if !fixed => {
                self.write(part, String::new());
                self.follow();
            },
            _ => return self.type_in(part, event),
        }
        event.prevent_default();
    }

    fn type_in(&mut self, part: DatePart, event: &KeyEvent) {
        let at = part as usize;
        let before = self.texts[at].text().to_owned();
        self.texts[at].apply_key(event, TextFieldMode::SingleLine);
        let typed = self.texts[at].text().to_owned();
        if typed == before || self.texts[at].composition().is_some() {
            return;
        }
        // Someone can paste a whole date into any of its parts.
        let pasted = typed.strip_prefix(&before).unwrap_or(&typed);
        if let Some(date) = self.calendar.format.read(pasted) {
            self.set(Some(date));
            return;
        }
        let caret = self.texts[at].caret_position().byte;
        let newest = typed[..caret].chars().rfind(char::is_ascii_digit);
        let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
        let is_sign = digits.len() < typed.chars().count();
        let (text, is_done) = accept(part, digits, newest);
        let is_empty = text.is_empty();
        if text != typed {
            self.write(part, text);
        }
        self.follow();
        // What stands between the parts leads on, as the last digit of one does. Whoever asks for
        // a whole text stays where they are.
        if (is_done || is_sign && !is_empty) && !event.replaces_all() {
            self.go(part, 1);
        }
    }

    fn focus(&mut self, part: DatePart, phase: FocusPhase) {
        let at = part as usize;
        if phase == FocusPhase::Gained {
            self.focused = Some(part);
            self.wanted = None;
            self.texts[at].apply(TextCommand::SelectAll);
            return;
        }
        self.focused = self.focused.filter(|focused| *focused != part);
        // One digit is enough for a day, but nobody should guess a century.
        if part != DatePart::Year && self.text(part).len() == 1 {
            let text = format!("0{}", self.text(part));
            self.write(part, text);
            self.follow();
        }
    }

    fn leave(&mut self) {
        self.refused = !self.is_empty() && self.date().is_none();
    }

    fn open(&mut self, event: PopoverEvent) {
        self.popover.apply(event);
        self.calendar.takes_focus = self.popover.open;
        if let Some(day) = self.value().or(self.calendar.today) {
            self.calendar.show(day);
        }
    }

    /// What is wrong with the date.
    fn error(&self, usable: impl Fn(Date) -> bool) -> Option<String> {
        let format = &self.calendar.format;
        let words = &format.words;
        match (self.date(), self.value()) {
            _ if self.refused => Some(words.refusal.clone()),
            (Some(_), None) => {
                let range = words
                    .out_of_range
                    .replace("{first}", &format.write(self.calendar.first()));
                Some(range.replace("{last}", &format.write(self.calendar.last())))
            },
            (_, Some(day)) if !usable(day) => Some(words.unavailable.clone()),
            _ => None,
        }
    }

    fn part(&self, part: DatePart, spec: &FieldSpec) -> DateFieldView {
        let fixed = spec.disabled || self.texts[part as usize].is_read_only();
        let (name, empty) = self.calendar.format.name(part);
        let text = &self.texts[part as usize];
        let look = FieldLook {
            placeholder: Some(empty),
            ..FieldLook::default()
        };
        let mode = TextFieldMode::SingleLine;
        let field = field_element(text, mode, field_children_with(text, look));
        let (first, last) = self.span(part);
        let width = part.digits() + 1;
        let mut field = spec
            .marked(field)
            .attr("class", "date-field-part")
            .attr(
                "style",
                format!("{SINGLE_LINE_FIELD_STYLE} width: {width}ch;"),
            )
            .attr("role", "spinbutton")
            .attr("aria-label", name.to_owned())
            .attr("aria-placeholder", empty.to_owned())
            .attr("aria-valuemin", first.to_string())
            .attr("aria-valuemax", last.to_string())
            .attr("data-cambium-set-value", (!fixed).to_string())
            .attr("data-cambium-step", "1");
        if let Some(number) = self.number(part) {
            field = field.attr("aria-valuenow", number.to_string());
            let month = usize::try_from(number - 1).ok();
            let month = month.and_then(|month| self.calendar.format.words.months.get(month));
            if let Some(month) = month.filter(|_| part == DatePart::Month) {
                field = field.attr("aria-valuetext", month.clone());
            }
        }
        let field = on_key(field, move |field: &mut Self, event: KeyEvent| {
            field.key(part, &event);
        });
        let field = on_value(field, move |field: &mut Self, event: ValueEvent| {
            let (first, last) = field.span(part);
            field.put(part, (event.value.round() as i32).clamp(first, last));
        });
        let field = on_step(field, move |field: &mut Self, event: StepEvent| {
            let by = match event {
                StepEvent::Increment => 1,
                StepEvent::Decrement => -1,
            };
            field.step(part, by);
        });
        let field = on_focus(field, move |field: &mut Self, event: FocusEvent| {
            field.focus(part, event.phase);
        });
        Box::new(request_focus(field, self.wanted == Some(part)))
    }
}

/// What typing makes of the digits in a part, and whether nothing more can come after them. If
/// they don't fit, the part begins anew with the digit that was typed.
fn accept(part: DatePart, digits: String, newest: Option<char>) -> (String, bool) {
    let most = match part {
        DatePart::Year => 9999,
        DatePart::Month => 12,
        DatePart::Day => 31,
    };
    let fits = |digits: &str| {
        let number = digits.parse::<i32>().unwrap_or(0);
        let is_full = digits.len() == part.digits();
        (digits.len() <= part.digits() && number <= most && !(is_full && number == 0))
            .then_some((number, is_full))
    };
    let anew = || newest.map(String::from).unwrap_or_default();
    let digits = if fits(&digits).is_some() {
        digits
    } else {
        anew()
    };
    let Some((number, is_full)) = fits(&digits) else {
        return (String::new(), false);
    };
    let is_done = is_full || number * 10 > most;
    let text = match is_done {
        true => DateFormat::write_part(part, number),
        false => digits,
    };
    (text, is_done)
}

/// The field with the label and the notes of the form around it.
pub fn date_field(state: &DateField, spec: &FieldSpec) -> DateFieldView {
    date_field_with(state, spec, |_| true)
}

/// Like [`date_field`], with days among the others that nobody can choose.
pub fn date_field_with(
    state: &DateField,
    spec: &FieldSpec,
    usable: impl Fn(Date) -> bool,
) -> DateFieldView {
    let mut spec = spec.clone();
    spec.error = spec.error.or_else(|| state.error(&usable));
    let format = &state.calendar.format;
    let fixed = spec.disabled || state.is_read_only();
    let parts = format.order.parts().into_iter().enumerate();
    let parts: Vec<_> = parts
        .map(|(at, part)| {
            let separator = (at > 0).then(|| {
                el::<_, DateField, ()>("span", format.separator.clone())
                    .attr("class", "date-field-separator")
                    .attr("aria-hidden", "true")
            });
            (separator, state.part(part, &spec))
        })
        .collect();

    let choose = format!("{} {}", format.words.choose, spec.label);
    let mut popover = Popover::new(&choose, &state.popover)
        .with_tooltip()
        .with_trigger_attr("class", "date-field-toggle");
    if fixed {
        popover = popover.with_trigger_attr(DISABLED_ATTRIBUTE, "");
    }
    let picker = popover_with_icon(popover, Some("\u{25be}"), DateField::open, || {
        let days = with_ids(days(&state.calendar, &usable));
        let days = map_state(days, |field: &mut DateField| &mut field.calendar);
        let days = map_action(days, |field: &mut DateField, event: ItemEvent<Date>| {
            let (ItemEvent::Pressed(day) | ItemEvent::Entered(day)) = event;
            field.set(Some(day));
            field.popover.close();
        });
        Some(Box::new(days) as PopoverView<DateField, ()>)
    });

    let is_wrong = spec.error.is_some();
    let group = el("div", (parts, picker))
        .attr(
            "class",
            if is_wrong {
                "date-field invalid"
            } else {
                "date-field"
            },
        )
        .attr("role", "group");
    let group = on_focus_within(
        spec.tied(group, None),
        |field: &mut DateField, focus: FocusWithin| {
            if !focus.within {
                field.leave();
            }
        },
    );
    Box::new(spec.framed(group))
}

#[cfg(test)]
#[path = "field_tests.rs"]
mod tests;
