use std::ffi::OsString;

pub const MARKER: &str = "CORDIAL_HEADLESS_CHILD";

pub const COMPOSITOR: &str = "cage";

pub fn nested_argv(argv: &[OsString]) -> Option<Vec<OsString>> {
    let wanted = argv.iter().skip(1).any(|a| a == "--headless");
    if !wanted {
        return None;
    }
    let exe = std::env::current_exe()
        .ok()
        .map(OsString::from)
        .unwrap_or_else(|| argv[0].clone());

    let mut out: Vec<OsString> = vec![COMPOSITOR.into(), "--".into(), exe];

    out.extend(argv.iter().skip(1).filter(|a| *a != "--headless").cloned());
    Some(out)
}

pub fn nested_env() -> Vec<(&'static str, Option<&'static str>)> {
    vec![
        ("WLR_BACKENDS", Some("headless")),
        ("WLR_LIBINPUT_NO_DEVICES", Some("1")),
        ("WAYLAND_DISPLAY", None),
        ("DISPLAY", None),
        (MARKER, Some("1")),
    ]
}

pub fn is_child() -> bool {
    std::env::var_os(MARKER).is_some()
}

pub fn exec_nested() -> Result<std::convert::Infallible, String> {
    use std::os::unix::process::CommandExt;

    let argv: Vec<OsString> = std::env::args_os().collect();
    let nested = nested_argv(&argv).ok_or_else(|| "--headless was not requested".to_string())?;

    if which(COMPOSITOR).is_none() {
        return Err(format!(
            "--headless needs `{COMPOSITOR}`, which is not on PATH.\n\
             It is a nested Wayland compositor; install it with your package manager, or in \
             the toolbox this project builds in. Xvfb is not a substitute -- Mesa reports no \
             DRI3 support and nothing is ever presented -- and neither is `mutter --headless`, \
             which dies as soon as the engine starts presenting."
        ));
    }

    let mut cmd = std::process::Command::new(&nested[0]);
    cmd.args(&nested[1..]);
    for (k, v) in nested_env() {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }

    eprintln!(
        "[headless] running under `{COMPOSITOR}` with WLR_BACKENDS=headless; no window will \
         appear on this session."
    );
    if std::env::var_os("CORDIAL_DEV_CONTROL").is_none() {
        eprintln!(
            "[headless] note: CORDIAL_DEV_CONTROL is not set, so there is no devctl socket and \
             nothing can see or drive this client -- headless, it has no window either. Set \
             CORDIAL_DEV_CONTROL=1 to attach the MCP."
        );
    }
    Err(format!("could not exec `{COMPOSITOR}`: {}", cmd.exec()))
}

fn which(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(name))
            .find(|p| std::fs::metadata(p).map(|m| m.is_file()).unwrap_or(false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(parts: &[&str]) -> Vec<OsString> {
        parts.iter().map(OsString::from).collect()
    }

    #[test]
    fn without_the_flag_nothing_is_rewritten() {
        assert!(nested_argv(&argv(&["cordial-run", "--run", "30"])).is_none());
    }

    #[test]
    fn the_flag_is_removed_and_every_other_argument_survives_in_order() {
        let out = nested_argv(&argv(&[
            "cordial-run",
            "--headless",
            "--data-dir",
            "agent-data",
            "--run",
            "30",
            "--game-activity",
        ]))
        .expect("the flag was present");
        let tail: Vec<_> = out
            .iter()
            .skip(3)
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            tail,
            ["--data-dir", "agent-data", "--run", "30", "--game-activity"]
        );
        assert_eq!(out[0], OsString::from(COMPOSITOR));
        assert_eq!(out[1], OsString::from("--"));
    }

    #[test]
    fn the_flag_is_not_matched_inside_a_value() {
        let out = nested_argv(&argv(&[
            "cordial-run",
            "--headless",
            "--data-dir",
            "not--headless",
        ]))
        .expect("the flag was present");
        let tail: Vec<_> = out
            .iter()
            .skip(3)
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert_eq!(tail, ["--data-dir", "not--headless"]);
    }

    #[test]
    fn the_real_display_is_cleared_rather_than_inherited() {
        let env = nested_env();
        assert_eq!(
            env.iter().find(|(k, _)| *k == "WAYLAND_DISPLAY").unwrap().1,
            None
        );
        assert_eq!(env.iter().find(|(k, _)| *k == "DISPLAY").unwrap().1, None);
        assert_eq!(
            env.iter().find(|(k, _)| *k == "WLR_BACKENDS").unwrap().1,
            Some("headless")
        );
    }

    #[test]
    fn the_child_is_marked_so_the_re_exec_happens_once() {
        assert_eq!(
            nested_env().iter().find(|(k, _)| *k == MARKER).unwrap().1,
            Some("1")
        );
    }
}
