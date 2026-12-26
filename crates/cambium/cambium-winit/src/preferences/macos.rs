use std::ptr::NonNull;

use block2::RcBlock;
use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSLocale, NSNotification, NSNotificationCenter, NSString,
    NSUserDefaults, ns_string,
};

use cambium::preferences::{Contrast, Motion, Preferences, Scheme};

pub(super) fn read() -> Preferences {
    let workspace = NSWorkspace::sharedWorkspace();
    let style =
        NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle"));
    let is_dark = style.is_some_and(|style| style.to_string() == "Dark");
    Preferences {
        motion: if workspace.accessibilityDisplayShouldReduceMotion() {
            Motion::Reduced
        } else {
            Motion::Full
        },
        contrast: if workspace.accessibilityDisplayShouldIncreaseContrast() {
            Contrast::More
        } else {
            Contrast::Normal
        },
        scheme: Some(if is_dark { Scheme::Dark } else { Scheme::Light }),
        // macOS has a text size for each of its own apps, and none for others.
        text_scale: 1.0,
    }
}

pub(super) fn region() -> Option<String> {
    super::tag_of(&NSLocale::currentLocale().localeIdentifier().to_string())
}

pub(super) fn listen() {
    let hear = |center: &NSNotificationCenter, name: &NSString| {
        let block = RcBlock::new(|_: NonNull<NSNotification>| super::changed());
        // SAFETY: the block holds nothing and may run on any thread. The center keeps the observer
        // for good.
        unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
        };
    };
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: a constant of AppKit.
    let display = unsafe { NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification };
    hear(&workspace, display);
    let everywhere = NSDistributedNotificationCenter::defaultCenter();
    hear(
        &everywhere,
        ns_string!("AppleInterfaceThemeChangedNotification"),
    );
}
