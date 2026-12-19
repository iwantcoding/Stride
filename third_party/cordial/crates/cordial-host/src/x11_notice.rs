















use libadwaita as adw;
use libadwaita::prelude::*;


pub const REPORT_ACTION: &str = "win.report";


pub const TEXT: &str = "X11 support is buggy. If something goes wrong, try Wayland.";



pub const BUTTON: &str = "Report a Problem";






pub fn uses_x11(cordial_x11_set: bool, wayland_display_set: bool) -> bool {

    cordial_shell::doctor::uses_x11(cordial_x11_set, wayland_display_set)
}


pub fn running_on_x11() -> bool {


    uses_x11(
        std::env::var_os("CORDIAL_X11").is_some(),
        cordial_shell::gamescope::wayland_usable_here(),
    )
}





pub fn banner_text(x11: bool) -> Option<&'static str> {
    x11.then_some(TEXT)
}



pub fn build(x11: bool) -> adw::Banner {
    let banner = adw::Banner::new(banner_text(x11).unwrap_or(""));
    banner.set_button_label(Some(BUTTON));
    banner.set_action_name(Some(REPORT_ACTION));
    banner.set_revealed(x11);
    banner
}

#[cfg(test)]
mod tests {
    use super::*;



    #[test]
    fn x11_is_chosen_exactly_as_the_loader_chooses_it() {
        assert!(!uses_x11(false, true), "a Wayland session with nothing forced");
        assert!(uses_x11(true, true), "CORDIAL_X11 forces X11 over a compositor");
        assert!(uses_x11(false, false), "no compositor leaves X11");
        assert!(uses_x11(true, false));
    }

    #[test]
    fn the_notice_shows_under_x11_and_only_there() {
        assert_eq!(banner_text(true), Some(TEXT));
        assert_eq!(banner_text(false), None);
    }




    #[test]
    fn the_button_names_the_report_action() {
        assert_eq!(REPORT_ACTION, "win.report");
        assert!(TEXT.len() < 80, "a banner is one line: {TEXT}");
    }
}
