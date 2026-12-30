use cambium::{
    PointerClick, WorkspacePaneStatus, button, custom_leaf, el, highlighted_code,
    workspace_pane_header,
};
use tabard::theme::seed::{derive_from_def_for_mode, harmonized_seeds};

use super::{WORKSHOP_CODE_SAMPLE, WorkshopView, css_color, text_control};
use crate::{READER_LEAF_KEY, STYLESHEET_LEAF_KEY, WorkshopState};

pub(super) fn view(state: &WorkshopState) -> WorkshopView {
    let mode_buttons: Vec<WorkshopView> = state
        .available_modes()
        .into_iter()
        .map(|mode| {
            let selected = &mode == state.mode();
            let label = mode.label();
            let key = mode.as_key();
            Box::new(
                button(label, move |s: &mut WorkshopState, _: PointerClick| {
                    s.set_mode(mode.clone())
                })
                .attr("data-mode", key)
                .attr("aria-pressed", if selected { "true" } else { "false" }),
            ) as WorkshopView
        })
        .collect();
    let mut panels: Vec<WorkshopView> = vec![workspace_pane_header(
        "See it in context",
        format!("{} / {}", state.draft_theme().name, state.mode().label()),
        WorkspacePaneStatus::default(),
        Box::new(
            el("div", mode_buttons)
                .attr("class", "mode-picker workspace-controls")
                .attr("role", "group")
                .attr("aria-label", "Preview mode"),
        ),
    )];
    if state.draft_theme().mode_sheet(state.mode()).is_some() {
        panels.push(Box::new(el("p", "The application stylesheet preview renders this mode's authored CSS. Reader, syntax and graph specimens show the seed-derived appearance.").attr("class", "preview-notice").attr("role", "status")));
    }
    panels.push(specimen_grid(state));
    panels.push(palette_strip(state));
    panels.push(stylesheet_panel(state));
    Box::new(
        el("section", panels)
            .attr("class", "preview-area")
            .attr("aria-label", "Theme previews"),
    )
}

fn specimen_grid(state: &WorkshopState) -> WorkshopView {
    use tabard::FontRole;
    let fonts = &state.draft_theme().typography;
    let font_variables = fonts.css_property_declarations();
    let interface = fonts.role_declarations(FontRole::Interface);
    let heading = fonts.role_declarations(FontRole::Heading);
    let label = fonts.role_declarations(FontRole::Label);
    let code = fonts.role_declarations(FontRole::Code);
    let palette = state.preview_palette();
    let tokens = derive_from_def_for_mode(state.draft_theme(), state.mode());
    let chrome = tokens.chrome;
    let chrome_body = Box::new(
        el(
            "div",
            (
                el(
                    "div",
                    (
                        el("span", "●  ●  ●").attr("class", "window-dots"),
                        el("span", "A small window onto the world"),
                    ),
                )
                .attr("class", "chrome-bar")
                .attr(
                    "style",
                    format!(
                        "background: {}; color: {}; {interface}",
                        css_color(chrome.toolbar_bg),
                        css_color(chrome.body_text)
                    ),
                ),
                el(
                    "div",
                    (
                        el("div", "gemini://garden.example/")
                            .attr("class", "address-field")
                            .attr(
                                "style",
                                format!(
                                    "background: {}; color: {}; {label}",
                                    css_color(chrome.field_bg),
                                    css_color(chrome.field_text)
                                ),
                            ),
                        el("p", "A place to begin")
                            .attr("class", "specimen-title")
                            .attr("style", heading),
                        el("p", "Chrome, controls, and the space around your content.")
                            .attr("class", "specimen-copy"),
                        // A sample of the primary colour, not a navigation control.
                        el("span", "Explore")
                            .attr("id", "chrome-accent")
                            .attr("class", "specimen-action")
                            .attr(
                                "style",
                                format!(
                                    "background: {}; color: {}; {interface}",
                                    css_color(palette.primary),
                                    css_color(palette.on_primary)
                                ),
                            ),
                    ),
                )
                .attr("class", "chrome-content"),
            ),
        )
        .attr("id", "chrome-specimen")
        .attr("class", "specimen chrome-specimen")
        .attr(
            "style",
            format!(
                "background: {}; color: {}; {font_variables}",
                css_color(chrome.surface_bg),
                css_color(chrome.body_text)
            ),
        ),
    ) as WorkshopView;
    let reader = state.reader_preview();
    let reader_name = reader.borrow().accessible_name().to_owned();
    let syntax = state.preview_syntax();
    let reader_body = Box::new(
        el(
            "article",
            custom_leaf(READER_LEAF_KEY, 280, 215)
                .attr("style", "display:block;width:100%;height:215px;")
                .attr("class", "reader-canvas")
                .attr("data-view-kind", "shared-reader")
                .attr("role", "img")
                .attr("aria-label", reader_name),
        )
        .attr("id", "reader-specimen")
        .attr("class", "specimen reader-specimen")
        .attr(
            "style",
            format!(
                "background: {}; color: {};",
                css_color(syntax.surface),
                css_color(syntax.emphasis)
            ),
        ),
    ) as WorkshopView;
    let syntax_body = Box::new(
        el(
            "div",
            (
                el("div", "garden.rs").attr("class", "code-filename").attr(
                    "style",
                    format!("color: {}; {label}", css_color(syntax.comment)),
                ),
                highlighted_code::<WorkshopState, ()>(WORKSHOP_CODE_SAMPLE, "rust", &syntax)
                    .attr("id", "syntax-code")
                    .attr("class", "syntax-highlight syntax-code")
                    .append_style(code)
                    .attr("role", "group")
                    .attr("aria-label", "Read-only Rust syntax preview"),
            ),
        )
        .attr("id", "syntax-specimen")
        .attr("class", "specimen syntax-specimen")
        .attr(
            "style",
            format!(
                "background: {}; color: {}; {font_variables}",
                css_color(syntax.surface),
                css_color(syntax.emphasis)
            ),
        ),
    ) as WorkshopView;
    let graph_body = Box::new(
        el(
            "div",
            (
                el("div", "Ideas find their neighbours").attr("class", "graph-heading"),
                el(
                    "div",
                    state.graph.view(|s: &mut WorkshopState| &mut s.graph),
                )
                .attr("class", "graph-component"),
                el("p", "Select a node to inspect its emphasis.").attr("class", "graph-caption"),
            ),
        )
        .attr("id", "graph-specimen")
        .attr("class", "specimen graph-specimen")
        .attr(
            "style",
            format!(
                "background: {}; color: {};",
                css_color(tokens.workbench_panel_background),
                css_color(chrome.body_text)
            ),
        ),
    ) as WorkshopView;
    Box::new(
        el(
            "div",
            vec![
                card("01", "Application chrome", chrome_body),
                card("02", "Reading", reader_body),
                card("03", "Syntax", syntax_body),
                card("04", "Graph & relationships", graph_body),
            ],
        )
        .attr("class", "specimen-grid"),
    )
}

fn card(number: &str, title: &str, content: WorkshopView) -> WorkshopView {
    Box::new(
        el(
            "section",
            (
                workspace_pane_header(
                    title,
                    format!("Specimen {number}"),
                    WorkspacePaneStatus::default(),
                    Box::new(el("div", ())),
                ),
                content,
            ),
        )
        .attr("class", "specimen-card"),
    )
}

fn palette_strip(state: &WorkshopState) -> WorkshopView {
    let palette = state.preview_palette();
    let effective = harmonized_seeds(state.draft_theme());
    let swatches: Vec<WorkshopView> = [
        ("Canvas", palette.bg),
        ("Surface", palette.surface),
        ("Text", palette.text),
        ("Primary", effective.primary),
        ("Secondary", effective.secondary),
        ("Tertiary", effective.tertiary),
        ("Success", palette.success),
        ("Danger", palette.danger),
    ]
    .into_iter()
    .map(|(label, color)| {
        Box::new(
            el(
                "div",
                (
                    el("div", ())
                        .attr("class", "palette-swatch")
                        .attr("style", format!("background: {};", css_color(color))),
                    el("span", label),
                    el("span", tinct::color_to_hex(color)).attr("class", "palette-hex"),
                ),
            )
            .attr("class", "palette-item"),
        ) as WorkshopView
    })
    .collect();
    Box::new(
        el(
            "section",
            (
                el("h3", "Derived palette"),
                el("div", swatches).attr("class", "palette-strip"),
            ),
        )
        .attr("class", "palette-section"),
    )
}

fn stylesheet_panel(state: &WorkshopState) -> WorkshopView {
    let preview = state.stylesheet_preview();
    let name = preview.borrow().accessible_name().to_owned();
    let diagnostics = preview.borrow().diagnostics();
    let mut children: Vec<WorkshopView> = vec![
        Box::new(el("h3", "Application stylesheet")),
        Box::new(
            el(
                "p",
                "An isolated application document using the exact selected stylesheet.",
            )
            .attr("class", "control-note"),
        ),
        Box::new(
            custom_leaf(STYLESHEET_LEAF_KEY, 550, 330)
                .attr("style", "display:block;width:100%;height:330px;")
                .attr("class", "application-canvas")
                .attr("data-view-kind", "application-stylesheet")
                .attr("role", "img")
                .attr("aria-label", name),
        ),
        Box::new(
            button(
                "Use preview as default",
                |s: &mut WorkshopState, _: PointerClick| s.use_preview_as_default(),
            )
            .attr("data-action", "default-mode"),
        ),
        Box::new(
            button(
                if state.advanced_open {
                    "Hide stylesheet editor"
                } else {
                    "Edit this mode's stylesheet"
                },
                |s: &mut WorkshopState, _: PointerClick| s.advanced_open = !s.advanced_open,
            )
            .attr("data-action", "toggle-stylesheet")
            .attr(
                "aria-expanded",
                if state.advanced_open { "true" } else { "false" },
            ),
        ),
    ];
    if state.advanced_open {
        children.push(Box::new(el("p", "CSS applies to the application document. Try body, .toolbar, .address-field, button, h1, p, a or .token-keyword. Empty CSS restores this mode's derived colors. Save includes applied and staged CSS.").attr("class", "control-note")));
        children.push(text_control(
            "mode-sheet",
            "Mode stylesheet CSS",
            true,
            false,
        ));
        children.push(Box::new(
            el(
                "div",
                (
                    button(
                        "Apply to preview",
                        |s: &mut WorkshopState, _: PointerClick| s.apply_stylesheet(),
                    )
                    .attr("data-action", "apply-stylesheet"),
                    button(
                        "Clear to derived",
                        |s: &mut WorkshopState, _: PointerClick| s.clear_stylesheet(),
                    )
                    .attr("data-action", "clear-stylesheet"),
                ),
            )
            .attr("class", "stylesheet-actions"),
        ));
    }
    for diagnostic in diagnostics {
        children.push(Box::new(
            el("p", diagnostic)
                .attr("class", "field-error")
                .attr("role", "status"),
        ));
    }
    Box::new(
        el("section", children)
            .attr("class", "stylesheet-panel")
            .attr("aria-label", "Application stylesheet preview"),
    )
}
