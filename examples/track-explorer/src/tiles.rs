//! Map tiles: OpenStreetMap's for the map, and elevation tiles (Terrarium, from the AWS
//! open data registry) for the 3D terrain. Fetched on a worker thread, kept on disk, so
//! a track seen once works offline.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

pub const SIZE: f64 = 256.0;

/// Web Mercator: longitude and latitude to world pixels at zoom `z`.
pub fn to_pixel(lat: f64, lon: f64, z: f64) -> (f64, f64) {
    let n = SIZE * 2f64.powf(z);
    let lat = lat.clamp(-85.051_128, 85.051_128).to_radians();
    let x = (lon + 180.0) / 360.0 * n;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    (x, y)
}

#[cfg(test)]
pub fn to_lat_lon(x: f64, y: f64, z: f64) -> (f64, f64) {
    let n = SIZE * 2f64.powf(z);
    let lon = x / n * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / n))
        .sinh()
        .atan()
        .to_degrees();
    (lat, lon)
}

/// The zoom that shows the box (south, west, north, east) in `w` × `h` points.
pub fn fit_zoom(b: (f64, f64, f64, f64), w: f64, h: f64) -> f64 {
    let (x0, y0) = to_pixel(b.2, b.1, 0.0);
    let (x1, y1) = to_pixel(b.0, b.3, 0.0);
    let (dx, dy) = ((x1 - x0).abs().max(1e-9), (y1 - y0).abs().max(1e-9));
    (w / dx).min(h / dy).log2().clamp(1.0, 17.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    Map,
    Terrain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub layer: Layer,
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl Key {
    fn url(&self) -> String {
        match self.layer {
            Layer::Map => format!(
                "https://tile.openstreetmap.org/{}/{}/{}.png",
                self.z, self.x, self.y
            ),
            Layer::Terrain => format!(
                "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{}/{}/{}.png",
                self.z, self.x, self.y
            ),
        }
    }

    fn file(&self, dir: &std::path::Path) -> PathBuf {
        let l = match self.layer {
            Layer::Map => "osm",
            Layer::Terrain => "terrarium",
        };
        dir.join(l)
            .join(self.z.to_string())
            .join(self.x.to_string())
            .join(format!("{}.png", self.y))
    }
}

/// Metres from a Terrarium pixel.
pub fn terrarium(r: u8, g: u8, b: u8) -> f64 {
    r as f64 * 256.0 + g as f64 + b as f64 / 256.0 - 32768.0
}

pub enum Got {
    Tile(Key, image::RgbaImage),
    Failed(Key),
}

/// Fetches tiles on two connections (OpenStreetMap asks for no more), in the order
/// asked; answers come back through `rx`.
pub struct Fetcher {
    tx: Sender<Key>,
    pub rx: Receiver<Got>,
    asked: HashSet<Key>,
}

impl Fetcher {
    pub fn new(dir: PathBuf, online: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Fetcher {
        let (tx, jobs) = channel::<Key>();
        let (done, rx) = channel();
        let jobs = std::sync::Arc::new(std::sync::Mutex::new(jobs));
        for _ in 0..2 {
            let (d, jobs, done, online) = (dir.clone(), jobs.clone(), done.clone(), online.clone());
            std::thread::spawn(move || {
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(std::time::Duration::from_secs(20)))
                    .user_agent("TrackExplorer/0.1 (a PeroxIDE sample app)")
                    .build()
                    .into();
                loop {
                    let next = jobs.lock().map(|r| r.recv());
                    let Ok(Ok(k)) = next else { return };
                    let file = k.file(&d);
                    let got = match image::open(&file) {
                        Ok(img) => Ok(img.to_rgba8()),
                        Err(_) if !online.load(std::sync::atomic::Ordering::Relaxed) => {
                            Err("offline".to_owned())
                        }
                        Err(_) => fetch(&agent, &k, &file),
                    };
                    let msg = match got {
                        Ok(img) => Got::Tile(k, img),
                        Err(_) => Got::Failed(k),
                    };
                    if done.send(msg).is_err() {
                        return;
                    }
                }
            });
        }
        Fetcher {
            tx,
            rx,
            asked: HashSet::new(),
        }
    }

    /// Asks for a tile once (until `forget`).
    pub fn want(&mut self, k: Key) {
        if self.asked.insert(k) {
            let _ = self.tx.send(k);
        }
    }

    /// Asks for it again next time (one that failed, say).
    pub fn forget(&mut self, k: &Key) {
        self.asked.remove(k);
    }

    pub fn forget_all(&mut self) {
        self.asked.clear();
    }
}

fn fetch(agent: &ureq::Agent, k: &Key, file: &std::path::Path) -> Result<image::RgbaImage, String> {
    let mut r = agent.get(&k.url()).call().map_err(|e| e.to_string())?;
    let bytes = r
        .body_mut()
        .with_config()
        .limit(4 << 20)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    if let Some(p) = file.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let _ = std::fs::write(file, &bytes);
    Ok(img)
}

/// The size of the tile cache, bytes.
pub fn cache_size(dir: &std::path::Path) -> u64 {
    fn walk(p: &std::path::Path) -> u64 {
        std::fs::read_dir(p)
            .map(|rd| {
                rd.flatten()
                    .map(|e| {
                        if e.path().is_dir() {
                            walk(&e.path())
                        } else {
                            e.metadata().map_or(0, |m| m.len())
                        }
                    })
                    .sum()
            })
            .unwrap_or(0)
    }
    walk(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercator_and_terrarium() {
        // Zoom 0 is one 256-pixel tile; the equator and the prime meridian are its middle.
        let (x, y) = to_pixel(0.0, 0.0, 0.0);
        assert!((x - 128.0).abs() < 1e-9 && (y - 128.0).abs() < 1e-9);
        let (lat, lon) = to_lat_lon(x, y, 0.0);
        assert!(lat.abs() < 1e-9 && lon.abs() < 1e-9);
        // London at zoom 10 is in tile 511, 340.
        let (x, y) = to_pixel(51.5072, -0.1276, 10.0);
        assert_eq!(((x / SIZE) as u32, (y / SIZE) as u32), (511, 340));
        let (lat, lon) = to_lat_lon(x, y, 10.0);
        assert!((lat - 51.5072).abs() < 1e-9 && (lon + 0.1276).abs() < 1e-9);
        // A box of about 2 km fits 800 × 600 points at about zoom 14.
        let z = fit_zoom((46.55, 7.95, 46.57, 7.98), 800.0, 600.0);
        assert!((13.5..15.0).contains(&z), "{z}");
        assert_eq!(terrarium(128, 0, 0), 0.0);
        assert_eq!(terrarium(132, 176, 128), 1200.5);
        let k = Key {
            layer: Layer::Terrain,
            z: 12,
            x: 2137,
            y: 1446,
        };
        assert!(k.url().ends_with("/terrarium/12/2137/1446.png"));
        assert!(
            k.file(std::path::Path::new("/c"))
                .ends_with("terrarium/12/2137/1446.png")
        );
    }
}
