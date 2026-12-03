//! CPU and memory of this server, of the Reverb process beside it and of the host, sampled once a
//! second by the fleet tick so every stream shares one reading.

use std::ffi::OsStr;
use std::sync::Mutex;

use laravel::container::singleton;
use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const MB: f64 = 1024.0 * 1024.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessLoad {
    /// Percent of one core, like `top` reports it.
    pub cpu: f32,
    pub memory_mb: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLoad {
    pub app: ProcessLoad,
    /// `None` while no `reverb:start` process is running on this host.
    pub reverb: Option<ProcessLoad>,
    pub host_cpu: f32,
    pub host_memory_used_mb: f64,
    pub host_memory_total_mb: f64,
    pub cores: usize,
}

pub struct Telemetry {
    probe: Mutex<Probe>,
}

struct Probe {
    system: System,
    app: Option<Pid>,
    reverb: Option<Pid>,
    latest: SystemLoad,
}

#[singleton]
async fn telemetry() -> laravel::Result<Telemetry> {
    Ok(Telemetry {
        probe: Mutex::new(Probe {
            system: System::new()?,
            app: sysinfo::get_current_pid().ok(),
            reverb: None,
            latest: SystemLoad::default(),
        }),
    })
}

impl Telemetry {
    /// Takes a new reading. CPU usage is measured since the previous call, so call it on a steady
    /// interval and read [`Telemetry::latest`] everywhere else.
    pub fn sample(&self) -> SystemLoad {
        let Ok(mut probe) = self.probe.lock() else {
            return SystemLoad::default();
        };
        probe.refresh();
        probe.latest
    }

    pub fn latest(&self) -> SystemLoad {
        self.probe.lock().map(|probe| probe.latest).unwrap_or_default()
    }
}

impl Probe {
    fn refresh(&mut self) {
        let kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_cmd(UpdateKind::OnlyIfNotSet);

        // Once Reverb is found, only these two processes need refreshing; until then scan them all.
        let known: Vec<Pid> = self.app.into_iter().chain(self.reverb).collect();
        let targets = if self.reverb.is_some() {
            ProcessesToUpdate::Some(&known)
        } else {
            ProcessesToUpdate::All
        };
        self.system.refresh_processes_specifics(targets, true, kind);
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();

        if self.reverb.is_none_or(|pid| self.system.process(pid).is_none()) {
            self.reverb = self.find_reverb();
        }

        let load = |pid: Option<Pid>| {
            let process = self.system.process(pid?)?;
            Some(ProcessLoad {
                cpu: process.cpu_usage(),
                memory_mb: process.memory() as f64 / MB,
            })
        };

        self.latest = SystemLoad {
            app: load(self.app).unwrap_or_default(),
            reverb: load(self.reverb),
            host_cpu: self.system.global_cpu_usage(),
            host_memory_used_mb: self.system.used_memory() as f64 / MB,
            host_memory_total_mb: self.system.total_memory() as f64 / MB,
            cores: self.system.cpus().len(),
        };
    }

    /// The app binary started with `reverb:start`, skipping the `cargo run` wrapper around it.
    fn find_reverb(&self) -> Option<Pid> {
        self.system
            .processes()
            .iter()
            .filter(|(pid, _)| Some(**pid) != self.app)
            .find(|(_, process)| {
                process.name() != OsStr::new("cargo")
                    && process.cmd().iter().any(|arg| arg == OsStr::new("reverb:start"))
            })
            .map(|(pid, _)| *pid)
    }
}
