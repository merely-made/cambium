use cambium::{
    AnyView, FileEvent, FileFilter, GenetCtx, GenetElement, PointerClick, WorkspacePaneStatus,
    button, el, lens, map_message_result, open_file, slider, text_field_typed, textarea_typed,
    title_bar, workspace_pane_header,
};
use tabard::theme::registry::Harmony;
use tinct::Srgb;

use crate::{ExportFormat, SeedRole, WorkshopState};

mod previews;

pub type WorkshopView = Box<dyn AnyView<WorkshopState, (), GenetCtx, GenetElement>>;

pub const WORKSHOP_CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/workshop.css"));

pub const WORKSHOP_CODE_SAMPLE: &str = "// A little colour, everywhere\nfn garden() {\n    let season = \"spring\";\n    grow(season, 24);\n}";

pub fn workshop_view(state: &WorkshopState) -> WorkshopView {
    workshop_view_with_captions(state, Box::new(el("div", ())))
}

pub fn workshop_view_with_captions(state: &WorkshopState, captions: WorkshopView) -> WorkshopView {
    workshop_surface(state, header(state, captions))
}

pub fn embedded_workshop_view(state: &WorkshopState) -> WorkshopView {
    let toolbar = Box::new(
        el(
            "div",
            (el("h2", "Appearance workshop"), header_actions(state)),
        )
        .attr("class", "workshop-section-header"),
    );
    workshop_surface(state, toolbar)
}

fn workshop_surface(state: &WorkshopState, toolbar: WorkshopView) -> WorkshopView {
    Box::new(
        el(
            "main",
            vec![
                toolbar,
                close_confirmation(state),
                body(state),
                footer(state),
            ],
        )
        .attr("class", "tabard-workshop instrument-workspace")
        .attr("lang", "en")
        .attr("data-surface", "tabard.workshop.v1")
        .attr("data-theme-definition", state.draft_theme().id.clone()),
    )
}

fn close_confirmation(state: &WorkshopState) -> WorkshopView {
    if !state.close_requested() {
        return Box::new(el("div", ()).attr("hidden", ""));
    }
    Box::new(
        el(
            "section",
            (
                el(
                    "p",
                    format!(
                        "Save changes to {} before closing?",
                        state.draft_theme().name
                    ),
                ),
                button(
                    "Save and close",
                    |s: &mut WorkshopState, _: PointerClick| s.save_and_close(),
                )
                .attr("data-action", "save-close"),
                button(
                    "Close without saving",
                    |s: &mut WorkshopState, _: PointerClick| s.discard_and_close(),
                )
                .attr("data-action", "discard-close"),
                button("Keep editing", |s: &mut WorkshopState, _: PointerClick| {
                    s.cancel_close()
                })
                .attr("data-action", "cancel-close"),
            ),
        )
        .attr("class", "confirmation close-confirmation")
        .attr("role", "group")
        .attr("aria-label", "Unsaved theme close confirmation"),
    )
}

fn header(state: &WorkshopState, captions: WorkshopView) -> WorkshopView {
    title_bar(
        Box::new(
            el("div", "T")
                .attr("class", "tabard-mark")
                .attr("aria-hidden", "true"),
        ),
        Box::new(
            el("div", (el("h1", "Tabard"), el("p", "Appearance workshop")))
                .attr("class", "brand-title"),
        ),
        header_actions(state),
        captions,
    )
}

fn header_actions(state: &WorkshopState) -> WorkshopView {
    let save_text = if state.is_dirty() {
        "Unsaved theme"
    } else {
        "Saved theme"
    };
    Box::new(
        el(
            "div",
            (
                el("span", save_text).attr("class", "save-state"),
                cambium::icon_button("↶", "Undo", |s: &mut WorkshopState, _: PointerClick| {
                    s.undo()
                })
                .attr("data-action", "undo"),
                cambium::icon_button("↷", "Redo", |s: &mut WorkshopState, _: PointerClick| {
                    s.redo()
                })
                .attr("data-action", "redo"),
                cambium::icon_button(
                    "▣",
                    "Save theme",
                    |s: &mut WorkshopState, _: PointerClick| s.save(),
                )
                .attr("data-action", "save")
                .attr("class", "primary-button"),
            ),
        )
        .attr("class", "header-actions"),
    )
}

fn body(state: &WorkshopState) -> WorkshopView {
    Box::new(el("div", vec![editor(state), previews::view(state)]).attr("class", "workshop-body"))
}

pub(crate) fn text_control(
    key: &'static str,
    label: &'static str,
    multiline: bool,
    invalid: bool,
) -> WorkshopView {
    Box::new(lens(
        move |input: &mut cambium::TextInput| {
            let field = if multiline {
                textarea_typed(input)
            } else {
                text_field_typed(input)
            };
            field
                .attr(
                    "class",
                    if multiline {
                        "tabard-stylesheet-input"
                    } else {
                        "tabard-text-input"
                    },
                )
                .attr("role", "textbox")
                .attr("aria-label", label)
                .attr("data-field", key)
                .attr("aria-invalid", if invalid { "true" } else { "false" })
        },
        move |s: &mut WorkshopState| s.text_field_mut(key).expect("registered workshop field"),
    ))
}

fn export_controls(state: &WorkshopState) -> WorkshopView {
    let formats: Vec<WorkshopView> = ExportFormat::ALL
        .into_iter()
        .map(|format| {
            Box::new(
                button(
                    format.label(),
                    move |s: &mut WorkshopState, _: PointerClick| s.set_export_format(format),
                )
                .attr("data-export-format", format.as_key())
                .attr(
                    "aria-pressed",
                    if state.export_format() == format {
                        "true"
                    } else {
                        "false"
                    },
                ),
            ) as WorkshopView
        })
        .collect();
    let mut children: Vec<WorkshopView> = vec![
        Box::new(el("h3", "Take your theme with you")),
        Box::new(
            el("div", formats)
                .attr("class", "export-formats")
                .attr("role", "group")
                .attr("aria-label", "Export format"),
        ),
        Box::new(
            el(
                "p",
                match state.export_format() {
                    ExportFormat::ThemeJson => {
                        "Complete editable theme, including harmony and mode stylesheets."
                    },
                    ExportFormat::Css => {
                        "Color, syntax and font variables for the selected standard preview mode."
                    },
                    ExportFormat::Dtcg => "Design tokens for the selected standard preview mode.",
                },
            )
            .attr("class", "control-note"),
        ),
        Box::new(
            button("Export…", |s: &mut WorkshopState, _: PointerClick| {
                s.request_export()
            })
            .attr("data-action", "export")
            .attr("class", "primary-button"),
        ),
    ];
    if let Some(path) = state.replacement_path() {
        children.push(Box::new(
            el(
                "div",
                (
                    el(
                        "p",
                        format!("{} already exists. Replace that file?", path.display()),
                    ),
                    button("Replace file", |s: &mut WorkshopState, _: PointerClick| {
                        s.replace_export()
                    })
                    .attr("data-action", "replace-export"),
                    button(
                        "Keep existing file",
                        |s: &mut WorkshopState, _: PointerClick| s.cancel_export(),
                    )
                    .attr("data-action", "cancel-export"),
                ),
            )
            .attr("class", "confirmation")
            .attr("role", "group")
            .attr("aria-label", "Replace exported file confirmation"),
        ));
    }
    Box::new(el("section", children).attr("class", "control-group export-controls"))
}

fn editor(state: &WorkshopState) -> WorkshopView {
    let field = map_message_result(
        lens(
            |name: &mut cambium::TextInput| {
                text_field_typed(name)
                    .attr("class", "tabard-text-input")
                    .attr("role", "textbox")
                    .attr("aria-label", "Theme name")
                    .attr("data-field", "name")
            },
            |s: &mut WorkshopState| &mut s.name,
        ),
        |s: &mut WorkshopState, result| {
            s.sync_name();
            result
        },
    );
    let seed_buttons: Vec<WorkshopView> = SeedRole::ALL
        .into_iter()
        .map(|role| {
            let color = css_color(role.color(state.draft_theme()));
            Box::new(
                button(
                    role.label(),
                    move |s: &mut WorkshopState, _: PointerClick| s.set_seed(role),
                )
                .attr("data-seed", role.label().to_ascii_lowercase())
                .attr(
                    "aria-pressed",
                    if role == state.seed_role() {
                        "true"
                    } else {
                        "false"
                    },
                )
                .attr("class", "seed-button")
                .attr("style", format!("border-inline-start: 7px solid {color};")),
            ) as WorkshopView
        })
        .collect();
    let mut controls: Vec<WorkshopView> = vec![
        workspace_pane_header(
            "Your theme",
            state.draft_theme().name.clone(),
            WorkspacePaneStatus {
                dirty: state.has_changes(),
                ..Default::default()
            },
            Box::new(el("div", ())),
        ),
        Box::new(
            el(
                "label",
                (el("span", "Theme name").attr("class", "field-label"), field),
            )
            .attr("class", "name-control"),
        ),
        Box::new(
            el(
                "div",
                (
                    el("h3", "Seed colours"),
                    el("div", seed_buttons).attr("class", "seed-picker"),
                ),
            )
            .attr("class", "control-group"),
        ),
    ];
    for (i, label) in ["Hue", "Saturation", "Lightness"].into_iter().enumerate() {
        if i == 0 && state.hue_follows_primary() {
            controls.push(Box::new(
                el(
                    "p",
                    "Hue follows Primary in this harmony. Choose Independent to edit it directly.",
                )
                .attr("class", "control-note")
                .attr("id", "harmony-hue-note"),
            ));
            continue;
        }
        let value = state.channels[i].value;
        let display = if i == 0 {
            format!("{:.0}°", value * 360.0)
        } else {
            format!("{:.0}%", value * 100.0)
        };
        let field_key = ["seed-hue", "seed-saturation", "seed-lightness"][i];
        let control = map_message_result(
            lens(
                move |value: &mut cambium::Slider| slider(value),
                move |s: &mut WorkshopState| &mut s.channels[i],
            ),
            |s: &mut WorkshopState, result| {
                s.sync_channels();
                result
            },
        );
        controls.push(Box::new(
            el(
                "div",
                (
                    el(
                        "div",
                        (
                            el("span", label),
                            el("span", display).attr("class", "channel-value"),
                        ),
                    )
                    .attr("class", "channel-label"),
                    el("div", control).attr("data-field", field_key),
                ),
            )
            .attr("class", "channel-control"),
        ));
    }
    controls.push(Box::new(
        el(
            "div",
            (
                el("div", "Authored seed").attr("class", "field-label"),
                el(
                    "div",
                    (
                        el("span", ()).attr("class", "large-swatch").attr(
                            "style",
                            format!(
                                "background: {};",
                                css_color(state.seed_role().color(state.draft_theme()))
                            ),
                        ),
                        text_control(
                            "seed-hex",
                            "Seed hex color",
                            false,
                            state.hex_error.is_some(),
                        ),
                    ),
                )
                .attr("class", "seed-value"),
            ),
        )
        .attr("class", "control-group"),
    ));
    controls.push(Box::new(
        button("Apply color", |s: &mut WorkshopState, _: PointerClick| {
            s.apply_hex();
        })
        .attr("data-action", "apply-hex"),
    ));
    if let Some(error) = &state.hex_error {
        controls.push(Box::new(
            el("p", error.clone())
                .attr("class", "field-error")
                .attr("role", "alert"),
        ));
    }
    let harmony = state.draft_theme().harmony;
    let active = match harmony {
        Harmony::Custom => "custom",
        Harmony::Locked {
            secondary_deg,
            tertiary_deg,
        } if secondary_deg == 120.0 && tertiary_deg == 240.0 => "triadic",
        Harmony::Locked {
            secondary_deg,
            tertiary_deg,
        } if secondary_deg == 30.0 && tertiary_deg == -30.0 => "analogous",
        Harmony::Locked {
            secondary_deg,
            tertiary_deg,
        } if secondary_deg == 180.0 && tertiary_deg == 150.0 => "complementary",
        Harmony::Locked { .. } => "lock",
    };
    let harmonies: Vec<WorkshopView> = [
        ("Independent", "custom"),
        ("Triadic", "triadic"),
        ("Analogous", "analogous"),
        ("Complementary", "complementary"),
    ]
    .into_iter()
    .map(|(label, key)| {
        Box::new(
            button(label, move |s: &mut WorkshopState, _: PointerClick| {
                s.set_harmony(key)
            })
            .attr("data-harmony", key)
            .attr("aria-pressed", if active == key { "true" } else { "false" }),
        ) as WorkshopView
    })
    .collect();
    controls.push(Box::new(
        el(
            "div",
            (
                el("h3", "Accent harmony"),
                el("div", harmonies).attr("class", "harmony-picker"),
                el(
                    "p",
                    "Harmony derives the accent hues together. Your original seeds stay available.",
                )
                .attr("class", "control-note"),
            ),
        )
        .attr("class", "control-group"),
    ));
    controls.push(crate::typography::controls(state));
    let themes: Vec<WorkshopView> = state
        .registry()
        .list()
        .into_iter()
        .map(|theme| {
            let id = theme.id.clone();
            Box::new(
                button(
                    theme.name.clone(),
                    move |s: &mut WorkshopState, _: PointerClick| s.select_theme(&id),
                )
                .attr("data-theme-id", theme.id.clone())
                .attr("class", "library-theme"),
            ) as WorkshopView
        })
        .collect();
    controls.push(Box::new(
        el(
            "div",
            (
                el("h3", "Theme library"),
                el("div", themes).attr("class", "library-list"),
            ),
        )
        .attr("class", "control-group"),
    ));
    controls.push(Box::new(
        el(
            "div",
            (
                button("New copy", |s: &mut WorkshopState, _: PointerClick| {
                    s.new_copy()
                })
                .attr("data-action", "new-copy"),
                button(
                    "Discard changes",
                    |s: &mut WorkshopState, _: PointerClick| s.discard(),
                )
                .attr("data-action", "discard"),
                button(
                    "Reopen library",
                    |s: &mut WorkshopState, _: PointerClick| s.reopen(),
                )
                .attr("data-action", "reopen"),
            ),
        )
        .attr("class", "library-actions"),
    ));
    controls.push(Box::new(open_file(
        button(
            "Import theme…",
            |s: &mut WorkshopState, _: PointerClick| s.request_import(),
        )
        .attr("data-action", "import"),
        state.import_requested(),
        FileFilter::extensions(["json"]),
        |s: &mut WorkshopState, event: FileEvent| s.accept_import(event),
    )));
    controls.push(Box::new(
        button(
            "Delete theme…",
            |s: &mut WorkshopState, _: PointerClick| s.request_delete(),
        )
        .attr("data-action", "delete"),
    ));
    if state.delete_requested() {
        controls.push(Box::new(
            el(
                "div",
                (
                    el(
                        "p",
                        format!("Delete {} from your library?", state.draft_theme().name),
                    ),
                    button(
                        "Delete permanently",
                        |s: &mut WorkshopState, _: PointerClick| s.confirm_delete(),
                    )
                    .attr("data-action", "confirm-delete"),
                    button("Keep theme", |s: &mut WorkshopState, _: PointerClick| {
                        s.cancel_delete()
                    })
                    .attr("data-action", "cancel-delete"),
                ),
            )
            .attr("class", "confirmation")
            .attr("role", "group")
            .attr("aria-label", "Delete theme confirmation"),
        ));
    }
    controls.push(export_controls(state));
    Box::new(
        el("aside", controls)
            .attr("class", "theme-editor workspace-controls")
            .attr("aria-label", "Theme editor"),
    )
}

fn footer(state: &WorkshopState) -> WorkshopView {
    Box::new(
        el(
            "footer",
            (
                el("span", state.status().to_owned())
                    .attr("id", "workshop-status")
                    .attr("role", "status")
                    .attr("aria-live", "polite"),
                el(
                    "span",
                    if state.library_path().is_some() {
                        "Authored themes are saved to your library."
                    } else {
                        "Themes are kept for this session."
                    },
                )
                .attr("class", "footer-note"),
            ),
        )
        .attr("class", "workshop-footer"),
    )
}

fn css_color(color: Srgb) -> String {
    format!(
        "rgba({}, {}, {}, {:.4})",
        color.r,
        color.g,
        color.b,
        f64::from(color.a) / 255.0
    )
}
