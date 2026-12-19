use std::path::{Path, PathBuf};

const URL: &str = "https://apis.roblox.com/browser-tracker-api/device/initialize";

pub const COOKIE: &str = "RBXEventTrackerV2";

fn id_path(data_dir: &Path) -> PathBuf {
    data_dir.join("browser-tracker-id")
}

pub fn is_valid_id(value: &str) -> bool {
    if value.is_empty() || value.len() > 20 || value.starts_with('0') {
        return false;
    }
    matches!(value.parse::<u64>(), Ok(n) if n != 0)
}

pub fn stored_id(data_dir: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(id_path(data_dir)).ok()?;
    let trimmed = raw.trim().to_string();
    is_valid_id(&trimmed).then_some(trimmed)
}

pub fn store_id(data_dir: &Path, id: &str) -> std::io::Result<()> {
    if !is_valid_id(id) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a tracker id",
        ));
    }
    if let Some(parent) = id_path(data_dir).parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(id_path(data_dir), id)
}

pub fn tracker_from_set_cookie(header: &str) -> Option<String> {
    let part = header.split(';').next()?.trim();
    let (name, value) = part.split_once('=')?;
    if name.trim() != COOKIE {
        return None;
    }
    let v = value.trim();
    (!v.is_empty()).then(|| v.to_string())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Initialised(String),

    NoCookie,

    Failed(String),
}

pub fn initialise(id: &str) -> Outcome {
    let url = format!("{URL}?suggestedBrowserTrackerId={id}");
    match ureq::get(&url).call() {
        Ok(response) => {
            let set_cookie = response
                .headers()
                .get_all("set-cookie")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .find_map(tracker_from_set_cookie);
            match set_cookie {
                Some(v) => Outcome::Initialised(v),
                None => Outcome::NoCookie,
            }
        }
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_a_nonzero_decimal_without_a_leading_zero() {
        assert!(is_valid_id("1"));
        assert!(is_valid_id("18446744073709551615"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("0"));
        assert!(!is_valid_id("0123"));
        assert!(!is_valid_id("12a4"));
        assert!(!is_valid_id("-5"));

        assert!(!is_valid_id("123456789012345678901"));
    }

    #[test]
    fn the_tracker_cookie_is_read_out_of_a_set_cookie_header() {
        assert_eq!(
            tracker_from_set_cookie(
                "RBXEventTrackerV2=CreateDate=1/1/2026; Path=/; Domain=.roblox.com"
            )
            .as_deref(),
            Some("CreateDate=1/1/2026")
        );
    }

    #[test]
    fn another_cookie_is_not_mistaken_for_the_tracker() {
        assert_eq!(tracker_from_set_cookie("RBXSource=abc; Path=/"), None);
        assert_eq!(
            tracker_from_set_cookie("SomethingElse=x; RBXEventTrackerV2=sneaky"),
            None
        );
    }

    #[test]
    fn an_empty_value_is_not_an_identity() {
        assert_eq!(tracker_from_set_cookie("RBXEventTrackerV2=; Path=/"), None);
    }

    #[test]
    fn an_id_survives_a_round_trip_through_the_profile() {
        let dir = std::env::temp_dir().join(format!("cordial-bt-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(stored_id(&dir), None);
        store_id(&dir, "1234567890").unwrap();
        assert_eq!(stored_id(&dir).as_deref(), Some("1234567890"));

        std::fs::write(id_path(&dir), "not-an-id").unwrap();
        assert_eq!(stored_id(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rubbish_id_is_refused_rather_than_written() {
        let dir = std::env::temp_dir().join(format!("cordial-bt-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(store_id(&dir, "0").is_err());
        assert!(!id_path(&dir).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
