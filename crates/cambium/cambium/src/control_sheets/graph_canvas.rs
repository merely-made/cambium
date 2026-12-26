pub const GRAPH_CANVAS: ControlSheet = ControlSheet {
    name: "graph-canvas",
    label: "Graph canvas swatch",
    file: "graph_canvas.css",
    prefix: CAMBIUM_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "graph-swatch-background" [] => "rgba(127, 127, 127, 0.06)";
        Color "graph-swatch-border" [] => "rgba(127, 127, 127, 0.28)";
        Length "graph-swatch-radius" [] => "7px";
        Length "graph-swatch-node-radius" [] => "999px";
        Length "graph-swatch-label-font-size" [] => "var(--tabard-font-label-size, 10px)";
        Color "graph-swatch-expand-background" [] => "var(--tabard-color-surface-2, rgba(127, 127, 127, 0.10))";
        Color "graph-swatch-expand-text" [] => "var(--tabard-color-text, currentColor)";
        Length "graph-swatch-expand-radius" [] => "var(--tabard-radius-2, 4px)";
        Length "graph-swatch-expand-font-size" [] => "var(--tabard-font-label-size, 10px)";
        Length "graph-swatch-expand-min-height" [] => "24px";
        Length "graph-swatch-expand-padding" [] => "var(--tabard-space-1, 2px) 5px";
    ],
};
