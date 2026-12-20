pub const WORKSHOP_PREFIX: &str = "--workshop-";

pub const LEGACY_PREFIXES: [&str; 2] = ["--workspace-", "--titlebar-"];

pub const DRAWN_SELECTORS: [&str; 1] = [".tabard-mark"];

pub const MEASURED_SELECTORS: [&str; 0] = [];

include!("workshop.rs");
include!("workshop_instrument.rs");
include!("font_role.rs");

pub const CONTROL_SHEETS: &[&ControlSheet] = &[&WORKSHOP, &WORKSHOP_INSTRUMENT, &FONT_ROLE];
