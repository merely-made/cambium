//! A platform that nobody asks yet.

use cambium::preferences::Preferences;

pub(super) fn read() -> Preferences {
    Preferences::default()
}

pub(super) fn listen() {}
