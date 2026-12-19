pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const GIT_SHA: Option<&str> = option_env!("CORDIAL_GIT_SHA");

pub const NOTICE: &str = concat!(
    "Cordial ",
    env!("CARGO_PKG_VERSION"),
    " — GPL-3.0-or-later — https://github.com/luohoa97/cordial"
);

pub fn full() -> String {
    match GIT_SHA {
        Some(sha) => format!("{VERSION} ({sha})"),
        None => VERSION.to_string(),
    }
}

pub const UPSTREAM_REPO: &str = "luohoa97/cordial";

pub const OFFICIAL_BUILD: Option<&str> = option_env!("CORDIAL_OFFICIAL_BUILD");

pub const BUILD_REMOTE: Option<&str> = option_env!("CORDIAL_BUILD_REMOTE");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Official,

    Unofficial { remote: Option<String> },
}

pub fn origin_from(official: Option<&str>, remote: Option<&str>) -> Origin {
    match official.map(str::trim) {
        Some(slug) if slug.eq_ignore_ascii_case(UPSTREAM_REPO) => Origin::Official,

        Some(slug) if slug.split('/').count() == 2 && !slug.contains(char::is_whitespace) => {
            Origin::Unofficial {
                remote: Some(format!("https://github.com/{slug}")),
            }
        }
        _ => Origin::Unofficial {
            remote: remote.map(str::to_string),
        },
    }
}

pub fn origin() -> Origin {
    origin_from(OFFICIAL_BUILD, BUILD_REMOTE)
}

impl Origin {
    pub fn text(&self) -> String {
        match self {
            Origin::Official => "Official build".into(),
            Origin::Unofficial {
                remote: Some(remote),
            } => format!("Unofficial build from {remote}"),
            Origin::Unofficial { remote: None } => "Unofficial build".into(),
        }
    }

    pub fn is_official(&self) -> bool {
        matches!(self, Origin::Official)
    }

    pub fn github_slug(&self) -> Option<String> {
        let Origin::Unofficial {
            remote: Some(remote),
        } = self
        else {
            return None;
        };
        let path = remote.strip_prefix("https://github.com/")?;
        (path.split('/').count() == 2).then(|| path.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_a_plain_semver_with_nothing_appended() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "not major.minor.patch: {VERSION}");
        for p in parts {
            assert!(
                p.chars().all(|c| c.is_ascii_digit()),
                "{VERSION} has a non-numeric component, so it is not orderable"
            );
        }
    }

    #[test]
    fn the_notice_carries_the_version_the_licence_and_the_project() {
        assert!(
            NOTICE.contains(VERSION),
            "{NOTICE} does not name this build"
        );
        assert!(
            NOTICE.contains("GPL-3.0-or-later"),
            "{NOTICE} does not state the licence"
        );
        assert!(
            NOTICE.contains("https://github.com/luohoa97/cordial"),
            "{NOTICE} does not say where this came from"
        );
    }

    #[test]
    fn full_keeps_the_commit_in_brackets() {
        let text = full();
        assert!(
            text.starts_with(VERSION),
            "{text} does not start with {VERSION}"
        );
        match GIT_SHA {
            Some(sha) => {
                assert_eq!(text, format!("{VERSION} ({sha})"));
                assert!(text.contains('('), "the commit must be bracketed: {text}");
            }
            None => assert_eq!(text, VERSION),
        }
    }

    #[test]
    fn only_the_upstream_repository_is_official() {
        assert_eq!(
            origin_from(Some("luohoa97/cordial"), None),
            Origin::Official
        );

        assert_eq!(
            origin_from(
                Some("somebody/cordial"),
                Some("https://github.com/runner/checkout")
            ),
            Origin::Unofficial {
                remote: Some("https://github.com/somebody/cordial".into())
            }
        );

        assert_eq!(
            origin_from(None, Some("https://github.com/somebody/cordial")),
            Origin::Unofficial {
                remote: Some("https://github.com/somebody/cordial".into())
            }
        );
        assert_eq!(origin_from(None, None), Origin::Unofficial { remote: None });

        assert_eq!(
            origin_from(Some("  "), None),
            Origin::Unofficial { remote: None }
        );
        assert_eq!(
            origin_from(Some("not a repo"), None),
            Origin::Unofficial { remote: None }
        );
    }

    #[test]
    fn the_origin_reads_as_one_plain_line() {
        assert_eq!(Origin::Official.text(), "Official build");
        assert_eq!(
            Origin::Unofficial { remote: None }.text(),
            "Unofficial build"
        );
        assert_eq!(
            Origin::Unofficial {
                remote: Some("https://github.com/a/b".into())
            }
            .text(),
            "Unofficial build from https://github.com/a/b"
        );
    }

    #[test]
    fn a_github_remote_yields_its_slug_and_nothing_else_does() {
        let github = Origin::Unofficial {
            remote: Some("https://github.com/a/b".into()),
        };
        assert_eq!(github.github_slug().as_deref(), Some("a/b"));
        let deep = Origin::Unofficial {
            remote: Some("https://github.com/a/b/c".into()),
        };
        assert_eq!(deep.github_slug(), None);
        let elsewhere = Origin::Unofficial {
            remote: Some("https://codeberg.org/a/b".into()),
        };
        assert_eq!(elsewhere.github_slug(), None);
        assert_eq!(Origin::Official.github_slug(), None);
    }
}
