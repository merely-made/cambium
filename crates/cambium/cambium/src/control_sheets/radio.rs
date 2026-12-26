pub const RADIO: ControlSheet = ControlSheet {
    name: "radio",
    label: "Radio buttons",
    file: "radio.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Length "radio-gap" [] => "var(--tabard-space-4, 8px)";
        Length "radio-min-height" [] => "24px";
    ],
};
