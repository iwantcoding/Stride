use crate::network_error::NetworkError;
use http::Uri;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Allowed {
    pub hosts: Vec<String>,
}

impl Allowed {
    pub fn exactly(host: impl Into<String>) -> Self {
        Allowed {
            hosts: vec![host.into()],
        }
    }
}

const MAX_REDIRECTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejected {
    Unparseable { url: String },
    NotHttps { url: String, scheme: String },
    HostNotAllowed { url: String, host: String },
    UnexpectedPort { url: String, port: u16 },
    CarriesCredentials { url: String },
    TooManyRedirects { url: String },
    RelativeRedirect { url: String, target: String },
}

impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Rejected::Unparseable { url } => {
                write!(f, "the request target is not a URL: {url}")
            }
            Rejected::NotHttps { url, scheme } => {
                write!(f, "the request used {scheme}; only https is allowed: {url}")
            }
            Rejected::HostNotAllowed { url, host } => write!(
                f,
                "the request tried to reach disallowed host {host}: {url}"
            ),
            Rejected::UnexpectedPort { url, port } => {
                write!(f, "the request used port {port} rather than 443: {url}")
            }
            Rejected::CarriesCredentials { url } => {
                write!(f, "the request URL carries credentials: {url}")
            }
            Rejected::TooManyRedirects { url } => write!(
                f,
                "fetching {url} redirected more than {MAX_REDIRECTS} times without arriving \
                 anywhere"
            ),
            Rejected::RelativeRedirect { url, target } => write!(
                f,
                "fetching {url} was redirected to {target}, which Cordial cannot resolve safely \
                 and will not guess at"
            ),
        }
    }
}

impl From<Rejected> for NetworkError {
    fn from(r: Rejected) -> Self {
        NetworkError::Malformed {
            url: r.url().to_string(),
            why: r.to_string(),
        }
    }
}

impl Rejected {
    fn url(&self) -> &str {
        match self {
            Rejected::Unparseable { url }
            | Rejected::NotHttps { url, .. }
            | Rejected::HostNotAllowed { url, .. }
            | Rejected::UnexpectedPort { url, .. }
            | Rejected::CarriesCredentials { url }
            | Rejected::TooManyRedirects { url }
            | Rejected::RelativeRedirect { url, .. } => url,
        }
    }
}

fn host_matches(candidate: &str, allowed: &str) -> bool {
    let c = candidate.trim_end_matches('.').to_ascii_lowercase();
    let a = allowed.to_ascii_lowercase();
    c == a
}

pub fn check(url: &str, allowed: &Allowed) -> Result<String, Rejected> {
    let uri: Uri = url.parse().map_err(|_| Rejected::Unparseable {
        url: url.to_string(),
    })?;

    let scheme = uri.scheme_str().unwrap_or("").to_ascii_lowercase();
    if scheme != "https" {
        return Err(Rejected::NotHttps {
            url: url.to_string(),
            scheme: if scheme.is_empty() {
                "relative".into()
            } else {
                scheme
            },
        });
    }

    let authority = uri.authority().ok_or_else(|| Rejected::Unparseable {
        url: url.to_string(),
    })?;
    if authority.as_str().contains('@') {
        return Err(Rejected::CarriesCredentials {
            url: url.to_string(),
        });
    }

    if let Some(port) = uri.port_u16() {
        if port != 443 {
            return Err(Rejected::UnexpectedPort {
                url: url.to_string(),
                port,
            });
        }
    }

    let host = uri.host().ok_or_else(|| Rejected::Unparseable {
        url: url.to_string(),
    })?;
    if !allowed.hosts.iter().any(|a| host_matches(host, a)) {
        return Err(Rejected::HostNotAllowed {
            url: url.to_string(),
            host: host.to_string(),
        });
    }

    Ok(host.to_ascii_lowercase())
}

pub fn host_of(url: &str) -> Result<String, NetworkError> {
    url.parse::<Uri>()
        .ok()
        .and_then(|u| u.host().map(|h| h.to_ascii_lowercase()))
        .ok_or_else(|| NetworkError::Malformed {
            url: url.to_string(),
            why: "this is not a URL with a host in it".into(),
        })
}

pub fn agent(connect: Duration, transfer: Duration) -> ureq::Agent {
    let config = ureq::config::Config::builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .https_only(true)
        .user_agent(crate::roblox_http::USER_AGENT)
        .timeout_connect(Some(connect))
        .timeout_global(Some(transfer))
        .build();
    ureq::Agent::new_with_config(config)
}

pub fn walk(
    agent: &ureq::Agent,
    url: &str,
    allowed: &Allowed,
    headers: &[(&str, &str)],
) -> Result<(String, ureq::http::Response<ureq::Body>), NetworkError> {
    let mut current = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        check(&current, allowed)?;

        let mut request = agent.get(&current);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = request.call().map_err(|e| NetworkError::Transport {
            url: current.clone(),
            why: e.to_string(),
        })?;

        let status = response.status().as_u16();
        if !matches!(status, 301 | 302 | 303 | 307 | 308) {
            return Ok((current, response));
        }

        let target = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| NetworkError::Malformed {
                url: current.clone(),
                why: format!("the host answered {status} with no location to redirect to"),
            })?
            .to_string();

        current = resolve_redirect(&current, target)?;
    }
    Err(Rejected::TooManyRedirects {
        url: url.to_string(),
    }
    .into())
}

fn resolve_redirect(current: &str, target: String) -> Result<String, Rejected> {
    if target.starts_with("https://") {
        Ok(target)
    } else if let Some(rest) = target.strip_prefix('/') {
        let base: Uri = current.parse().map_err(|_| Rejected::Unparseable {
            url: current.to_string(),
        })?;
        Ok(format!(
            "https://{}/{rest}",
            base.authority().map(|a| a.as_str()).unwrap_or_default()
        ))
    } else if let Some((scheme, _)) = target.split_once("://") {
        Err(Rejected::NotHttps {
            url: current.to_string(),
            scheme: scheme.to_ascii_lowercase(),
        })
    } else {
        Err(Rejected::RelativeRedirect {
            url: current.to_string(),
            target,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_https_host_is_allowed() {
        let allowed = Allowed::exactly("settings.example");
        assert!(check("https://settings.example/x", &allowed).is_ok());
        assert!(check("https://cdn.settings.example/x", &allowed).is_err());
        assert!(check("https://settings.example.evil.test/x", &allowed).is_err());
        assert!(matches!(
            check("https://settings.example@evil.test/x", &allowed),
            Err(Rejected::CarriesCredentials { .. })
        ));
        assert!(matches!(
            check("http://settings.example/x", &allowed),
            Err(Rejected::NotHttps { .. })
        ));
        assert!(matches!(
            check("https://settings.example:8443/x", &allowed),
            Err(Rejected::UnexpectedPort { port: 8443, .. })
        ));
    }

    #[test]
    fn host_of_reads_the_host_out_of_a_url() {
        assert_eq!(
            host_of("https://settings.example/x").unwrap(),
            "settings.example"
        );
        assert_eq!(
            host_of("https://SETTINGS.EXAMPLE/x").unwrap(),
            "settings.example"
        );
        assert!(host_of("not a url").is_err());
    }

    #[test]
    fn redirects_are_resolved_without_changing_the_allowed_origin() {
        assert_eq!(
            resolve_redirect(
                "https://settings.example/start",
                "https://settings.example/next".into()
            )
            .unwrap(),
            "https://settings.example/next"
        );
        assert_eq!(
            resolve_redirect("https://settings.example/a/b", "/c/d".into()).unwrap(),
            "https://settings.example/c/d"
        );
        let e = resolve_redirect(
            "https://settings.example/start",
            "http://evil.example/path".into(),
        )
        .unwrap_err();
        assert!(matches!(e, Rejected::NotHttps { ref scheme, .. } if scheme == "http"));
        assert!(matches!(
            resolve_redirect("https://settings.example/start", "relative/path".into()),
            Err(Rejected::RelativeRedirect { .. })
        ));
    }
}
