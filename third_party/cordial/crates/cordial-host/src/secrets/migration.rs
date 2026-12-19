use std::path::Path;

use super::file::{read_file, shred};
use super::keyring::{ask, encode_keyring, read_keyring, Ask};
use super::{attributes, Kind, CALL_TIMEOUT};

pub(super) fn adopt_file(dir: &Path, kind: Kind) -> Option<String> {
    let path = dir.join(kind.name());
    let body = read_file(&path)?;

    let write = ask(
        Ask::Write {
            attrs: attributes(dir, kind),
            label: kind.label(dir),
            body: encode_keyring(&body),
        },
        CALL_TIMEOUT,
    );
    if let Err(why) = write {
        println!(
            "  [secrets] {}: {} bytes are still in plaintext at {} ({why}); \
             it was left alone rather than half-moved",
            kind.name(),
            body.len(),
            path.display()
        );
        return Some(body);
    }
    match read_keyring(&attributes(dir, kind)) {
        Ok(Some(back)) if back == body => match shred(&path) {
            Ok(()) => {
                println!(
                    "  [secrets] {}: {} bytes moved into the secret service; \
                     the plaintext file was overwritten and removed",
                    kind.name(),
                    body.len()
                );
                Some(body)
            }
            Err(e) => {
                println!(
                    "  [secrets] {}: moved into the secret service, but {} could not be \
                     destroyed ({e}); delete it by hand",
                    kind.name(),
                    path.display()
                );
                Some(body)
            }
        },
        _ => {
            println!(
                "  [secrets] {}: the secret service did not hand back what it was given, \
                 so {} was left alone",
                kind.name(),
                path.display()
            );
            Some(body)
        }
    }
}
