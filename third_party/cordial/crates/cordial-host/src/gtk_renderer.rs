use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::vulkan_probe::{self, Device, Failure, Kind};

pub const ENV: &str = "GSK_RENDERER";

pub const PROBE_LIMIT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    KeepUsers(String),

    KeepHealthy,

    KeepUnknown(String),

    Cairo(String),
}

impl Decision {
    pub fn is_cairo(&self) -> bool {
        matches!(self, Decision::Cairo(_))
    }
}

pub fn decide(user: Option<&str>, probed: &Result<Vec<Device>, Failure>) -> Decision {
    if let Some(v) = user.map(str::trim).filter(|v| !v.is_empty()) {
        return Decision::KeepUsers(v.to_string());
    }
    match probed {
        Ok(devices) if devices.iter().any(|d| d.kind != Kind::Cpu) => Decision::KeepHealthy,
        Ok(devices) => {
            let names = devices
                .iter()
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Decision::Cairo(format!(
                "the only Vulkan device is a CPU renderer ({names})"
            ))
        }
        Err(Failure::NoLoader) => Decision::Cairo("there is no Vulkan loader".into()),
        Err(Failure::Instance(code)) => Decision::Cairo(format!(
            "Vulkan could not start (vkCreateInstance returned {code})"
        )),
        Err(Failure::NoDevices) => Decision::Cairo("Vulkan lists no GPU".into()),
        Err(Failure::TimedOut) => Decision::KeepUnknown("the Vulkan probe did not finish".into()),
        Err(Failure::Crashed(why)) => {
            Decision::KeepUnknown(format!("the Vulkan probe failed ({why})"))
        }
    }
}

static PENDING: Mutex<Option<JoinHandle<Result<Vec<Device>, Failure>>>> = Mutex::new(None);

pub fn begin() {
    if user_choice().is_some() {
        return;
    }
    let mut slot = PENDING.lock().unwrap_or_else(|p| p.into_inner());
    if slot.is_some() {
        return;
    }
    *slot = Some(std::thread::spawn(|| vulkan_probe::probe(PROBE_LIMIT)));
}

fn user_choice() -> Option<String> {
    std::env::var(ENV).ok().filter(|v| !v.trim().is_empty())
}

pub fn settle() -> Option<Decision> {
    let handle = PENDING.lock().unwrap_or_else(|p| p.into_inner()).take()?;
    let asked = std::time::Instant::now();
    let probed = handle
        .join()
        .unwrap_or_else(|_| Err(Failure::Crashed("the probe thread panicked".into())));

    let waited = asked.elapsed().as_millis();
    let user = user_choice();
    let decision = decide(user.as_deref(), &probed);
    match &decision {
        Decision::Cairo(why) => match unsafe { gtk4::glib::setenv(ENV, "cairo", true) } {
            Ok(()) => println!(
                "[gtk] renderer: cairo, because {why} (probe wait {waited} ms); GTK's GL \
                     renderer stops presenting beside the engine's GLES, and a focused text box \
                     would have no editor. Set {ENV} yourself to choose another."
            ),
            Err(e) => eprintln!("[gtk] could not set {ENV}=cairo: {e}"),
        },
        Decision::KeepUnknown(why) => println!(
            "[gtk] renderer: left to GTK, because {why} (probe wait {waited} ms); if a focused \
             text box shows no editor, try {ENV}=cairo"
        ),
        Decision::KeepHealthy => println!(
            "[gtk] renderer: left to GTK, a hardware Vulkan device exists (probe wait {waited} ms)"
        ),

        Decision::KeepUsers(v) => println!("[gtk] renderer: {ENV}={v}, set by the user"),
    }
    Some(decision)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(kind: Kind, name: &str) -> Device {
        Device {
            vendor_id: 0x1002,
            device_id: 1,
            kind,
            name: name.into(),
            driver_name: None,
            driver_info: None,
            driver_version: 0,
            api_version: 0,
        }
    }

    #[test]
    fn a_hardware_device_leaves_gtk_alone() {
        for kind in [Kind::Integrated, Kind::Discrete, Kind::Virtual, Kind::Other] {
            let probed = Ok(vec![device(kind, "gpu")]);
            assert_eq!(decide(None, &probed), Decision::KeepHealthy, "{kind:?}");
        }
    }

    #[test]
    fn a_cpu_renderer_beside_a_real_gpu_is_still_healthy() {
        let probed = Ok(vec![
            device(Kind::Cpu, "llvmpipe"),
            device(Kind::Discrete, "RTX"),
        ]);
        assert_eq!(decide(None, &probed), Decision::KeepHealthy);
    }

    #[test]
    fn only_a_cpu_renderer_is_cairo() {
        let probed = Ok(vec![device(Kind::Cpu, "llvmpipe (LLVM 19.1.7, 256 bits)")]);
        match decide(None, &probed) {
            Decision::Cairo(why) => assert!(why.contains("llvmpipe"), "{why}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn no_loader_no_driver_and_no_devices_are_each_cairo() {
        for failure in [Failure::NoLoader, Failure::Instance(-9), Failure::NoDevices] {
            let d = decide(None, &Err(failure.clone()));
            assert!(d.is_cairo(), "{failure:?} -> {d:?}");
        }
    }

    #[test]
    fn a_probe_that_did_not_answer_changes_nothing() {
        for failure in [Failure::TimedOut, Failure::Crashed("signal 11".into())] {
            let d = decide(None, &Err(failure.clone()));
            assert!(
                matches!(d, Decision::KeepUnknown(_)),
                "{failure:?} -> {d:?}"
            );
        }
    }

    #[test]
    fn the_users_own_renderer_beats_every_probe_outcome() {
        let outcomes: Vec<Result<Vec<Device>, Failure>> = vec![
            Ok(vec![device(Kind::Discrete, "gpu")]),
            Ok(vec![device(Kind::Cpu, "llvmpipe")]),
            Err(Failure::NoLoader),
            Err(Failure::Instance(-9)),
            Err(Failure::TimedOut),
        ];
        for probed in &outcomes {
            assert_eq!(
                decide(Some("ngl"), probed),
                Decision::KeepUsers("ngl".into()),
                "{probed:?}"
            );
        }
    }

    #[test]
    fn an_empty_variable_is_not_an_opinion() {
        let probed = Err(Failure::NoLoader);
        assert!(decide(Some(""), &probed).is_cairo());
        assert!(decide(Some("  "), &probed).is_cairo());
    }
}
