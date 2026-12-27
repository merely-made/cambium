use cambium_rootstock::AppFrameInsets;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
use x11rb::wrapper::ConnectionExt as _;

const GTK_FRAME_EXTENTS: &[u8] = b"_GTK_FRAME_EXTENTS";

pub(crate) fn is_x11(window: &dyn Window) -> bool {
    window.window_handle().is_ok_and(|handle| {
        matches!(
            handle.as_raw(),
            RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)
        )
    })
}

fn device_extents(insets: AppFrameInsets, layout_scale: f64) -> [u32; 4] {
    let device = insets.scaled(layout_scale);
    [device.left, device.right, device.top, device.bottom]
}

pub(crate) fn publish_gtk_frame_extents(
    window: &dyn Window,
    insets: AppFrameInsets,
    layout_scale: f64,
) -> Result<Option<[u32; 4]>, String> {
    if insets.is_empty() {
        return Ok(None);
    }
    let handle = window
        .window_handle()
        .map_err(|error| format!("window handle unavailable: {error}"))?;
    let RawWindowHandle::Xlib(handle) = handle.as_raw() else {
        return Ok(None);
    };
    let xid = u32::try_from(handle.window)
        .map_err(|_| format!("X11 window id {} does not fit XID", handle.window))?;
    let extents = device_extents(insets, layout_scale);
    let (connection, _) =
        x11rb::connect(None).map_err(|error| format!("could not connect to DISPLAY: {error}"))?;
    let atom = connection
        .intern_atom(false, GTK_FRAME_EXTENTS)
        .map_err(|error| format!("could not intern _GTK_FRAME_EXTENTS: {error}"))?
        .reply()
        .map_err(|error| format!("could not read _GTK_FRAME_EXTENTS atom: {error}"))?
        .atom;
    connection
        .change_property32(PropMode::REPLACE, xid, atom, AtomEnum::CARDINAL, &extents)
        .map_err(|error| format!("could not set _GTK_FRAME_EXTENTS: {error}"))?
        .check()
        .map_err(|error| format!("X11 server rejected _GTK_FRAME_EXTENTS: {error}"))?;
    connection
        .flush()
        .map_err(|error| format!("could not flush _GTK_FRAME_EXTENTS: {error}"))?;
    Ok(Some(extents))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_insets_scale_to_x11_device_pixels_in_protocol_order() {
        assert_eq!(
            device_extents(
                AppFrameInsets {
                    left: 8,
                    right: 10,
                    top: 12,
                    bottom: 14,
                },
                1.5,
            ),
            [12, 15, 18, 21]
        );
    }

    #[test]
    fn published_extents_carry_zoom_because_the_app_draws_the_frame_in_css_pixels() {
        let insets = AppFrameInsets::uniform(8);
        assert_eq!(device_extents(insets, 2.0 * 1.25), [20, 20, 20, 20]);
        assert_eq!(device_extents(insets, 2.0), [16, 16, 16, 16]);
    }
}
