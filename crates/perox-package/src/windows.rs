//! Windows: a `.zip` to unpack anywhere, and an `.msi` installer when the WiX Toolset
//! (`wix`, version 4 or later: `dotnet tool install --global wix`) is installed.
//!
//! The installer puts the app in Program Files, adds it to the Start menu and to
//! Installed apps, and replaces an older version of the same app (by its identifier).

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::AppInfo;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Whether `wix` runs.
pub fn wix_available() -> bool {
    perox_platform::command("wix")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// A GUID that's always the same for the same text (FNV-1a, 128 bit), so every version
/// of an app has the same upgrade code and replaces the one before.
pub fn stable_guid(text: &str) -> String {
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for b in text.bytes() {
        h ^= b as u128;
        h = h.wrapping_mul(0x0000000001000000000000000000013B);
    }
    let x = format!("{h:032X}");
    format!(
        "{}-{}-{}-{}-{}",
        &x[0..8],
        &x[8..12],
        &x[12..16],
        &x[16..20],
        &x[20..32]
    )
}

/// MSI versions are up to three numbers below 256.256.65536: `1.2.3-beta` → `1.2.3`.
pub fn msi_version(v: &str) -> String {
    let core = v.split(['-', '+']).next().unwrap_or("0");
    let mut parts: Vec<u32> = core.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(3, 0);
    format!(
        "{}.{}.{}",
        parts[0].min(255),
        parts[1].min(255),
        parts[2].min(65535)
    )
}

/// The WiX source for the installer. `exe` and `ico` are the files to put in it.
pub fn wxs(info: &AppInfo, exe: &Path, ico: Option<&Path>) -> String {
    let name = esc(&info.display_name);
    let publisher = if info.publisher.is_empty() {
        name.clone()
    } else {
        esc(&info.publisher)
    };
    let (icon, arp, shortcut_icon) = match ico {
        Some(i) => (
            format!(
                "    <Icon Id=\"AppIcon.ico\" SourceFile=\"{}\" />\n",
                esc(&i.to_string_lossy())
            ),
            "    <Property Id=\"ARPPRODUCTICON\" Value=\"AppIcon.ico\" />\n",
            " Icon=\"AppIcon.ico\"",
        ),
        None => (String::new(), "", ""),
    };
    format!(
        r#"<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="{name}" Manufacturer="{publisher}" Version="{version}" UpgradeCode="{upgrade}" Scope="perMachine">
    <MajorUpgrade AllowSameVersionUpgrades="yes" DowngradeErrorMessage="A newer version of [ProductName] is already installed." />
    <MediaTemplate EmbedCab="yes" />
{icon}{arp}    <StandardDirectory Id="ProgramFiles6432Folder">
      <Directory Id="INSTALLFOLDER" Name="{name}">
        <Component>
{files}        </Component>
{resources}      </Directory>
    </StandardDirectory>
    <StandardDirectory Id="ProgramMenuFolder" />
  </Package>
</Wix>
"#,
        files = if info.console {
            // A console program: on PATH, so it runs from any shell; no Start menu entry.
            format!(
                "          <File Source=\"{exe}\" KeyPath=\"yes\" />\n          <Environment Id=\"PATH\" Name=\"PATH\" Value=\"[INSTALLFOLDER]\" Permanent=\"no\" Part=\"last\" Action=\"set\" System=\"yes\" />\n",
                exe = esc(&exe.to_string_lossy())
            )
        } else {
            format!(
                "          <File Source=\"{exe}\" KeyPath=\"yes\">\n            <Shortcut Name=\"{name}\" Directory=\"ProgramMenuFolder\" Advertise=\"yes\"{shortcut_icon} />\n          </File>\n",
                exe = esc(&exe.to_string_lossy())
            )
        },
        // Every resource file, listed: folders as Directory elements, a component per
        // file. (WiX's own wildcard harvesting quietly took nothing.)
        resources = resource_xml(info),
        version = msi_version(&info.version),
        upgrade = stable_guid(&info.identifier),
    )
}

/// The resources as WiX elements: nested `Directory` elements, and a `Component` with
/// one `File` for each file.
fn resource_xml(info: &AppInfo) -> String {
    #[derive(Default)]
    struct Dir {
        dirs: std::collections::BTreeMap<String, Dir>,
        files: Vec<PathBuf>,
    }
    let mut root = Dir::default();
    for (rel, src, _) in crate::resource_files(info).unwrap_or_default() {
        let parts: Vec<&str> = rel.split('/').collect();
        let mut d = &mut root;
        for part in &parts[..parts.len() - 1] {
            d = d.dirs.entry((*part).to_owned()).or_default();
        }
        d.files.push(src);
    }
    fn emit(d: &Dir, depth: usize, next: &mut usize, out: &mut String) {
        let pad = "  ".repeat(depth);
        for f in &d.files {
            out.push_str(&format!(
                "{pad}<Component><File Source=\"{}\" /></Component>\n",
                esc(&f.to_string_lossy())
            ));
        }
        for (name, sub) in &d.dirs {
            *next += 1;
            out.push_str(&format!(
                "{pad}<Directory Id=\"res{next}\" Name=\"{}\">\n",
                esc(name)
            ));
            emit(sub, depth + 1, next, out);
            out.push_str(&format!("{pad}</Directory>\n"));
        }
    }
    let mut out = String::new();
    emit(&root, 4, &mut 0, &mut out);
    out
}

/// The icon (SVG or PNG) as a Windows `.ico` (16 to 256 px).
pub fn ico(icon: &Path, out: &Path) -> Result<(), String> {
    let mut frames = Vec::new();
    for px in [16u32, 24, 32, 48, 64, 128, 256] {
        let r = crate::icon::render(icon, px)?;
        frames.push(
            image::codecs::ico::IcoFrame::as_png(
                r.as_raw(),
                px,
                px,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?,
        );
    }
    let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
    image::codecs::ico::IcoEncoder::new(f)
        .encode_images(&frames)
        .map_err(|e| e.to_string())
}

/// A Windows executable with the app's icon and version info written into its
/// resources, as Explorer, the taskbar and the file's Details tab show them. Anything
/// that isn't a Windows executable is returned as it is.
pub fn stamp_exe(info: &AppInfo, exe: Vec<u8>) -> Result<Vec<u8>, String> {
    if !exe.starts_with(b"MZ") {
        return Ok(exe);
    }
    let mut image = editpe::Image::parse(exe)
        .map_err(|e| format!("couldn't read the .exe's resources: {e}"))?;
    let mut res = image.resource_directory().cloned().unwrap_or_default();
    if let Some(icon) = &info.icon {
        let img = image::DynamicImage::ImageRgba8(crate::icon::render(icon, 256)?);
        res.set_main_icon(img)
            .map_err(|e| format!("couldn't add the icon to the .exe: {e}"))?;
    }
    let mut v = res.get_version_info().ok().flatten().unwrap_or_default();
    let n = msi_version(&info.version);
    let parts: Vec<u32> = n.split('.').filter_map(|p| p.parse().ok()).collect();
    let part = |i: usize| parts.get(i).copied().unwrap_or(0);
    let version = editpe::types::VersionU32 {
        major: (part(0) << 16) | part(1),
        minor: part(2) << 16,
    };
    v.info.file_version = version;
    v.info.product_version = version;
    let exe_name = format!("{}.exe", info.bin);
    let mut strings = editpe::VersionStringTable {
        key: "040904B0".into(),
        ..Default::default()
    };
    for (k, val) in [
        ("CompanyName", info.publisher.clone()),
        ("FileDescription", info.display_name.clone()),
        ("FileVersion", info.version.clone()),
        ("InternalName", info.bin.clone()),
        ("LegalCopyright", info.copyright_line()),
        ("OriginalFilename", exe_name),
        ("ProductName", info.display_name.clone()),
        ("ProductVersion", info.version.clone()),
        ("Comments", info.description.clone()),
    ] {
        if !val.is_empty() {
            strings.strings.insert(k.into(), val);
        }
    }
    v.strings = vec![strings];
    // English (US), Unicode.
    v.vars = vec![editpe::types::VersionU16 {
        major: 0x0409,
        minor: 0x04B0,
    }];
    res.set_version_info(&v)
        .map_err(|e| format!("couldn't add the version info to the .exe: {e}"))?;
    image
        .set_resource_directory(res)
        .map_err(|e| format!("couldn't write the .exe's resources: {e}"))?;
    let mut out = Vec::new();
    image
        .write_writer(&mut out)
        .map_err(|e| format!("couldn't write the .exe: {e}"))?;
    if !info.console {
        set_gui_subsystem(&mut out);
    }
    Ok(out)
}

/// Marks a console-subsystem .exe as a windowed (GUI) one, so starting it from the Start
/// menu or Explorer opens no console window beside the app. Done on the packaged copy
/// only: `cargo run` keeps its console, where the app's prints show while developing.
fn set_gui_subsystem(exe: &mut [u8]) {
    const CONSOLE: u16 = 3;
    const GUI: u16 = 2;
    let u32_at = |b: &[u8], i: usize| {
        b.get(i..i + 4)
            .map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    };
    let Some(pe) = u32_at(exe, 0x3C).map(|p| p as usize) else {
        return;
    };
    if exe.get(pe..pe + 4) != Some(b"PE\0\0") {
        return;
    }
    // The optional header follows the 4-byte signature and the 20-byte file header;
    // Subsystem is at offset 68 in it, for 32- and 64-bit images alike.
    let at = pe + 24 + 68;
    if let Some(v) = exe.get_mut(at..at + 2)
        && u16::from_le_bytes([v[0], v[1]]) == CONSOLE
    {
        v.copy_from_slice(&GUI.to_le_bytes());
    }
}

/// Makes `out/<name>-<version>.msi` with `wix build`.
pub fn msi(info: &AppInfo, out: &Path, log: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    let info = &info.with_icon(out, log);
    if !wix_available() {
        return Err(
            "The WiX Toolset isn't installed: `dotnet tool install --global wix` (or make a .zip instead)"
                .into(),
        );
    }
    let stage = out.join("msi-stage");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let exe = stage.join(format!("{}.exe", info.bin));
    let bytes = std::fs::read(&info.binary).map_err(|e| e.to_string())?;
    let bytes = stamp_exe(info, bytes.clone()).unwrap_or_else(|e| {
        log(&format!("The .exe keeps no icon: {e}"));
        bytes
    });
    std::fs::write(&exe, bytes).map_err(|e| e.to_string())?;
    let icon = match &info.icon {
        Some(png) => {
            let i = stage.join("AppIcon.ico");
            match ico(png, &i) {
                Ok(()) => Some(i),
                Err(e) => {
                    log(&format!("No icon: {e}"));
                    None
                }
            }
        }
        None => None,
    };
    let source = stage.join("app.wxs");
    std::fs::write(&source, wxs(info, &exe, icon.as_deref())).map_err(|e| e.to_string())?;
    let file = out.join(format!("{}.msi", info.file_stem()));
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };
    let o = perox_platform::command("wix")
        .args(["build", "-arch", arch, "-o"])
        .arg(&file)
        .arg(&source)
        .output()
        .map_err(|e| format!("Couldn't run wix: {e}"))?;
    if !o.status.success() {
        return Err(format!(
            "wix build failed: {}{}",
            String::from_utf8_lossy(&o.stdout).trim(),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    let _ = std::fs::remove_dir_all(&stage);
    // wix leaves a .wixpdb beside the .msi.
    let _ = std::fs::remove_file(file.with_extension("wixpdb"));
    log(&format!("Made {}", file.display()));
    Ok(file)
}

/// Makes `out/<name>-<version>-windows.zip`: a folder with the app (and its icon).
pub fn zip(info: &AppInfo, out: &Path, log: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    let info = &info.with_icon(out, log);
    // Named for the system it's made on (and runs on): -android.zip on a tablet.
    let os = perox_platform::OS.name();
    let file = out.join(format!("{}-{os}.zip", info.file_stem()));
    let f = std::fs::File::create(&file)
        .map_err(|e| format!("Couldn't write {}: {e}", file.display()))?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o755);
    let folder = &info.display_name;
    let err = |e: zip::result::ZipError| e.to_string();
    let exe = std::fs::read(&info.binary).map_err(|e| e.to_string())?;
    let exe = stamp_exe(info, exe.clone()).unwrap_or_else(|e| {
        log(&format!("The .exe keeps no icon: {e}"));
        exe
    });
    let exe_name = info
        .binary
        .file_name()
        .map_or_else(|| info.bin.clone(), |n| n.to_string_lossy().into_owned());
    z.start_file(format!("{folder}/{exe_name}"), opts)
        .map_err(err)?;
    z.write_all(&exe).map_err(|e| e.to_string())?;
    for (rel, src, exec) in crate::resource_files(info)? {
        let o = if exec {
            opts
        } else {
            opts.unix_permissions(0o644)
        };
        z.start_file(format!("{folder}/{rel}"), o).map_err(err)?;
        let data = std::fs::read(&src).map_err(|e| e.to_string())?;
        z.write_all(&data).map_err(|e| e.to_string())?;
    }
    if let Some(png) = info.icon.as_ref().filter(|_| cfg!(windows)) {
        let tmp = out.join(format!("{}.ico.tmp", info.name));
        if ico(png, &tmp).is_ok() {
            z.start_file(format!("{folder}/{}.ico", info.bin), opts)
                .map_err(err)?;
            z.write_all(&std::fs::read(&tmp).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_file(tmp);
    }
    z.finish().map_err(err)?;
    log(&format!("Made {}", file.display()));
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_console_exe_becomes_a_windowed_one() {
        // A minimal header: e_lfanew at 0x3C, "PE\0\0", then Subsystem at +24+68.
        let mut exe = vec![0u8; 0x200];
        exe[..2].copy_from_slice(b"MZ");
        exe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        exe[0x80..0x84].copy_from_slice(b"PE\0\0");
        let at = 0x80 + 24 + 68;
        exe[at..at + 2].copy_from_slice(&3u16.to_le_bytes());
        set_gui_subsystem(&mut exe);
        assert_eq!(u16::from_le_bytes([exe[at], exe[at + 1]]), 2);
        // Anything else is left alone, and a short or odd file doesn't panic.
        exe[at..at + 2].copy_from_slice(&10u16.to_le_bytes());
        set_gui_subsystem(&mut exe);
        assert_eq!(u16::from_le_bytes([exe[at], exe[at + 1]]), 10);
        set_gui_subsystem(&mut exe[..0x90]);
        set_gui_subsystem(&mut [0u8; 8]);
    }

    /// Needs a Windows executable: `PEROX_TEST_EXE=path/to/any.exe cargo test`.
    #[test]
    fn an_exe_gets_the_icon_and_version_info() {
        let Some(path) = std::env::var_os("PEROX_TEST_EXE") else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("perox-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut info = crate::info::sample(&dir);
        info.copyright = "© 2026 Example Ltd".into();
        let info = info.with_icon(&dir, &mut |_| {});
        let out = stamp_exe(&info, std::fs::read(path).unwrap()).unwrap();
        std::fs::write(dir.join("stamped.exe"), &out).unwrap();
        let image = editpe::Image::parse(out).unwrap();
        let res = image.resource_directory().unwrap();
        let v = res.get_version_info().unwrap().unwrap();
        let t = &v.strings[0].strings;
        assert_eq!(t["ProductName"], "Stock Dashboard");
        assert_eq!(t["FileVersion"], "1.2.3");
        assert_eq!(t["LegalCopyright"], "© 2026 Example Ltd");
        assert!(res.get_main_icon().unwrap().is_some_and(|i| !i.is_empty()));
        // Not an .exe: as it was.
        assert_eq!(
            stamp_exe(&info, b"#!/bin/sh".to_vec()).unwrap(),
            b"#!/bin/sh"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn guids_and_versions() {
        let a = stable_guid("dev.perox.stock-dashboard");
        assert_eq!(a, stable_guid("dev.perox.stock-dashboard"));
        assert_ne!(a, stable_guid("dev.perox.other"));
        assert_eq!(a.len(), 36);
        assert_eq!(a.matches('-').count(), 4);
        assert_eq!(msi_version("1.2.3"), "1.2.3");
        assert_eq!(msi_version("1.2.3-beta.1"), "1.2.3");
        assert_eq!(msi_version("2"), "2.0.0");
        assert_eq!(msi_version("300.1.1"), "255.1.1");
    }

    #[test]
    fn wix_source() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-wxs-{}", std::process::id()));
        let info = crate::info::sample(&dir);
        let s = wxs(&info, Path::new("C:\\stage\\stock-dashboard.exe"), None);
        assert!(s.contains("Name=\"Stock Dashboard\""));
        assert!(s.contains("Manufacturer=\"Example Ltd\""));
        assert!(s.contains("Version=\"1.2.3\""));
        assert!(s.contains(&stable_guid("dev.perox.stock-dashboard")));
        // A rebuild of the same version replaces the one installed, not beside it.
        assert!(s.contains(r#"AllowSameVersionUpgrades="yes""#));
        assert!(s.contains("Source=\"C:\\stage\\stock-dashboard.exe\""));
        assert!(!s.contains("ARPPRODUCTICON"));
        let s = wxs(&info, Path::new("a.exe"), Some(Path::new("i.ico")));
        assert!(s.contains("ARPPRODUCTICON"));
    }

    #[test]
    fn makes_a_zip_with_an_icon() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-zip-{}", std::process::id()));
        let mut info = crate::info::sample(&dir);
        let icon = dir.join("icon.png");
        image::RgbaImage::from_pixel(512, 512, image::Rgba([180, 180, 190, 255]))
            .save(&icon)
            .unwrap();
        info.icon = Some(icon);
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let file = zip(&info, &out, &mut |_| {}).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&file).unwrap()).unwrap();
        let names: Vec<String> = (0..z.len())
            .map(|i| z.by_index(i).unwrap().name().unwrap().into_owned())
            .collect();
        if !cfg!(windows) {
            // Elsewhere: the program as built, no .ico (a Windows icon).
            assert_eq!(names, ["Stock Dashboard/stock-dashboard"]);
            return;
        }
        assert_eq!(
            names,
            [
                "Stock Dashboard/stock-dashboard.exe",
                "Stock Dashboard/stock-dashboard.ico"
            ]
        );
        let ico = image::load_from_memory_with_format(
            &{
                let mut v = Vec::new();
                std::io::Read::read_to_end(&mut z.by_index(1).unwrap(), &mut v).unwrap();
                v
            },
            image::ImageFormat::Ico,
        )
        .unwrap();
        assert_eq!(ico.width(), 256);
    }

    #[test]
    fn the_msi_lists_every_resource_file() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-wxs-res-{}", std::process::id()));
        let mut info = crate::info::sample(&dir);
        let res = dir.join("bundle/tools");
        std::fs::create_dir_all(res.join("bin")).unwrap();
        std::fs::write(res.join("README"), "hi").unwrap();
        std::fs::write(res.join("bin/tool.exe"), "x").unwrap();
        info.resources = vec![("tools".into(), res.clone())];
        let s = wxs(&info, Path::new("a.exe"), None);
        let at = |needle: &str| {
            s.find(needle)
                .unwrap_or_else(|| panic!("{needle} not in {s}"))
        };
        let tools = at("Name=\"tools\"");
        let bin = at("Name=\"bin\"");
        let tool = at("tool.exe\" /></Component>");
        assert!(tools < bin && bin < tool, "{s}");
        assert!(s.contains("README\" /></Component>"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_console_program_goes_on_path() {
        let dir = std::env::temp_dir().join(format!("perox-pkg-wxs-con-{}", std::process::id()));
        let mut info = crate::info::sample(&dir);
        info.console = true;
        let s = wxs(&info, Path::new("C:\\stage\\tool.exe"), None);
        assert!(s.contains("<Environment Id=\"PATH\""), "{s}");
        assert!(!s.contains("<Shortcut"), "{s}");
        info.console = false;
        assert!(wxs(&info, Path::new("a.exe"), None).contains("<Shortcut"));
    }
}
