pub const STATUS_BAR: ControlSheet = ControlSheet {
    name: "status-bar",
    label: "Status bar",
    file: "status_bar.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Length "status-bar-overflow-padding" [] => "var(--tabard-space-4, 8px)";
    ],
};
