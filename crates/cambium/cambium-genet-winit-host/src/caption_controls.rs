use cambium::{TitleBarSlot, button_with, el};

use crate::WindowCommands;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptionPlatform {
    Windows,
    MacOs,
    Linux,
    Other,
}

fn current_caption_platform() -> CaptionPlatform {
    if cfg!(target_os = "windows") {
        CaptionPlatform::Windows
    } else if cfg!(target_os = "macos") {
        CaptionPlatform::MacOs
    } else if cfg!(target_os = "linux") {
        CaptionPlatform::Linux
    } else {
        CaptionPlatform::Other
    }
}

fn default_window_frame(platform: CaptionPlatform) -> crate::WindowFrame {
    match platform {
        CaptionPlatform::Windows | CaptionPlatform::MacOs | CaptionPlatform::Linux => {
            crate::WindowFrame::App
        }
        CaptionPlatform::Other => crate::WindowFrame::Host,
    }
}

fn uses_explicit_caption_controls(
    platform: CaptionPlatform,
    frame: crate::WindowFrame,
) -> bool {
    frame == crate::WindowFrame::App && platform != CaptionPlatform::MacOs
}

pub fn platform_window_frame() -> crate::WindowFrame {
    default_window_frame(current_caption_platform())
}

pub fn desktop_window<State: 'static>(
    mark: &str,
    title: &str,
    commands: &WindowCommands,
    body: TitleBarSlot<State>,
) -> TitleBarSlot<State> {
    let bar = cambium::title_bar(
        Box::new(el("span", mark.to_owned()).attr("aria-hidden", "true")),
        Box::new(el("span", title.to_owned())),
        Box::new(String::new()),
        platform_caption_controls(commands, &Default::default()),
    );
    Box::new(
        el("div", (bar, el("div", body).attr("class", "cambium-window-body")))
            .attr("class", "cambium-window"),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionLabels {
    pub minimize: String,
    pub maximize: String,
    pub close: String,
}

impl Default for CaptionLabels {
    fn default() -> Self {
        Self {
            minimize: "Minimize".into(),
            maximize: "Maximize".into(),
            close: "Close".into(),
        }
    }
}

pub fn window_caption_controls<State: 'static>(
    commands: &WindowCommands,
    labels: &CaptionLabels,
) -> TitleBarSlot<State> {
    window_caption_controls_with_state(commands, labels, false)
}

fn caption_mark<State: 'static>(kind: &str) -> TitleBarSlot<State> {
    let parts: Vec<TitleBarSlot<State>> = (0..2)
        .map(|part| -> TitleBarSlot<State> {
            Box::new(el("span", ()).attr(
                "class",
                format!("window-caption-part window-caption-part-{part}"),
            ))
        })
        .collect();
    Box::new(
        el("span", parts)
            .attr("class", format!("window-caption-mark window-caption-{kind}"))
            .attr("aria-hidden", "true"),
    )
}

pub fn window_caption_controls_with_state<State: 'static>(
    commands: &WindowCommands,
    labels: &CaptionLabels,
    maximized: bool,
) -> TitleBarSlot<State> {
    let minimize = commands.clone();
    let maximize = commands.clone();
    let close = commands.clone();
    let buttons: Vec<TitleBarSlot<State>> = vec![
        Box::new(
            button_with(caption_mark("minimize"), move |_: &mut State, _| minimize.minimize())
                .attr("aria-label", labels.minimize.clone())
                .attr("data-window-action", "minimize"),
        ),
        Box::new(
            button_with(caption_mark(if maximized { "restore" } else { "maximize" }), move |_: &mut State, _| maximize.toggle_maximize())
                .attr("aria-label", labels.maximize.clone())
                .attr("data-window-action", "maximize"),
        ),
        Box::new(
            button_with(caption_mark("close"), move |_: &mut State, _| close.close())
                .attr("aria-label", labels.close.clone())
                .attr("data-window-action", "close"),
        ),
    ];
    Box::new(
        el("div", buttons)
            .attr("class", "window-caption-controls")
            .attr("style", "--app-region: no-drag;"),
    )
}

pub fn platform_caption_controls<State: 'static>(
    commands: &WindowCommands,
    labels: &CaptionLabels,
) -> TitleBarSlot<State> {
    caption_controls_for_frame(commands, labels, crate::WindowFrame::App)
}

pub fn caption_controls_for_frame<State: 'static>(
    commands: &WindowCommands,
    labels: &CaptionLabels,
    frame: crate::WindowFrame,
) -> TitleBarSlot<State> {
    if uses_explicit_caption_controls(current_caption_platform(), frame) {
        window_caption_controls(commands, labels)
    } else {
        Box::new(String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::{CaptionPlatform, default_window_frame, uses_explicit_caption_controls};
    use crate::WindowFrame;

    #[test]
    fn platform_frame_defaults_are_explicit_for_desktop_targets() {
        for platform in [
            CaptionPlatform::Windows,
            CaptionPlatform::MacOs,
            CaptionPlatform::Linux,
        ] {
            assert_eq!(default_window_frame(platform), WindowFrame::App);
        }
        assert_eq!(
            default_window_frame(CaptionPlatform::Other),
            WindowFrame::Host
        );
    }

    #[test]
    fn frame_caption_policy_preserves_native_controls_where_the_host_owns_them() {
        for platform in [
            CaptionPlatform::Windows,
            CaptionPlatform::Linux,
            CaptionPlatform::Other,
        ] {
            assert!(!uses_explicit_caption_controls(platform, WindowFrame::Host));
            assert!(uses_explicit_caption_controls(platform, WindowFrame::App));
        }
        assert!(!uses_explicit_caption_controls(
            CaptionPlatform::MacOs,
            WindowFrame::Host
        ));
        assert!(!uses_explicit_caption_controls(
            CaptionPlatform::MacOs,
            WindowFrame::App
        ));
    }
}
