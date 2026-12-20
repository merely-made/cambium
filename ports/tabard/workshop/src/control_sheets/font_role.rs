pub const FONT_ROLE: ControlSheet = ControlSheet {
    name: "font-role",
    label: "Font role",
    file: "font_role.css",
    prefix: WORKSHOP_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Length "font-role-gap" [] => "var(--tabard-space-4, 8px)";
        Length "font-family-input-min-height" [] => "30px";
        Length "font-family-input-padding" [] => "5px var(--tabard-space-4, 8px)";
    ],
};
