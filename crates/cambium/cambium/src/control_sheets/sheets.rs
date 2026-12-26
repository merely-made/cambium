pub const CAMBIUM_PREFIX: &str = "--cambium-";

pub const LEGACY_PREFIXES: [&str; 6] =
    ["--shell-", "--workspace-", "--titlebar-", "--scope-field-", "--menu-", "--syntax-"];

pub const DRAWN_SELECTORS: [&str; 7] = [
    ".shell-mark-",
    ".shell-icon-part",
    ".control-mark",
    ".scope-arrow",
    ".checkbox",
    ".toggle",
    ".radio-indicator",
];

pub const MEASURED_SELECTORS: [&str; 0] = [];

include!("shell.rs");
include!("radio.rs");
include!("title_bar.rs");
include!("shaped_button.rs");
include!("shaped_tabs.rs");
include!("workspace.rs");
include!("command_menu_bar.rs");
include!("status_bar.rs");
include!("backdrop_scene.rs");
include!("frisket.rs");
include!("graph_canvas.rs");
include!("projection_table.rs");
include!("highlight.rs");
include!("setting_rows.rs");
include!("controls.rs");

pub const CONTROL_SHEETS: &[&ControlSheet] = &[
    &SHELL,
    &RADIO,
    &TITLE_BAR,
    &SHAPED_BUTTON,
    &SHAPED_TABS,
    &WORKSPACE,
    &COMMAND_MENU_BAR,
    &STATUS_BAR,
    &BACKDROP_SCENE,
    &FRISKET,
    &GRAPH_CANVAS,
    &PROJECTION_TABLE,
    &HIGHLIGHT,
    &SETTING_ROWS,
    &CONTROLS,
];
