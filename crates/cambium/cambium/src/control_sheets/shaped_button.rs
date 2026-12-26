pub const SHAPED_BUTTON: ControlSheet = ControlSheet {
    name: "shaped-button",
    label: "Shaped button",
    file: "shaped_button.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "shaped-button-edge" [] => "var(--tabard-color-accent, currentColor)";
        Color "shaped-button-fill" [] => "var(--tabard-color-primary, #2a55b4)";
        Color "shaped-button-on-fill" [] => "var(--tabard-color-on-primary, #ffffff)";
        Color "shaped-button-tint" [] => "var(--tabard-color-surface-2, #80808026)";
        Color "shaped-button-disabled" [] => "var(--tabard-color-text-disabled, #808080)";
        Color "shaped-button-focus" [] => "var(--cambium-focus-ring-color, var(--tabard-color-focus, #3568b8))";
        Length "shaped-button-focus-width" [] => "var(--cambium-focus-ring-width, 2px)";
        Color "shaped-button-ordinary-text" [] => "var(--tabard-button-ordinary-text, var(--tabard-color-accent, inherit))";
        Color "shaped-button-primary-text" [] => "var(--tabard-button-primary-text, var(--tabard-color-on-primary, #ffffff))";
        Color "shaped-button-toolbar-text" [] => "var(--tabard-button-toolbar-text, var(--tabard-color-accent, inherit))";
        Length "shaped-button-min-height" [] => "var(--tabard-control-2, 28px)";
        Length "shaped-button-group-gap" [] => "max(12px, var(--tabard-space-5, 12px))";
        Length "shaped-button-ordinary-padding" [] => "calc(var(--tabard-space-5, 12px) + var(--tabard-control-2, 28px) * var(--tabard-button-ordinary-room, 0.198))";
        Length "shaped-button-ordinary-lift" [] => "var(--tabard-button-ordinary-lift, 0px)";
        Length "shaped-button-primary-padding" [] => "calc(var(--tabard-space-5, 12px) + var(--tabard-control-2, 28px) * var(--tabard-button-primary-room, 0.358))";
        Length "shaped-button-primary-lift" [] => "var(--tabard-button-primary-lift, 0px)";
        Length "shaped-button-toolbar-padding" [] => "calc(var(--tabard-space-4, 8px) + var(--tabard-control-2, 28px) * var(--tabard-button-toolbar-room, 0.198))";
        Length "shaped-button-toolbar-lift" [] => "var(--tabard-button-toolbar-lift, 0px)";
    ],
};
