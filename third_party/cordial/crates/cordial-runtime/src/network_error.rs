#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkError {
    Transport {
        url: String,
        why: String,
    },
    Status {
        url: String,
        status: u16,
        body: String,
    },
    Malformed {
        url: String,
        why: String,
    },
}

impl std::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport { url, why } => write!(f, "could not reach {url}: {why}"),
            Self::Status { url, status, body } => {
                let body = body.trim();
                if body.is_empty() {
                    write!(f, "{url} answered HTTP {status}")
                } else {
                    let line = body.lines().next().unwrap_or_default().trim();
                    match line.char_indices().nth(200) {
                        Some((cut, _)) => {
                            write!(f, "{url} answered HTTP {status}: {}…", &line[..cut])
                        }
                        None => write!(f, "{url} answered HTTP {status}: {line}"),
                    }
                }
            }
            Self::Malformed { url, why } => {
                write!(f, "{url} sent a reply Cordial could not read: {why}")
            }
        }
    }
}

impl std::error::Error for NetworkError {}
