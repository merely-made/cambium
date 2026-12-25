//! The rules that the tree itself answers.
use super::roles::{
    can_be_grouped, containers, contents, holds_no_control, is_cell, is_grid, is_plain, is_used,
    is_window, is_words, items, missing_states, needs_a_name,
};
use super::{Check, Rule, Written};
use accesskit::Role;

impl Check<'_> {
    pub(super) fn what_is_said(&mut self) {
        for at in 0..self.reading.len() {
            self.its_name_and_role(at);
            self.its_states(at);
            self.its_place(at);
            self.its_highlight(at);
        }
        self.what_was_written();
        self.the_focus();
        self.the_language();
        self.the_landmarks();
    }

    fn its_name_and_role(&mut self, at: usize) {
        let node = self.reading.node(at);
        let role = node.role();
        let used = is_used(node) && !is_window(role) && at > 0;
        if used && (is_plain(role) || is_words(role)) {
            self.find(Rule::Role, at, "can be used and has no role");
        }
        if (used || needs_a_name(role)) && self.reading.name(at).is_empty() {
            self.find(Rule::Name, at, "has no name");
        }
    }

    fn its_states(&mut self, at: usize) {
        let missing = missing_states(self.reading.node(at));
        if !missing.is_empty() {
            let missing = format!("doesn't say {}", missing.join(", "));
            self.find(Rule::RequiredState, at, missing);
        }
    }

    fn its_place(&mut self, at: usize) {
        let role = self.reading.role(at);
        let wanted = containers(role);
        let mut holder = self.reading.parent(at);
        if can_be_grouped(role) && holder.is_some_and(|at| self.reading.role(at) == Role::Group) {
            holder = holder.and_then(|at| self.reading.parent(at));
        }
        if !wanted.is_empty() && !holder.is_some_and(|at| wanted.contains(&self.reading.role(at))) {
            let holder = holder.map(|at| format!("in a {:?}", self.reading.role(at)));
            let holder = holder.unwrap_or_else(|| "in nothing".into());
            let wanted = wanted.iter().map(|role| format!("{role:?}"));
            let wanted = wanted.collect::<Vec<_>>().join(" or ");
            self.find(
                Rule::Parent,
                at,
                format!("lies {holder}, not in a {wanted}"),
            );
        }
        if let Some(allowed) = contents(role) {
            let strays: Vec<usize> = self
                .reading
                .children(at)
                .filter(|child| !allowed.contains(&self.reading.role(*child)))
                .collect();
            if let Some(first) = strays.first() {
                let held = self.a_few(*first, strays.len());
                self.find(Rule::Children, at, format!("holds {held}"));
            }
        }
        if holds_no_control(role) || role == Role::MenuItem {
            let inside: Vec<usize> = self
                .reading
                .inside(at)
                .filter(|inner| is_used(self.reading.node(*inner)))
                .filter(|inner| role != Role::MenuItem || !self.is_in_a_menu_of(*inner, at))
                .collect();
            if let Some(first) = inside.first() {
                let held = self.a_few(*first, inside.len());
                self.find(Rule::NestedControl, at, format!("holds {held}"));
            }
        }
    }

    fn a_few(&self, first: usize, all: usize) -> String {
        let first = self.reading.called(first);
        match all {
            1 => first,
            _ => format!("{first} and {} more", all - 1),
        }
    }

    /// Whether something lies in a menu that a menu item holds.
    fn is_in_a_menu_of(&self, inner: usize, item: usize) -> bool {
        let mut between = self.reading.holders(inner).take_while(|at| *at != item);
        between.any(|at| self.reading.role(at) == Role::Menu)
    }

    fn its_highlight(&mut self, at: usize) {
        let node = self.reading.node(at);
        let Some(id) = node.active_descendant() else {
            return;
        };
        let Some(highlighted) = self.reading.beside(at, id) else {
            self.find(Rule::Reference, at, "highlights something that isn't there");
            return;
        };
        let controlled = node.controls().iter();
        let mut around = controlled.filter_map(|id| self.reading.beside(at, *id));
        let is_there = self.reading.is_in(highlighted, at)
            || around.any(|list| list == highlighted || self.reading.is_in(highlighted, list));
        if !is_there {
            let highlighted = self.reading.called(highlighted);
            let measured = format!("highlights {highlighted}, which isn't in what it controls");
            self.find(Rule::Reference, at, measured);
        }
    }

    /// What the host saw in the markup. The tree has it mended, so it can't show it.
    fn what_was_written(&mut self) {
        let Some(written) = &self.facts.written else {
            let rules = [Rule::RequiredState, Rule::Reference, Rule::NameAllowed];
            self.unchecked.extend(rules);
            return;
        };
        for (address, written) in written {
            match written {
                Written::Missing(state) => {
                    let measured = format!("doesn't write {state}");
                    self.find_at(Rule::RequiredState, *address, measured);
                },
                Written::Dangling { attribute, id } => {
                    let measured = format!("names {id:?} in {attribute}, which nothing has");
                    self.find_at(Rule::Reference, *address, measured);
                },
                Written::Unheard(attribute) => {
                    let measured = format!("has {attribute}, and nobody hears it on this role");
                    self.find_at(Rule::NameAllowed, *address, measured);
                },
            }
        }
    }

    fn the_focus(&mut self) {
        if self.reading.len() == 0 {
            return;
        }
        let place = |address| self.reading.place(address);
        let focus = self.reading.focus.and_then(place);
        if focus.is_none() {
            self.find(Rule::Focus, 0, "has the focus on something hidden or gone");
        }
        for stop in &self.facts.lost_stops {
            let measured = format!("lets Tab stop at {stop}, which isn't published");
            self.find(Rule::Focus, 0, measured);
        }
        let modal = (0..self.reading.len()).filter(|at| self.reading.node(*at).is_modal());
        let modal: Vec<usize> = modal.collect();
        let Some((top, below)) = modal.split_last() else {
            return;
        };
        for at in below {
            if !self.reading.is_in(*top, *at) {
                let top = self.reading.called(*top);
                self.find(Rule::Focus, *at, format!("is modal, and so is {top}"));
            }
        }
        if let Some(focus) = focus
            && focus != *top
            && !self.reading.is_in(focus, *top)
        {
            let focus = self.reading.called(focus);
            let measured = format!("is modal, and the focus is outside on {focus}");
            self.find(Rule::Focus, *top, measured);
        }
    }

    fn the_language(&mut self) {
        let is_said = |at: usize| {
            let mut around = std::iter::once(at).chain(self.reading.holders(at));
            around.any(|at| self.reading.node(at).language().is_some())
        };
        let named = (0..self.reading.len()).filter(|at| !self.reading.name(*at).is_empty());
        let named: Vec<usize> = named.collect();
        let without = named.iter().filter(|at| !is_said(**at));
        let without: Vec<usize> = without.copied().collect();
        if let Some(first) = without.first() {
            let measured = format!(
                "and {} of {} things with words don't say their language",
                without.len(),
                named.len()
            );
            self.find(Rule::Language, *first, measured);
        }
    }

    fn the_landmarks(&mut self) {
        for role in [Role::Banner, Role::Main, Role::ContentInfo] {
            let all = (0..self.reading.len()).filter(|at| self.reading.role(*at) == role);
            let all: Vec<usize> = all.collect();
            for at in all.iter().skip(1) {
                let measured = format!("is one of {} in the window", all.len());
                self.find(Rule::Landmark, *at, measured);
            }
        }
    }

    /// Whether each container that the arrow keys go through is one stop of the Tab key.
    pub(super) fn the_tab_stops(&mut self, stops: &[usize]) {
        for at in 0..self.reading.len() {
            let role = self.reading.role(at);
            let Some(items) = items(role) else {
                continue;
            };
            let is_item = |at: &usize| match is_grid(role) {
                true => !self.is_opened(*at),
                false => items.contains(&self.reading.role(*at)),
            };
            let own = stops
                .iter()
                .filter(|stop| self.composite_of(**stop) == Some(at));
            let own: Vec<usize> = own.copied().filter(is_item).collect();
            if own.len() > 1 {
                let called = own.iter().take(3).map(|at| self.reading.called(*at));
                let called = called.collect::<Vec<_>>().join(", ");
                let measured = format!("has {} Tab stops: {called}", own.len());
                self.find(Rule::TabStop, at, measured);
            } else if own.is_empty() && self.should_be_reached(at, stops) {
                self.find(Rule::TabStop, at, "is never reached by Tab");
            }
        }
    }

    /// The nearest container that the arrow keys go through, the node itself included.
    fn composite_of(&self, at: usize) -> Option<usize> {
        let mut around = std::iter::once(at).chain(self.reading.holders(at));
        around.find(|at| items(self.reading.role(*at)).is_some())
    }

    /// Whether someone has gone into the cell that holds this, where Tab goes through all there is.
    fn is_opened(&self, at: usize) -> bool {
        let cell = self.reading.holders(at);
        let cell = cell.into_iter().find(|at| is_cell(self.reading.role(*at)));
        let focus = self.reading.focus.and_then(|at| self.reading.place(at));
        cell.zip(focus)
            .is_some_and(|(cell, focus)| self.reading.is_in(focus, cell))
    }

    fn should_be_reached(&self, at: usize, stops: &[usize]) -> bool {
        let reading = &self.reading;
        let usable = |at: usize| is_used(reading.node(at)) && !reading.node(at).is_disabled();
        let speaks_for_it = |other: usize| {
            let node = reading.node(other);
            let highlighted = node
                .active_descendant()
                .and_then(|id| reading.beside(other, id));
            let mut controlled = node.controls().iter();
            highlighted.is_some_and(|inner| reading.is_in(inner, at))
                || controlled.any(|id| reading.beside(other, *id) == Some(at))
        };
        reading.inside(at).any(usable)
            && !stops.contains(&at)
            && !reading
                .holders(at)
                .any(|outer| items(reading.role(outer)).is_some())
            && !(0..reading.len()).any(speaks_for_it)
    }
}
