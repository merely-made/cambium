pub const SHAPED_TABS: ControlSheet = ControlSheet {
    name: "shaped-tabs",
    label: "Shaped tabs",
    file: "shaped_tabs.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "shaped-tabs-line" [] => "var(--tabard-color-accent, currentColor)";
        Color "shaped-tabs-fill" [] => "var(--tabard-color-surface, transparent)";
        Color "shaped-tabs-tint" [] => "var(--tabard-color-surface-2, #80808026)";
        Color "shaped-tabs-focus" [] => "var(--tabard-color-focus, currentColor)";
        Color "shaped-tabs-text" [] => "var(--tabard-color-text-dim, inherit)";
        Color "shaped-tabs-hover-text" [] => "var(--tabard-color-text, inherit)";
        Color "shaped-tabs-selected-text" [] => "var(--tabard-color-accent, inherit)";
        Color "shaped-tabs-disabled-text" [] => "var(--tabard-color-text-disabled, #808080)";
        Length "shaped-tabs-height" [] => "var(--tabard-control-2, 28px)";
        Length "shaped-tabs-min-width" [] => "calc(3em + 2 * var(--tabard-control-2, 28px))";
        Length "shaped-tabs-gap" [] => "var(--tabard-space-2, 4px)";
        Length "shaped-tabs-tab-start" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-room-start, 0.297))";
        Length "shaped-tabs-tab-end" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-room-end, 0.191))";
        Length "shaped-tabs-foot-start" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-foot-start, 0.389))";
        Length "shaped-tabs-foot-end" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-tab-foot-end, 0.177))";
        Length "shaped-tabs-panel-padding" [] => "var(--tabard-space-5, 12px)";
    ],
};
