use super::{AppFrameInsets, HostOptions, WindowFrame};

#[test]
fn host_frame_is_the_default() {
    assert_eq!(
        HostOptions::default().effective_window_frame(),
        WindowFrame::Host
    );
}

#[test]
fn an_app_frame_is_explicit() {
    let options = HostOptions {
        window_frame: WindowFrame::App,
        ..Default::default()
    };
    assert_eq!(options.effective_window_frame(), WindowFrame::App);
}

#[test]
fn the_old_false_input_still_selects_an_app_frame() {
    let options = HostOptions {
        decorations: false,
        ..Default::default()
    };
    assert_eq!(options.effective_window_frame(), WindowFrame::App);
}

#[test]
fn app_frame_insets_only_apply_to_an_app_frame() {
    let insets = AppFrameInsets::uniform(12);
    let host = HostOptions {
        app_frame_insets: insets,
        ..Default::default()
    };
    assert_eq!(host.effective_app_frame_insets(), AppFrameInsets::NONE);
    assert!(!host.app_frame_is_transparent());

    let app = HostOptions {
        window_frame: WindowFrame::App,
        app_frame_insets: insets,
        ..Default::default()
    };
    assert_eq!(app.effective_app_frame_insets(), insets);
    assert!(app.app_frame_is_transparent());
}

#[test]
fn app_frame_insets_are_css_pixels_and_carry_zoom() {
    let insets = AppFrameInsets::uniform(8);
    assert_eq!(insets.scaled(2.0 * 1.25), AppFrameInsets::uniform(20));
    assert_eq!(insets.scaled(2.0), AppFrameInsets::uniform(16));
    assert_eq!(insets.scaled(2.0 * 1.0), insets.scaled(2.0));

    let uneven = AppFrameInsets {
        left: 8,
        right: 10,
        top: 12,
        bottom: 14,
    };
    assert_eq!(
        uneven.scaled(1.5),
        AppFrameInsets {
            left: 12,
            right: 15,
            top: 18,
            bottom: 21,
        }
    );
}
