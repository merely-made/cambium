pub const FRISKET: ControlSheet = ControlSheet {
    name: "frisket",
    label: "Frisket",
    file: "frisket.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Length "frisket-tabbar-padding" [] => "var(--tabard-space-2, 4px) var(--tabard-space-1, 2px) 0 var(--tabard-space-1, 2px)";
        Color "frisket-tabbar-background" [] => "var(--tabard-color-surface, #33333a)";
        Length "frisket-tab-padding" [] => "var(--tabard-space-4, 8px) 10px";
        Length "frisket-tab-font-size" [] => "var(--tabard-font-interface-size, 15px)";
        Color "frisket-tab-text" [] => "var(--tabard-color-text, #cccccc)";
        Color "frisket-tab-background" [] => "var(--tabard-color-bg, #2a2a30)";
        Color "frisket-tab-hover-background" [] => "var(--tabard-color-surface-hover, #3a3a43)";
        Color "frisket-tab-active-text" [] => "var(--tabard-color-text-header, #ffffff)";
        Color "frisket-tab-active-background" [] => "var(--tabard-color-surface-2, #4a4a55)";
        Length "frisket-close-padding" [] => "var(--tabard-space-2, 4px) 0";
        Length "frisket-close-font-size" [] => "var(--tabard-font-interface-size, 15px)";
        Color "frisket-close-text" [] => "var(--tabard-color-text-dim, #c0c0c0)";
        Color "frisket-close-hover-text" [] => "var(--tabard-color-text, #cccccc)";
        Color "frisket-close-hover-background" [] => "var(--tabard-color-surface-hover, #55555f)";
        Color "frisket-content-background" [] => "var(--tabard-color-bg, #ffffff)";
        Color "frisket-divider-background" [] => "var(--tabard-color-border, #1a1a1f)";
        Color "frisket-divider-active-background" [] => "var(--tabard-color-accent, var(--tabard-color-primary, #3568b8))";
    ],
};
