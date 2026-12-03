//! Android's binary XML (what `AndroidManifest.xml` is inside an APK), written directly:
//! no aapt, so it works on the device too.
//!
//! Format: an XML chunk holding a string pool (UTF-16), a resource map (the `android:`
//! attribute names' resource ids, in the pool's order), then one node per namespace
//! start/end and element start/end.

/// An attribute's value.
#[derive(Debug, Clone)]
pub enum Val {
    Str(String),
    Int(u32),
    Hex(u32),
    Bool(bool),
    /// A resource reference (`@mipmap/ic_launcher` is 0x7f010000 in our tables).
    Ref(u32),
    /// A size in dp (`1280dp`).
    Dp(u32),
}

#[derive(Debug, Clone)]
pub struct Attr {
    /// In the `android:` namespace (then its resource id is looked up).
    pub android: bool,
    pub name: String,
    pub value: Val,
}

#[derive(Debug, Clone, Default)]
pub struct El {
    pub name: String,
    pub attrs: Vec<Attr>,
    pub children: Vec<El>,
}

impl El {
    pub fn new(name: &str) -> Self {
        El {
            name: name.into(),
            ..Default::default()
        }
    }
    /// An `android:` attribute.
    pub fn a(mut self, name: &str, value: Val) -> Self {
        self.attrs.push(Attr {
            android: true,
            name: name.into(),
            value,
        });
        self
    }
    /// A plain attribute (`package`).
    pub fn plain(mut self, name: &str, value: &str) -> Self {
        self.attrs.push(Attr {
            android: false,
            name: name.into(),
            value: Val::Str(value.into()),
        });
        self
    }
    pub fn children(mut self, cs: impl IntoIterator<Item = El>) -> Self {
        self.children.extend(cs);
        self
    }
    pub fn child(mut self, c: El) -> Self {
        self.children.push(c);
        self
    }
}

/// The framework's resource ids for the `android:` attributes manifests here use.
pub fn attr_id(name: &str) -> Option<u32> {
    Some(match name {
        "label" => 0x0101_0001,
        "icon" => 0x0101_0002,
        "name" => 0x0101_0003,
        "hasCode" => 0x0101_000c,
        "debuggable" => 0x0101_000f,
        "exported" => 0x0101_0010,
        "theme" => 0x0101_0000,
        "authorities" => 0x0101_0018,
        "grantUriPermissions" => 0x0101_001b,
        "launchMode" => 0x0101_001d,
        "screenOrientation" => 0x0101_001e,
        "configChanges" => 0x0101_001f,
        "value" => 0x0101_0024,
        "minSdkVersion" => 0x0101_020c,
        "versionCode" => 0x0101_021b,
        "versionName" => 0x0101_021c,
        "windowSoftInputMode" => 0x0101_022b,
        "targetSdkVersion" => 0x0101_0270,
        "glEsVersion" => 0x0101_0281,
        "required" => 0x0101_028e,
        "extractNativeLibs" => 0x0101_04ea,
        "resizeableActivity" => 0x0101_04f6,
        "gravity" => 0x0101_00af,
        "defaultWidth" => 0x0101_04f4,
        "defaultHeight" => 0x0101_04f5,
        _ => return None,
    })
}

pub const ANDROID_NS: &str = "http://schemas.android.com/apk/res/android";

struct Pool {
    strings: Vec<String>,
}

impl Pool {
    fn idx(&mut self, s: &str) -> u32 {
        if let Some(i) = self.strings.iter().position(|x| x == s) {
            return i as u32;
        }
        self.strings.push(s.into());
        (self.strings.len() - 1) as u32
    }
}

fn u16le(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn u32le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

const NONE: u32 = 0xffff_ffff;

/// A tree node's header: type, header size, size, line, no comment.
fn node(body: &mut Vec<u8>, ty: u16, size: u32, line: u32) {
    u16le(body, ty);
    u16le(body, 16);
    u32le(body, size);
    u32le(body, line);
    u32le(body, NONE);
}

/// A string pool chunk (UTF-16), as binary XML and resource tables use.
pub(crate) fn string_pool(strings: &[String]) -> Vec<u8> {
    let mut data = Vec::new();
    let mut offsets = Vec::new();
    for s in strings {
        offsets.push(data.len() as u32);
        let units: Vec<u16> = s.encode_utf16().collect();
        u16le(&mut data, units.len() as u16);
        for u in units {
            u16le(&mut data, u);
        }
        u16le(&mut data, 0);
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    let n = strings.len() as u32;
    let strings_start = 28 + 4 * n;
    let mut sp = Vec::new();
    u16le(&mut sp, 0x0001);
    u16le(&mut sp, 28);
    u32le(&mut sp, strings_start + data.len() as u32);
    u32le(&mut sp, n);
    u32le(&mut sp, 0);
    u32le(&mut sp, 0);
    u32le(&mut sp, strings_start);
    u32le(&mut sp, 0);
    for o in offsets {
        u32le(&mut sp, o);
    }
    sp.extend_from_slice(&data);
    sp
}

/// Encodes `root` (the `<manifest>` element). An unknown `android:` attribute is an error.
pub fn encode(root: &El) -> Result<Vec<u8>, String> {
    // The pool starts with every android attribute name, in resource-map order.
    let mut android_names: Vec<(String, u32)> = Vec::new();
    fn collect(e: &El, out: &mut Vec<(String, u32)>) -> Result<(), String> {
        for a in e.attrs.iter().filter(|a| a.android) {
            let id = attr_id(&a.name).ok_or(format!("unknown android:{}", a.name))?;
            if !out.iter().any(|(n, _)| *n == a.name) {
                out.push((a.name.clone(), id));
            }
        }
        e.children.iter().try_for_each(|c| collect(c, out))
    }
    collect(root, &mut android_names)?;
    let mut pool = Pool {
        strings: android_names.iter().map(|(n, _)| n.clone()).collect(),
    };
    let ns_prefix = pool.idx("android");
    let ns_uri = pool.idx(ANDROID_NS);

    let mut body = Vec::new();
    let mut line = 1u32;
    node(&mut body, 0x0100, 24, line);
    u32le(&mut body, ns_prefix);
    u32le(&mut body, ns_uri);

    fn element(e: &El, pool: &mut Pool, body: &mut Vec<u8>, line: &mut u32, ns_uri: u32) {
        *line += 1;
        // Framework attributes sorted by id, then plain ones.
        let mut attrs: Vec<&Attr> = e.attrs.iter().collect();
        attrs.sort_by_key(|a| {
            if a.android {
                (0, attr_id(&a.name).unwrap_or(0), String::new())
            } else {
                (1, 0, a.name.clone())
            }
        });
        let name = pool.idx(&e.name);
        node(body, 0x0102, 16 + 20 + 20 * attrs.len() as u32, *line);
        u32le(body, NONE);
        u32le(body, name);
        u16le(body, 20);
        u16le(body, 20);
        u16le(body, attrs.len() as u16);
        u16le(body, 0);
        u16le(body, 0);
        u16le(body, 0);
        for a in attrs {
            u32le(body, if a.android { ns_uri } else { NONE });
            u32le(body, pool.idx(&a.name));
            let (raw, ty, data) = match &a.value {
                Val::Str(s) => {
                    let i = pool.idx(s);
                    (i, 0x03u8, i)
                }
                Val::Int(v) => (NONE, 0x10, *v),
                Val::Hex(v) => (NONE, 0x11, *v),
                Val::Bool(b) => (NONE, 0x12, if *b { NONE } else { 0 }),
                Val::Ref(id) => (NONE, 0x01, *id),
                // TYPE_DIMENSION: the whole number, radix 23p0, unit dip.
                Val::Dp(v) => (NONE, 0x05, (*v << 8) | 1),
            };
            u32le(body, raw);
            u16le(body, 8);
            body.push(0);
            body.push(ty);
            u32le(body, data);
        }
        for c in &e.children {
            element(c, pool, body, line, ns_uri);
        }
        node(body, 0x0103, 24, *line);
        u32le(body, NONE);
        u32le(body, name);
    }
    element(root, &mut pool, &mut body, &mut line, ns_uri);
    node(&mut body, 0x0101, 24, line);
    u32le(&mut body, ns_prefix);
    u32le(&mut body, ns_uri);

    let sp = string_pool(&pool.strings);

    let mut rm = Vec::new();
    u16le(&mut rm, 0x0180);
    u16le(&mut rm, 8);
    u32le(&mut rm, 8 + 4 * android_names.len() as u32);
    for (_, id) in &android_names {
        u32le(&mut rm, *id);
    }

    let mut out = Vec::new();
    u16le(&mut out, 0x0003);
    u16le(&mut out, 8);
    u32le(&mut out, (8 + sp.len() + rm.len() + body.len()) as u32);
    out.extend_from_slice(&sp);
    out.extend_from_slice(&rm);
    out.extend_from_slice(&body);
    Ok(out)
}
