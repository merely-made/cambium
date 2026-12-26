pub const SETTING_ROWS: ControlSheet = ControlSheet {
    name: "setting-rows",
    label: "Setting rows",
    file: "setting_rows.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "setting-label-text" [] => "var(--tabard-color-text-dim, #5d6879)";
        Length "setting-label-font-size" [] => "0.85rem";
        Length "setting-row-gap" [] => "var(--tabard-space-3, 0.35rem)";
        Length "setting-list-gap" [] => "var(--tabard-space-4, 1rem)";
        Length "setting-choice-gap" [] => "var(--tabard-space-5, 1rem)";
        Length "setting-editor-gap" [] => "var(--tabard-space-3, 0.35rem)";
        Color "setting-unsupported-text" [] => "var(--tabard-color-text-disabled, #9aa3b1)";
    ],
};
