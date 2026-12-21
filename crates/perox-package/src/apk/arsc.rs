//! The smallest resource table (`resources.arsc`) an app with a launcher icon needs:
//! one package (0x7f) with one type (`mipmap`) and one entry (`ic_launcher`), whose
//! value is the path of the icon's PNG in the APK. The manifest's `android:icon`
//! refers to it as [`ICON_ID`].

use super::axml::string_pool;

/// `@mipmap/ic_launcher`: package 0x7f, type 1, entry 0.
pub const ICON_ID: u32 = 0x7f01_0000;
/// Where the icon goes in the APK.
pub const ICON_PATH: &str = "res/mipmap/ic_launcher.png";

fn u16le(o: &mut Vec<u8>, v: u16) {
    o.extend_from_slice(&v.to_le_bytes());
}
fn u32le(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes());
}

/// The table, for package `package` (its name in the table; Android doesn't check it).
pub fn icon_table(package: &str) -> Vec<u8> {
    let values = string_pool(&[ICON_PATH.to_owned()]);
    let types = string_pool(&["mipmap".to_owned()]);
    let keys = string_pool(&["ic_launcher".to_owned()]);

    // typeSpec: one entry, no configuration variants.
    let mut spec = Vec::new();
    u16le(&mut spec, 0x0202);
    u16le(&mut spec, 16);
    u32le(&mut spec, 20);
    spec.push(1); // type id
    spec.push(0);
    u16le(&mut spec, 0);
    u32le(&mut spec, 1); // entries
    u32le(&mut spec, 0); // its flags

    // type: the default configuration (all zero), one entry: a string value.
    let config_size = 64u32;
    let header = 20 + config_size; // 84
    let entries_start = header + 4;
    let mut ty = Vec::new();
    u16le(&mut ty, 0x0201);
    u16le(&mut ty, header as u16);
    u32le(&mut ty, entries_start + 16);
    ty.push(1); // type id
    ty.push(0); // flags
    u16le(&mut ty, 0);
    u32le(&mut ty, 1); // entries
    u32le(&mut ty, entries_start);
    u32le(&mut ty, config_size);
    ty.extend(std::iter::repeat_n(0u8, config_size as usize - 4));
    u32le(&mut ty, 0); // entry 0 at offset 0
    // ResTable_entry: size, flags, key (index in key strings)
    u16le(&mut ty, 8);
    u16le(&mut ty, 0);
    u32le(&mut ty, 0);
    // Res_value: size, res0, type string (0x03), data = index in the value strings
    u16le(&mut ty, 8);
    ty.push(0);
    ty.push(0x03);
    u32le(&mut ty, 0);

    // package
    let pkg_header = 288u32;
    let mut pkg = Vec::new();
    u16le(&mut pkg, 0x0200);
    u16le(&mut pkg, pkg_header as u16);
    let size = pkg_header as usize + types.len() + keys.len() + spec.len() + ty.len();
    u32le(&mut pkg, size as u32);
    u32le(&mut pkg, 0x7f);
    let mut name = [0u16; 128];
    for (i, u) in package.encode_utf16().take(127).enumerate() {
        name[i] = u;
    }
    for u in name {
        u16le(&mut pkg, u);
    }
    u32le(&mut pkg, pkg_header); // type strings
    u32le(&mut pkg, 1); // last public type
    u32le(&mut pkg, pkg_header + types.len() as u32); // key strings
    u32le(&mut pkg, 1); // last public key
    u32le(&mut pkg, 0); // type id offset
    pkg.extend(&types);
    pkg.extend(&keys);
    pkg.extend(&spec);
    pkg.extend(&ty);

    let mut out = Vec::new();
    u16le(&mut out, 0x0002);
    u16le(&mut out, 12);
    u32le(&mut out, (12 + values.len() + pkg.len()) as u32);
    u32le(&mut out, 1); // packages
    out.extend(&values);
    out.extend(&pkg);
    out
}
