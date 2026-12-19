pub const MARKER: &str = "GAMESCOPE_WAYLAND_DISPLAY";

pub fn inside(marker: Option<&str>) -> bool {
    marker.is_some_and(|v| !v.is_empty())
}

pub fn wayland_usable(
    wayland_display: Option<&str>,
    display: Option<&str>,
    marker: Option<&str>,
) -> bool {
    if !wayland_display.is_some_and(|v| !v.is_empty()) {
        return false;
    }
    !(inside(marker) && display.is_some_and(|v| !v.is_empty()))
}

pub fn wayland_usable_here() -> bool {
    let get = |k: &str| std::env::var(k).ok();
    wayland_usable(
        get("WAYLAND_DISPLAY").as_deref(),
        get("DISPLAY").as_deref(),
        get(MARKER).as_deref(),
    )
}

pub fn inside_here() -> bool {
    inside(std::env::var(MARKER).ok().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_wayland_display_is_no_compositor() {
        assert!(!wayland_usable(Some(""), Some(":2"), Some("gamescope-0")));

        assert!(!wayland_usable(Some(""), Some(":0"), None));
    }

    #[test]
    fn a_real_compositor_is_used() {
        assert!(wayland_usable(Some("wayland-0"), Some(":0"), None));
        assert!(wayland_usable(Some("wayland-1"), None, None));
    }

    #[test]
    fn gamescopes_own_wayland_socket_is_not_one_the_game_can_embed_in() {
        assert!(!wayland_usable(
            Some("gamescope-0"),
            Some(":2"),
            Some("gamescope-0")
        ));
    }

    #[test]
    fn with_no_x_display_to_fall_back_on_wayland_is_still_tried() {
        assert!(wayland_usable(
            Some("gamescope-0"),
            None,
            Some("gamescope-0")
        ));
        assert!(wayland_usable(
            Some("gamescope-0"),
            Some(""),
            Some("gamescope-0")
        ));
    }

    #[test]
    fn nothing_set_is_x11() {
        assert!(!wayland_usable(None, Some(":0"), None));
    }

    #[test]
    fn the_marker_must_name_something() {
        assert!(inside(Some("gamescope-0")));
        assert!(!inside(Some("")));
        assert!(!inside(None));
    }
}
