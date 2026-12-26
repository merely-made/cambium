pub const COMMAND_MENU_BAR: ControlSheet = ControlSheet {
    name: "command-menu-bar",
    label: "Command menu bar",
    file: "command_menu_bar.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Length "menu-bar-item-padding" [] => "5px 10px";
        Color "menu-bar-item-hover-background" [] => "var(--tabard-color-surface-hover, #2f3543)";
        Length "menu-bar-menu-padding" [] => "var(--tabard-space-2, 4px)";
        Color "menu-bar-menu-background" ["--menu-background"] => "var(--tabard-color-surface, #242833)";
        Color "menu-bar-menu-text" ["--menu-foreground"] => "var(--tabard-color-text, #f5f5f5)";
        Shadow "menu-bar-menu-shadow" [] => "0 8px 24px #0006";
        Length "menu-bar-row-gap" [] => "var(--tabard-space-5, 12px)";
        Length "menu-bar-row-min-height" [] => "var(--tabard-control-2, 28px)";
        Length "menu-bar-row-padding" [] => "var(--tabard-space-1, 2px) var(--tabard-space-4, 8px)";
        Color "menu-bar-row-hover-background" [] => "var(--tabard-color-surface-hover, #2f3543)";
        Color "menu-bar-row-selected-background" ["--menu-selection"] => "var(--tabard-color-surface-2, #40546f)";
        Color "menu-bar-row-selected-bar" [] => "var(--tabard-color-accent, #9db8ff)";
        Length "menu-bar-reason-font-size" [] => ".85em";
    ],
};
