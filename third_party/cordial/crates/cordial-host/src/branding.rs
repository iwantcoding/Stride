use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brand {
    Cordial,
    Frostbite,
}

impl Brand {
    pub fn name(self) -> &'static str {
        match self {
            Brand::Cordial => "Cordial",
            Brand::Frostbite => "Frostbite",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Brand::Cordial => "io.github.luohoa97.Cordial",
            Brand::Frostbite => "io.github.luohoa97.Cordial.Frostbite",
        }
    }
}

pub fn frostbite_on(month: u32, day: u32) -> bool {
    matches!((month, day), (12, 21) | (4, 1))
}

pub const BRAND_ENV: &str = "CORDIAL_BRAND";

pub fn resolve(override_value: Option<&str>, month: u32, day: u32) -> Brand {
    match override_value.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("frostbite") => Brand::Frostbite,
        Some(v) if v.eq_ignore_ascii_case("cordial") => Brand::Cordial,

        _ => {
            if frostbite_on(month, day) {
                Brand::Frostbite
            } else {
                Brand::Cordial
            }
        }
    }
}

pub fn current() -> Brand {
    static BRAND: OnceLock<Brand> = OnceLock::new();
    *BRAND.get_or_init(|| {
        let forced = std::env::var(BRAND_ENV).ok();
        let (month, day) = local_month_day();
        resolve(forced.as_deref(), month, day)
    })
}

fn local_month_day() -> (u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = (secs + local_offset_seconds()).div_euclid(86_400);
    civil_from_days(days)
}

fn local_offset_seconds() -> i64 {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return 0;
        }
        tm.tm_gmtoff as i64
    }
}

fn civil_from_days(z: i64) -> (u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_days_wear_the_other_face_and_nothing_else_does() {
        assert!(frostbite_on(4, 1), "April Fools'");
        assert!(frostbite_on(12, 21), "first day of northern winter");

        for (m, d) in [(3, 31), (4, 2), (12, 20), (12, 22), (1, 1), (6, 15)] {
            assert!(!frostbite_on(m, d), "{m}-{d} must stay Cordial");
        }
    }

    #[test]
    fn both_brands_name_an_icon_that_is_actually_installed() {
        for brand in [Brand::Cordial, Brand::Frostbite] {
            let path = format!(
                "{}/../../packaging/icons/hicolor/scalable/apps/{}.svg",
                env!("CARGO_MANIFEST_DIR"),
                brand.icon()
            );
            assert!(
                std::path::Path::new(&path).exists(),
                "{} is named but not installed at {path}",
                brand.icon()
            );
        }
    }

    #[test]
    fn both_icons_are_square_or_the_flatpak_export_refuses_them() {
        for brand in [Brand::Cordial, Brand::Frostbite] {
            let path = format!(
                "{}/../../packaging/icons/hicolor/scalable/apps/{}.svg",
                env!("CARGO_MANIFEST_DIR"),
                brand.icon()
            );
            let svg = std::fs::read_to_string(&path).expect("icon is readable");
            let head = &svg[..svg.len().min(600)];
            let attr = |name: &str| -> Option<f64> {
                let at = head.find(&format!("{name}=\""))? + name.len() + 2;
                head[at..].split('"').next()?.trim().parse().ok()
            };
            let w = attr("width");
            let h = attr("height");
            assert_eq!(
                (w, h),
                (w, w),
                "{}: width and height must both be set and equal, got {w:?}x{h:?}",
                brand.icon()
            );

            let vb: Vec<f64> = head
                .split("viewBox=\"")
                .nth(1)
                .expect("a viewBox")
                .split('"')
                .next()
                .unwrap()
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect();
            assert_eq!(vb.len(), 4, "{}: viewBox needs four numbers", brand.icon());
            assert_eq!(
                vb[2],
                vb[3],
                "{}: viewBox must be square, got {}x{}",
                brand.icon(),
                vb[2],
                vb[3]
            );
        }
    }

    #[test]
    fn the_calendar_conversion_is_right_at_the_edges() {
        assert_eq!(civil_from_days(0), (1, 1));
        assert_eq!(civil_from_days(59), (3, 1));
        assert_eq!(civil_from_days(365), (1, 1));

        assert_eq!(civil_from_days(19_782), (2, 29));
    }

    #[test]
    fn the_override_wins_over_the_calendar_in_both_directions() {
        assert_eq!(resolve(Some("frostbite"), 6, 15), Brand::Frostbite);

        assert_eq!(resolve(Some("cordial"), 4, 1), Brand::Cordial);

        assert_eq!(resolve(Some("  FrostBite "), 6, 15), Brand::Frostbite);
    }

    #[test]
    fn an_unset_or_unrecognised_value_leaves_the_calendar_in_charge() {
        assert_eq!(resolve(None, 4, 1), Brand::Frostbite);
        assert_eq!(resolve(None, 6, 15), Brand::Cordial);

        assert_eq!(resolve(Some("frostbight"), 6, 15), Brand::Cordial);
        assert_eq!(resolve(Some(""), 12, 21), Brand::Frostbite);
    }

    #[test]
    fn the_brand_is_decided_once_and_never_polled() {
        assert_eq!(current(), current());
    }
}
