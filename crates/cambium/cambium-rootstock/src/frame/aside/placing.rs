//! Where something goes that opens from an element and doesn't fit where its styles put it.
use cambium::Shift;

/// How far apart two things are at most, or lie over each other, when one hangs from the other.
const NEAR: std::ops::RangeInclusive<f32> = -8.0..=16.0;
/// About two rows. What would have to be lower than that is left as it is.
const LEAST: f32 = 48.0;
const ROUNDING: f32 = 0.5;

/// A stretch along one axis: where it begins and how long it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span(pub f32, pub f32);

impl Span {
    fn end(self) -> f32 {
        self.0 + self.1
    }

    fn middle(self) -> f32 {
        self.0 + self.1 / 2.0
    }

    fn is_in(self, room: Self) -> bool {
        self.0 > room.0 - ROUNDING && self.end() < room.end() + ROUNDING
    }

    pub(super) fn hangs_from(self, other: Self) -> bool {
        NEAR.contains(&(self.0.max(other.0) - self.end().min(other.end())))
    }

    /// The shortest way into the room. What is too long for it shows its beginning.
    fn into_room(self, room: Self, begins_at_end: bool) -> f32 {
        let (to_start, to_end) = (room.0 - self.0, room.end() - self.end());
        if to_start <= to_end {
            0.0_f32.clamp(to_start, to_end)
        } else if begins_at_end {
            to_end
        } else {
            to_start
        }
    }
}

/// Something open, along both axes, in the window.
pub(super) struct Open {
    /// Where its styles put it.
    pub at: [Span; 2],
    /// How tall it is without a limit.
    pub full: f32,
    /// The element that it opened from.
    pub from: [Span; 2],
    pub room: [Span; 2],
    /// How far it has been moved, or if it hasn't, what it opened from. That is the side to go on
    /// to.
    pub led: (f32, f32),
    pub reads_from_right: bool,
}

impl Open {
    /// What brings it between the sides of the room.
    pub(super) fn slide(&self) -> Shift {
        let by = self.at[0].into_room(self.room[0], self.reads_from_right);
        Shift {
            by: (by, 0.0),
            height: None,
        }
    }

    /// What brings all of it into the room, as far as that goes. `height` is that of its border
    /// box.
    pub(super) fn shift(&self) -> Shift {
        let [x, y] = self.at;
        let [from_x, from_y] = self.from;
        let [room_x, room_y] = self.room;
        let slide = self.slide().by.0;
        if y.hangs_from(from_y) {
            let (up_or_down, height) = self.above_or_below();
            return Shift {
                by: (slide, up_or_down),
                height,
            };
        }
        let over = 2.0 * (from_x.0 - x.0) + from_x.1 - x.1;
        let fits = |by: f32| Span(x.0 + by, x.1).is_in(room_x);
        let turns = x.hangs_from(from_x) && fits(over) && (self.led.0 * over > 0.0 || !fits(0.0));
        let begins_in_view = y.0 > room_y.0 - ROUNDING && y.0 < room_y.end();
        let up = Span(y.0, self.full).into_room(room_y, false);
        Shift {
            by: (
                if turns { over } else { slide },
                if begins_in_view { up } else { 0.0 },
            ),
            height: (begins_in_view && self.full > room_y.1 + ROUNDING).then_some(room_y.1),
        }
    }

    /// The way to the side with room, and how tall it can be there.
    fn above_or_below(&self) -> (f32, Option<f32>) {
        let (at, from, room) = (self.at[1], self.from[1], self.room[1]);
        if from.end() < room.0 || from.0 > room.end() {
            return (0.0, None);
        }
        let is_below = at.middle() > from.middle();
        let gap = if is_below {
            at.0 - from.end()
        } else {
            from.0 - at.end()
        };
        let below = room.end() - from.end() - gap;
        let above = from.0 - gap - room.0;
        let (here, there) = if is_below {
            (below, above)
        } else {
            (above, below)
        };
        let fits = |space: f32| self.full < space + ROUNDING;
        let went_over = if is_below {
            self.led.1 < 0.0
        } else {
            self.led.1 > 0.0
        };
        let over = if fits(here) || fits(there) {
            fits(there) && (went_over || !fits(here))
        } else {
            there > here
        };
        let space = if over { there } else { here };
        if !fits(space) && space < LEAST {
            return (0.0, None);
        }
        let limit = (!fits(space)).then_some(space);
        let (start_below, start_above) =
            (from.end() + gap, from.0 - gap - limit.unwrap_or(self.full));
        let by = match (over, is_below) {
            (false, _) => 0.0,
            (true, true) => start_above - start_below,
            (true, false) => start_below - start_above,
        };
        (by, limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: [Span; 2] = [Span(0.0, 400.0), Span(0.0, 300.0)];

    fn open(at: [Span; 2], from: [Span; 2]) -> Open {
        Open {
            at,
            full: at[1].1,
            from,
            room: ROOM,
            led: (0.0, 0.0),
            reads_from_right: false,
        }
    }

    fn moved(by: (f32, f32), height: Option<f32>) -> Shift {
        Shift { by, height }
    }

    #[test]
    fn a_list_goes_over_its_box_when_there_is_no_room_below() {
        let list = |top: f32, height: f32| {
            let list = [Span(20.0, 100.0), Span(top + 24.0, height)];
            open(list, [Span(20.0, 100.0), Span(top, 24.0)])
        };
        assert_eq!(list(100.0, 120.0).shift(), Shift::default());
        assert_eq!(list(200.0, 120.0).shift(), moved((0.0, -144.0), None));

        // It stays there while there is room, also when it gets short enough for the other side.
        let mut shorter = list(200.0, 60.0);
        assert_eq!(shorter.shift(), Shift::default());
        shorter.led.1 = -144.0;
        assert_eq!(shorter.shift(), moved((0.0, -84.0), None));

        // Too long for either side it takes the one with more room, all of that.
        assert_eq!(list(100.0, 500.0).shift(), moved((0.0, 0.0), Some(176.0)));
        assert_eq!(
            list(200.0, 500.0).shift(),
            moved((0.0, -224.0), Some(200.0))
        );
        assert_eq!(list(-60.0, 500.0).shift(), Shift::default(), "out of sight");
    }

    #[test]
    fn a_list_over_its_box_goes_below_when_there_is_no_room_above() {
        let panel = [Span(20.0, 100.0), Span(-40.0, 80.0)];
        let above = open(panel, [Span(20.0, 60.0), Span(44.0, 24.0)]);
        // With the same gap of 4.
        assert_eq!(above.shift(), moved((0.0, 112.0), None));
    }

    #[test]
    fn a_menu_beside_its_item_goes_to_the_other_side() {
        let menu = |x: f32| {
            let menu = [Span(x + 100.0, 90.0), Span(200.0, 60.0)];
            open(menu, [Span(x, 100.0), Span(200.0, 24.0)])
        };
        assert_eq!(menu(150.0).shift(), Shift::default());
        assert_eq!(menu(250.0).shift(), moved((-190.0, 0.0), None));
        // It goes on to the side that the one it opened from has gone to.
        let mut second = menu(150.0);
        second.led.0 = -190.0;
        assert_eq!(second.shift(), moved((-190.0, 0.0), None));
        // Without room on either side it lies over its item.
        let mut narrow = menu(50.0);
        narrow.room[0] = Span(0.0, 180.0);
        assert_eq!(narrow.shift(), moved((-60.0, 0.0), None));
        // And it moves up as far as it has to.
        let mut low = menu(150.0);
        (low.at[1].1, low.full) = (130.0, 130.0);
        assert_eq!(low.shift(), moved((0.0, -30.0), None));
    }

    #[test]
    fn a_menu_at_the_pointer_moves_as_far_as_it_has_to() {
        let page = [Span(0.0, 400.0), Span(0.0, 300.0)];
        let mut menu = open([Span(350.0, 90.0), Span(280.0, 60.0)], page);
        assert_eq!(menu.shift(), moved((-40.0, -40.0), None));
        menu.full = 500.0;
        assert_eq!(menu.shift(), moved((-40.0, -280.0), Some(300.0)));
        // What is too wide shows its beginning.
        menu.at[0] = Span(-20.0, 500.0);
        assert_eq!(menu.shift().by.0, 20.0);
        menu.reads_from_right = true;
        assert_eq!(menu.shift().by.0, -80.0);
    }
}
