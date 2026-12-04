//! Android devices over Wireless debugging (perox-adb): pairing with a device's code,
//! and Run installing and starting an app on it with no installer screens, on the
//! device PeroxIDE runs on or another one on the same network. Android's installer
//! stays the default (Settings: `android.install_with`).

use crate::commands::AppState;
use crate::settings::InstallWith;
use eframe::egui;
use perox_core::{Access, CommandBus, CommandError, CommandSpec, Invocation};
use serde_json::{Value, json};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

/// A device advertising Wireless debugging (Nsd.java): its connect port, or its pairing
/// port while its "Pair device with pairing code" dialog is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Service {
    pub pairing: bool,
    /// `adb-<serial>-<id>`: the device's id, the same each time.
    pub name: String,
    pub addr: SocketAddr,
    pub this_device: bool,
}

#[derive(Debug, Default)]
pub struct Devices {
    pub show: bool,
    /// The pairing code being typed.
    pub code: String,
    pub status: String,
    /// Pairing in progress (on a thread): its answer.
    work: Option<Receiver<Result<String, String>>>,
}

impl Devices {
    pub fn busy(&self) -> bool {
        self.work.is_some()
    }
}

/// What's been found on the network (nothing off Android yet).
pub fn found() -> Vec<Service> {
    #[cfg(target_os = "android")]
    {
        let _ = crate::android::nsd_start();
        let mut v: Vec<Service> = crate::android::nsd_list()
            .iter()
            .filter_map(|l| parse(l))
            .collect();
        v.sort_by(|a, b| (!a.this_device, &a.name).cmp(&(!b.this_device, &b.name)));
        v
    }
    #[cfg(not(target_os = "android"))]
    Vec::new()
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn parse(line: &str) -> Option<Service> {
    let mut f = line.split('|');
    let kind = f.next()?;
    let name = f.next()?.to_owned();
    let host: IpAddr = f.next()?.split('%').next()?.parse().ok()?;
    let port: u16 = f.next()?.parse().ok()?;
    Some(Service {
        pairing: kind == "pairing",
        name,
        addr: SocketAddr::new(host, port),
        this_device: f.next() == Some("self"),
    })
}

/// PeroxIDE's adb key, beside its settings (made on first use).
fn key() -> Result<perox_adb::Key, String> {
    let home = std::env::var_os("HOME").ok_or("no HOME")?;
    let path = PathBuf::from(home).join(".config/peroxide/adbkey");
    perox_adb::Key::load_or_create(&path).map_err(|e| e.to_string())
}

/// Pairs with the device whose pairing port is `addr` (or the one device showing its
/// pairing dialog). Blocks for a second or two.
pub fn pair(code: &str, addr: Option<SocketAddr>) -> Result<String, String> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err("The pairing code is the six digits the device shows.".into());
    }
    let addr = match addr {
        Some(a) => a,
        None => {
            let pairing: Vec<Service> = found().into_iter().filter(|s| s.pairing).collect();
            match pairing.as_slice() {
                [one] => one.addr,
                [] => {
                    return Err(
                        "No device waiting to pair has been found. On it: Settings › Developer \
                                options › Wireless debugging › Pair device with pairing code. \
                                Finding it can take 20 seconds; or give the address it shows."
                            .into(),
                    );
                }
                _ => {
                    return Err(
                        "More than one device is waiting to pair: give the address it shows."
                            .into(),
                    );
                }
            }
        }
    };
    let id = perox_adb::pair(addr, code, &key()?).map_err(|e| e.to_string())?;
    Ok(if id.is_empty() { addr.to_string() } else { id })
}

/// The connect port of `device` (`None`: this one), from what's been found.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn target(device: Option<&str>) -> Result<Service, String> {
    let all = found();
    let hit = all.iter().find(|s| {
        !s.pairing
            && match device {
                Some(name) => s.name == name,
                None => s.this_device,
            }
    });
    hit.cloned().ok_or_else(|| match device {
        Some(name) => format!("{name} isn't on the network now: is its Wireless debugging on?"),
        None => "Wireless debugging is off on this device (Settings › Developer options › Wireless debugging)."
            .into(),
    })
}

/// Installs `apk` on `device` (`None`: this one) and starts it. Returns what to log.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn install_and_start(
    apk: &std::path::Path,
    package: &str,
    device: Option<&str>,
) -> Result<String, String> {
    let t = target(device)?;
    let mut d = perox_adb::Device::connect(t.addr, &key()?).map_err(|e| e.to_string())?;
    let answer = d.install(apk).map_err(|e| e.to_string())?;
    let started = d
        .shell(&format!(
            "monkey -p {package} -c android.intent.category.LAUNCHER 1"
        ))
        .map_err(|e| e.to_string())?;
    if started.contains("No activities found") || started.contains("aborted") {
        return Err(format!(
            "installed, but it didn't start: {}",
            started.trim()
        ));
    }
    Ok(format!(
        "{answer} on {}; started",
        if t.this_device {
            "this device".to_owned()
        } else {
            t.name.clone()
        }
    ))
}

/// After a pairing: Run installs over adb from now on (pairing is only for that, and
/// it's the route without the installer's screens and Play Protect's prompts). The
/// installer stays a choice in the window.
fn paired(s: &mut AppState) {
    if s.settings.android.install_with != InstallWith::Adb {
        s.settings.android.install_with = InstallWith::Adb;
        s.settings.save();
    }
}

/// The Android Devices window (Tools menu).
pub fn window(ctx: &egui::Context, s: &mut AppState) {
    if let Some(rx) = &s.devices.work
        && let Ok(r) = rx.try_recv()
    {
        s.devices.status = match r {
            Ok(id) => {
                s.devices.code.clear();
                paired(s);
                format!("Paired with {id}. Run now installs over Wireless debugging.")
            }
            Err(e) => e,
        };
        s.devices.work = None;
    }
    if !s.devices.show {
        return;
    }
    let mut open = true;
    let found = found();
    let mut changed = false;
    egui::Window::new("Android Devices")
        .open(&mut open)
        .default_width(520.0)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.label("Run installs an app with:");
            let a = &mut s.settings.android;
            changed |= ui
                .radio_value(
                    &mut a.install_with,
                    InstallWith::Installer,
                    "Android's installer (Install, then Open)",
                )
                .changed();
            changed |= ui
                .radio_value(
                    &mut a.install_with,
                    InstallWith::Adb,
                    "Wireless debugging: no screens in between (pair once)",
                )
                .changed();
            ui.separator();
            ui.strong("Run on");
            let connect: Vec<&Service> = found.iter().filter(|x| !x.pairing).collect();
            changed |= ui.radio_value(&mut a.device, None, "This device").changed();
            for x in &connect {
                if !x.this_device {
                    changed |= ui
                        .radio_value(
                            &mut a.device,
                            Some(x.name.clone()),
                            format!("{} ({})", x.name, x.addr.ip()),
                        )
                        .changed();
                }
            }
            if !connect.iter().any(|x| x.this_device) {
                ui.weak("Wireless debugging is off on this device.");
            }
            ui.separator();
            ui.strong("Pair");
            let pairing: Vec<&Service> = found.iter().filter(|x| x.pairing).collect();
            if pairing.is_empty() {
                ui.label(
                    "On the device: Settings › Developer options › Wireless debugging › \
                     Pair device with pairing code. It shows up here while that's open.",
                );
            } else {
                for x in &pairing {
                    ui.label(format!(
                        "{} is waiting to pair{}",
                        x.name,
                        if x.this_device { " (this device)" } else { "" }
                    ));
                }
                ui.horizontal(|ui| {
                    ui.label("Code");
                    ui.add(egui::TextEdit::singleline(&mut s.devices.code).desired_width(90.0));
                    let ready = pairing.len() == 1 && !s.devices.busy();
                    if ui.add_enabled(ready, egui::Button::new("Pair")).clicked() {
                        let code = s.devices.code.clone();
                        let addr = pairing[0].addr;
                        let (tx, rx) = std::sync::mpsc::channel();
                        let ctx = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(pair(&code, Some(addr)));
                            ctx.request_repaint();
                        });
                        s.devices.work = Some(rx);
                        s.devices.status = "Pairing…".into();
                    }
                });
            }
            #[cfg(target_os = "android")]
            if ui.button("Open Developer Options").clicked()
                && let Err(e) = crate::android::open_developer_options()
            {
                s.devices.status = e;
            }
            if !s.devices.status.is_empty() {
                ui.separator();
                ui.label(&s.devices.status);
            }
        });
    if changed {
        s.settings.save();
    }
    s.devices.show = open && !ctx.input(|i| i.key_pressed(egui::Key::Escape));
    // Devices come and go: look again while the window is open.
    ctx.request_repaint_after(std::time::Duration::from_secs(1));
}

fn err(e: impl std::fmt::Display) -> CommandError {
    CommandError::Failed(e.to_string())
}

fn service_json(x: &Service) -> Value {
    json!({
        "kind": if x.pairing { "pairing" } else { "connect" },
        "name": x.name,
        "address": x.addr.to_string(),
        "this_device": x.this_device,
    })
}

pub fn register(bus: &mut CommandBus<AppState>) {
    type Handler = fn(&mut AppState, &Invocation) -> Result<Value, CommandError>;
    let commands: Vec<(CommandSpec, Handler)> = vec![
        (
            CommandSpec::new("android.devices_window", "Android Devices…", Access::Read)
                .description("Shows the Android Devices window: how Run installs apps (Android's installer or Wireless debugging), which device it runs them on, and pairing with a device's code."),
            |s, _| {
                s.devices.show = true;
                Ok(json!({ "shown": true }))
            },
        ),
        (
            CommandSpec::new("android.devices", "Android Devices", Access::Read)
                .description("How Run installs apps on Android (`installer` or `adb`), the device it runs them on (null: this one), and the devices with Wireless debugging on found on the network: `connect` ones can be run on once paired, `pairing` ones have their pairing dialog open."),
            |s, _| {
                let found: Vec<Value> = found().iter().map(service_json).collect();
                Ok(json!({
                    "install_with": s.settings.android.install_with,
                    "device": s.settings.android.device,
                    "found": found,
                }))
            },
        ),
        (
            CommandSpec::new("android.pair", "Pair with an Android Device", Access::Edit)
                .description("Pairs PeroxIDE with a device for Wireless debugging, with the six-digit code its \"Pair device with pairing code\" dialog shows; Run then installs over adb (`android.install_with` switches back). `address` (host:port, as the dialog shows it) is needed only when more than one device is waiting to pair.")
                .params(json!({ "type": "object", "required": ["code"], "properties": {
                    "code": { "description": "The six digits", "type": "string" },
                    "address": { "description": "The pairing address the device shows (host:port)", "type": "string" }
                } })),
            |s, inv| {
                let code = inv.str_arg("code")?.to_owned();
                let addr = match inv.args.get("address").and_then(Value::as_str) {
                    Some(a) => Some(a.trim().parse::<SocketAddr>().map_err(|_| err("The address is host:port, e.g. 192.168.1.4:37099."))?),
                    None => None,
                };
                let id = pair(&code, addr).map_err(err)?;
                paired(s);
                Ok(json!({ "paired": id, "install_with": s.settings.android.install_with }))
            },
        ),
        (
            CommandSpec::new("android.install_with", "Choose How Run Installs Apps", Access::Edit)
                .description("How Run installs an app on Android: `installer` (Android's installer screens, the default) or `adb` (Wireless debugging: installed and started directly; pair first). `device`: the Wireless debugging name of the device to run on (from android.devices), or null for this device.")
                .params(json!({ "type": "object", "required": ["method"], "properties": {
                    "method": { "enum": ["installer", "adb"] },
                    "device": { "description": "A device's name from android.devices; null: this device", "type": ["string", "null"] }
                } })),
            |s, inv| {
                s.settings.android.install_with = match inv.str_arg("method")? {
                    "adb" => InstallWith::Adb,
                    "installer" => InstallWith::Installer,
                    m => return Err(err(format!("`{m}`: installer or adb"))),
                };
                if let Some(d) = inv.args.get("device") {
                    s.settings.android.device = d.as_str().map(str::to_owned);
                }
                s.settings.save();
                Ok(json!({ "install_with": s.settings.android.install_with, "device": s.settings.android.device }))
            },
        ),
    ];
    for (spec, h) in commands {
        bus.register(spec, h)
            .expect("android command ids are valid and unique");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nsd_lines_parse() {
        let s = parse("connect|adb-R5GL-x|192.168.1.4|41821|self").unwrap();
        assert!(!s.pairing && s.this_device);
        assert_eq!(s.addr, "192.168.1.4:41821".parse().unwrap());
        let p = parse("pairing|adb-R5GL-x|fe80::1%wlan0|39677|").unwrap();
        assert!(p.pairing && !p.this_device);
        assert!(parse("connect|x|nohost|1|").is_none());
    }

    #[test]
    fn a_code_is_six_digits() {
        assert!(pair("12345", None).unwrap_err().contains("six digits"));
        assert!(pair("abcdef", None).unwrap_err().contains("six digits"));
    }
}
