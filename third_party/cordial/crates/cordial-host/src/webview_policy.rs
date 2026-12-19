const ROBLOX_ROOT: &str = "roblox.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UriPolicy {
    pub allowed: bool,

    pub privileged_bridge_allowed: bool,

    pub scheme: String,

    pub host: String,
}

impl UriPolicy {
    fn refused() -> Self {
        UriPolicy {
            allowed: false,
            privileged_bridge_allowed: false,
            scheme: "invalid".into(),
            host: "none".into(),
        }
    }
}

fn is_roblox_host(host: &str) -> bool {
    let Some(rest) = host
        .len()
        .checked_sub(ROBLOX_ROOT.len())
        .map(|i| (i, &host[i..]))
    else {
        return false;
    };
    let (prefix_len, suffix) = rest;
    if !suffix.eq_ignore_ascii_case(ROBLOX_ROOT) {
        return false;
    }
    prefix_len == 0 || host.as_bytes()[prefix_len - 1] == b'.'
}

pub fn evaluate(uri: &str) -> UriPolicy {
    let inert_about = ["about:blank", "about:srcdoc"].iter().any(|base| {
        uri.strip_prefix(base)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['#', '?']))
    });
    if inert_about {
        return UriPolicy {
            allowed: true,
            privileged_bridge_allowed: false,
            scheme: "about".into(),
            host: "none".into(),
        };
    }

    let Ok(parsed) = gtk4::glib::Uri::parse(uri, gtk4::glib::UriFlags::NONE) else {
        return UriPolicy::refused();
    };

    let scheme = parsed.scheme().to_string();
    let host = parsed.host().map(|h| h.to_string()).unwrap_or_default();
    let port = parsed.port();

    let allowed = scheme.eq_ignore_ascii_case("https")
        && !host.is_empty()
        && parsed.userinfo().is_none()
        && (port == -1 || port == 443);

    UriPolicy {
        privileged_bridge_allowed: allowed && is_roblox_host(&host),
        allowed,
        scheme: if scheme.is_empty() {
            "invalid".into()
        } else {
            scheme
        },
        host: if host.is_empty() { "none".into() } else { host },
    }
}

pub const MAX_BRIDGE_COMMAND_BYTES: usize = 64 * 1024;

pub fn bridge_message_acceptable(policy: &UriPolicy, len: usize) -> Result<(), &'static str> {
    if !policy.privileged_bridge_allowed {
        return Err("the page's origin may not use the bridge");
    }
    if len > MAX_BRIDGE_COMMAND_BYTES {
        return Err("the command is larger than the bridge accepts");
    }
    Ok(())
}

pub fn loggable_path(uri: &str) -> String {
    let Ok(parsed) = gtk4::glib::Uri::parse(uri, gtk4::glib::UriFlags::NONE) else {
        return "(unparseable)".into();
    };
    let path = parsed.path().to_string();
    if path.is_empty() {
        return "/".into();
    }
    let word = |segment: &str| {
        segment.len() <= 32
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'_')
    };
    let mut shown: Vec<&str> = Vec::new();
    for (index, segment) in path.split('/').enumerate() {
        if index >= 9 {
            shown.push("...");
            break;
        }
        shown.push(if segment.is_empty() || word(segment) {
            segment
        } else {
            "<id>"
        });
    }
    shown.join("/")
}

pub fn describe_command(command: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(command).ok()?;
    let object = value.as_object()?;
    let name = |v: Option<&serde_json::Value>| {
        v?.as_str()
            .filter(|s| !s.is_empty() && s.len() <= 64)
            .filter(|s| {
                s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            })
            .map(str::to_string)
    };
    let module = name(object.get("moduleID"))?;
    let function = name(object.get("functionName"))?;
    let feature = object
        .get("params")
        .and_then(|p| p.get("params"))
        .and_then(|p| name(p.get("feature")));
    Some(match feature {
        Some(feature) => format!("{module}.{function}({feature})"),
        None => format!("{module}.{function}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logged_path_keeps_words_and_drops_query_and_identifiers() {
        assert_eq!(
            loggable_path(
                "https://www.roblox.com/captcha/app/login?credentialsValue=somebody&x=1#frag"
            ),
            "/captcha/app/login"
        );
        assert_eq!(
            loggable_path("https://www.roblox.com/users/123456/profile"),
            "/users/<id>/profile"
        );
        assert_eq!(
            loggable_path("https://www.roblox.com/challenge/0f8fad5b-d9cb-469f-a165-70867728950e"),
            "/challenge/<id>"
        );
        assert_eq!(loggable_path("https://www.roblox.com"), "/");
        assert_eq!(loggable_path("not a uri"), "(unparseable)");
    }

    #[test]
    fn a_command_is_named_without_its_parameters() {
        let navigate = r#"{"moduleID":"Navigation","functionName":"navigateToFeature","params":{"params":{"feature":"CaptchaSuccess","secret":"x"}},"callbackID":"c1"}"#;
        assert_eq!(
            describe_command(navigate).as_deref(),
            Some("Navigation.navigateToFeature(CaptchaSuccess)")
        );
        let plain = r#"{"moduleID":"Game","functionName":"launchGame","params":{"placeId":1}}"#;
        assert_eq!(describe_command(plain).as_deref(), Some("Game.launchGame"));
        for not_a_command in [
            "not json",
            r#"{"placeId":1}"#,
            r#"{"moduleID":"a b","functionName":"f"}"#,
            r#"{"moduleID":"M","functionName":"f/g"}"#,
        ] {
            assert_eq!(describe_command(not_a_command), None, "{not_a_command}");
        }

        let odd = r#"{"moduleID":"Navigation","functionName":"navigateToFeature","params":{"params":{"feature":"a b"}}}"#;
        assert_eq!(
            describe_command(odd).as_deref(),
            Some("Navigation.navigateToFeature")
        );
    }

    #[test]
    fn a_roblox_page_may_load_and_may_use_the_bridge() {
        let p = evaluate("https://www.roblox.com/my/account");
        assert!(p.allowed);
        assert!(p.privileged_bridge_allowed);
        assert_eq!(p.host, "www.roblox.com");
    }

    #[test]
    fn the_bare_root_counts_as_roblox() {
        assert!(evaluate("https://roblox.com/").privileged_bridge_allowed);
    }

    #[test]
    fn a_lookalike_domain_may_load_but_never_gets_the_bridge() {
        for host in ["https://notroblox.com/", "https://myroblox.com/"] {
            let p = evaluate(host);
            assert!(p.allowed, "{host} should still render");
            assert!(
                !p.privileged_bridge_allowed,
                "{host} must not get the bridge"
            );
        }
    }

    #[test]
    fn a_userinfo_component_is_refused_outright() {
        let p = evaluate("https://www.roblox.com@evil.example/pay");
        assert!(!p.allowed);
        assert!(!p.privileged_bridge_allowed);
    }

    #[test]
    fn plaintext_http_is_refused_even_for_roblox() {
        let p = evaluate("http://www.roblox.com/");
        assert!(!p.allowed);
        assert!(!p.privileged_bridge_allowed);
    }

    #[test]
    fn a_non_default_port_is_refused() {
        assert!(!evaluate("https://www.roblox.com:8443/").allowed);

        assert!(evaluate("https://www.roblox.com:443/").allowed);
    }

    #[test]
    fn the_scheme_and_host_comparisons_ignore_case() {
        let p = evaluate("HTTPS://WWW.ROBLOX.COM/");
        assert!(p.allowed);
        assert!(p.privileged_bridge_allowed);
    }

    #[test]
    fn about_blank_loads_but_is_not_privileged() {
        let p = evaluate("about:blank");
        assert!(p.allowed);
        assert!(!p.privileged_bridge_allowed);
    }

    #[test]
    fn an_iframe_srcdoc_document_loads_but_is_not_privileged() {
        let p = evaluate("about:srcdoc");
        assert!(p.allowed);
        assert!(!p.privileged_bridge_allowed);
    }

    #[test]
    fn the_inert_about_documents_may_carry_a_query_or_fragment() {
        for uri in [
            "about:blank#x",
            "about:blank?x",
            "about:srcdoc#frame-1",
            "about:srcdoc?",
        ] {
            let p = evaluate(uri);
            assert!(p.allowed, "{uri}");
            assert!(!p.privileged_bridge_allowed, "{uri}");
        }
    }

    #[test]
    fn every_other_about_address_is_still_refused() {
        for uri in [
            "about:",
            "about:config",
            "about:blankx",
            "about:srcdocx",
            "about:srcdoc/../config",
            "about:blank/x",
            "about://blank",
            " about:blank",
        ] {
            assert!(!evaluate(uri).allowed, "{uri:?} was allowed");
        }
    }

    #[test]
    fn nonsense_is_refused_and_says_so_in_the_log_fields() {
        let p = evaluate("not a uri at all");
        assert!(!p.allowed);
        assert_eq!(p.scheme, "invalid");
        assert_eq!(p.host, "none");
    }

    #[test]
    fn other_schemes_do_not_sneak_through() {
        for uri in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,<b>x",
        ] {
            assert!(!evaluate(uri).allowed, "{uri}");
        }
    }

    #[test]
    fn an_oversized_command_is_refused_separately_from_a_bad_origin() {
        let good = evaluate("https://www.roblox.com/");
        assert!(bridge_message_acceptable(&good, 32).is_ok());
        assert_eq!(
            bridge_message_acceptable(&good, MAX_BRIDGE_COMMAND_BYTES + 1),
            Err("the command is larger than the bridge accepts")
        );
        let bad = evaluate("https://notroblox.com/");
        assert_eq!(
            bridge_message_acceptable(&bad, 32),
            Err("the page's origin may not use the bridge")
        );
    }
}
