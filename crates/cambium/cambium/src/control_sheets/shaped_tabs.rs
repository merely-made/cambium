pub const SHAPED_TABS: ControlSheet = ControlSheet {
    name: "shaped-tabs",
    label: "Shaped tabs",
    file: "shaped_tabs.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "shaped-tabs-line" [] => "var(--tabard-color-accent, var(--tabard-color-primary, #3568b8))";
        Color "shaped-tabs-fill" [] => "var(--tabard-color-surface, #ffffff)";
        Color "shaped-tabs-tint" [] => "var(--tabard-color-surface-2, #f8f9fc)";
        Color "shaped-tabs-focus" [] => "var(--cambium-focus-ring-color, var(--tabard-color-focus, #3568b8))";
        Length "shaped-tabs-focus-width" [] => "var(--cambium-focus-ring-width, 2px)";
        Color "shaped-tabs-text" [] => "var(--tabard-color-text-dim, #5d6879)";
        Color "shaped-tabs-hover-text" [] => "var(--tabard-color-text, #202733)";
        Color "shaped-tabs-selected-text" [] => "var(--tabard-color-accent, var(--tabard-color-primary, #3568b8))";
        Color "shaped-tabs-disabled-text" [] => "var(--tabard-color-text-disabled, #9aa3b1)";
        Length "shaped-tabs-height" [] => "var(--tabard-control-2, 28px)";
        Length "shaped-tabs-min-width" [] => "calc(3em + 2 * var(--tabard-control-2, 28px))";
        Length "shaped-tabs-narrow-min-width" [] => "calc(2em + 2 * var(--tabard-control-2, 28px))";
        Length "shaped-tabs-narrow-give" [] => "var(--tabard-space-2, 4px)";
        Length "shaped-tabs-gap" [] => "var(--tabard-space-2, 4px)";
        Length "shaped-tabs-tab-start" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-room-start, 0.170))";
        Length "shaped-tabs-tab-end" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-room-end, 0.170))";
        Length "shaped-tabs-foot-start" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-foot-start, 0.283))";
        Length "shaped-tabs-foot-end" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-foot-end, 0.283))";
        Length "shaped-tabs-edge" [] => "2px";
        Length "shaped-tabs-panel-padding" [] => "var(--tabard-space-5, 12px)";
    ],
};
