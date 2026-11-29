//! Pop Stencil: a picture in, its subject found, turned into pop art, and traced into an
//! SVG and a set of stencils to cut and spray. The window is `ui/main_window.slint`;
//! this is its code-behind.
//!
//! The slow parts (the model, tracing) run on another thread through
//! `perox_ui::background`; the window stays responsive and shows how far it's got.

mod model;
mod pop;
mod svg;

perox_ui::include_ui!();

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use image::{GrayImage, RgbImage, RgbaImage};
use pop::{PALETTES, Palette};
use slint::{ComponentHandle, ModelRc, VecModel};

const VIEW_ORIGINAL: i32 = 0;
const VIEW_SUBJECT: i32 = 1;
const VIEW_POP: i32 = 2;
const VIEW_STENCILS: i32 = 3;

/// A picture and what was found in it.
struct Picture {
    path: PathBuf,
    image: Arc<RgbImage>,
    mask: Arc<GrayImage>,
    /// The model's mask was used (otherwise the whole picture).
    found: bool,
}

/// What the current settings made of it.
struct Made {
    levels: pop::Levels,
    layers: Vec<svg::Layer>,
}

#[derive(Default)]
struct App {
    picture: Option<Picture>,
    made: Option<Rc<Made>>,
    segmenter: Option<Arc<model::Segmenter>>,
    /// Settings changes are numbered; a result for an older one is dropped.
    generation: u64,
}

fn color(c: [u8; 3]) -> slint::Color {
    slint::Color::from_rgb_u8(c[0], c[1], c[2])
}

fn palettes() -> ModelRc<ModelRc<PaletteData>> {
    let rows: Vec<ModelRc<PaletteData>> = PALETTES
        .chunks(3)
        .map(|row| {
            let items: Vec<PaletteData> = row
                .iter()
                .map(|p| PaletteData {
                    name: p.name.into(),
                    backdrop: color(p.background),
                    tones: ModelRc::new(VecModel::from(
                        p.tones.iter().map(|c| color(*c)).collect::<Vec<_>>(),
                    )),
                })
                .collect();
            ModelRc::new(VecModel::from(items))
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn settings(ui: &MainWindow) -> pop::Settings {
    pop::Settings {
        tones: (ui.get_tones_index() + 2).clamp(2, 5) as u8,
        sensitivity: ui.get_sensitivity(),
        whole_picture: !ui.get_cut_out(),
        smoothing: ui.get_detail().round().clamp(0.0, 6.0) as u32,
        size: 640,
    }
}

fn palette(ui: &MainWindow) -> &'static Palette {
    &PALETTES[(ui.get_palette().max(0) as usize) % PALETTES.len()]
}

fn svg_image(svg: &str) -> slint::Image {
    slint::Image::load_from_svg_data(svg.as_bytes()).unwrap_or_default()
}

fn rgba_image(img: &RgbaImage) -> slint::Image {
    perox_ui::canvas::rgba(img.width(), img.height(), img.as_raw())
}

impl App {
    /// The SVG of what's made, as the settings say (one picture, or the 2 × 2 grid).
    fn svg(&self, ui: &MainWindow) -> Option<String> {
        let m = self.made.as_ref()?;
        Some(if ui.get_grid() == 1 {
            svg::grid(
                &m.levels,
                pop::grid_palettes(ui.get_palette().max(0) as usize),
                &m.layers,
            )
        } else {
            svg::picture(&m.levels, palette(ui), &m.layers, true)
        })
    }

    /// Fills the preview for the view that's showing.
    fn show(&self, ui: &MainWindow) {
        let view = ui.get_view();
        let Some(p) = &self.picture else { return };
        match view {
            VIEW_ORIGINAL => {
                let rgba = image::DynamicImage::ImageRgb8((*p.image).clone()).to_rgba8();
                ui.set_preview(rgba_image(&rgba));
            }
            VIEW_SUBJECT => {
                // The picture, the background faded out by the mask.
                let s = settings(ui);
                let cut = (s.sensitivity * 255.0) as u8;
                let rgba = RgbaImage::from_fn(p.image.width(), p.image.height(), |x, y| {
                    let c = p.image.get_pixel(x, y);
                    let m = p.mask.get_pixel(x, y)[0];
                    let a = if s.whole_picture || m > cut { 255 } else { 40 };
                    image::Rgba([c[0], c[1], c[2], a])
                });
                ui.set_preview(rgba_image(&rgba));
            }
            _ => {
                if let Some(svg) = self.svg(ui) {
                    ui.set_preview(svg_image(&svg));
                }
            }
        }
        // The stencils: one card per layer, in spraying order.
        if let Some(m) = &self.made {
            let colors = pop::tone_colors(palette(ui), m.levels.tones);
            let n = m.layers.len();
            let cards: Vec<LayerData> = m
                .layers
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let c = colors[(l.tone - 1) as usize];
                    LayerData {
                        sheet: svg_image(&svg::stencil(&m.levels, l, c, i, n)),
                        heading: format!("Layer {} of {n}", i + 1).into(),
                        paint: color(c),
                        note: format!(
                            "Spray {} · {} shape{}",
                            svg::hex(c),
                            l.paths.len(),
                            if l.paths.len() == 1 { "" } else { "s" }
                        )
                        .into(),
                    }
                })
                .collect();
            ui.set_layers(ModelRc::new(VecModel::from(cards)));
            let shapes: usize = m.layers.iter().map(|l| l.paths.len()).sum();
            let kb = self.svg(ui).map_or(0, |s| s.len()) / 1024;
            ui.set_info(format!("{n} layers · {shapes} shapes · {kb} KB SVG").into());
            // A subject that's small and in pieces: the model wasn't sure what it was.
            if !settings(ui).whole_picture && p.found {
                let cut = (ui.get_sensitivity() * 255.0) as u8;
                let inside = p.mask.pixels().filter(|v| v[0] > cut).count() as f32;
                let share = inside / (p.mask.width() * p.mask.height()).max(1) as f32;
                // (A slender subject in one piece, a dancer say, is small but clear.)
                let pieces = m.layers.first().map_or(0, |l| l.paths.len());
                if (share < 0.08 && pieces > 1) || pieces > 4 {
                    ui.set_info(
                        "The subject isn't clear in this picture: try turning off Cut out the subject"
                            .into(),
                    );
                }
            }
        }
    }

    /// Posterize and trace again (on another thread), after a settings change.
    fn remake(&mut self, ui: &MainWindow) {
        let Some(p) = &self.picture else { return };
        self.generation += 1;
        let generation = self.generation;
        let (img, mask, s) = (p.image.clone(), p.mask.clone(), settings(ui));
        ui.set_busy(true);
        ui.set_busy_text("Making the pop art…".into());
        ui.set_progress(0.6);
        perox_ui::background::run(
            ui,
            move |_| {
                let levels = pop::posterize(&img, &mask, &s);
                let layers = svg::trace(&levels, &svg::Trace::default());
                (levels, layers)
            },
            |_, _, _| {},
            move |ui, (levels, layers)| {
                let app = shared();
                let Ok(mut app) = app.try_borrow_mut() else {
                    return;
                };
                if app.generation == generation {
                    app.made = Some(Rc::new(Made { levels, layers }));
                    ui.set_busy(false);
                    app.show(ui);
                }
            },
        );
    }
}

// The app, for background results: they arrive on the UI thread, after the handler that
// started them has returned.
thread_local! {
    static APP: std::cell::RefCell<Option<Rc<std::cell::RefCell<App>>>> = const { std::cell::RefCell::new(None) };
}

fn shared() -> Rc<std::cell::RefCell<App>> {
    APP.with(|a| a.borrow().clone().expect("set in main"))
}

/// What opening a picture produces on the worker thread.
type Opened = Result<
    (
        RgbImage,
        GrayImage,
        bool,
        Option<Arc<model::Segmenter>>,
        String,
    ),
    String,
>;

fn open_picture(ui: &MainWindow, path: PathBuf, segmenter: Option<Arc<model::Segmenter>>) {
    ui.set_busy(true);
    ui.set_progress(0.05);
    ui.set_busy_text("Opening the picture…".into());
    ui.set_file_name(
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
            .into(),
    );
    let p = path.clone();
    perox_ui::background::run(
        ui,
        move |progress| -> Opened {
            let img = image::open(&p)
                .map_err(|e| format!("Couldn't open {}: {e}", p.display()))?
                .to_rgb8();
            // The model: downloaded once, loaded once.
            let seg = match segmenter {
                Some(s) => Ok(s),
                None => {
                    if !model::is_present() {
                        progress.report(0.1, "Downloading the subject finder (4.6 MB, once)…");
                        model::download(&|f| {
                            progress.report(
                                0.1 + f * 0.6,
                                "Downloading the subject finder (4.6 MB, once)…",
                            )
                        })?;
                    }
                    progress.report(0.75, "Loading the subject finder…");
                    model::Segmenter::load(&model::path()).map(Arc::new)
                }
            };
            match seg {
                Ok(seg) => {
                    progress.report(0.85, "Finding the subject…");
                    let mask = seg.mask(&img)?;
                    Ok((img, mask, true, Some(seg), String::new()))
                }
                // No model (offline, say): the whole picture, and say why.
                Err(e) => {
                    let mask = GrayImage::from_pixel(img.width(), img.height(), image::Luma([255]));
                    Ok((img, mask, false, None, e))
                }
            }
        },
        |ui, f, note| {
            ui.set_progress(f);
            ui.set_busy_text(note.into());
        },
        move |ui, result| match result {
            Ok((img, mask, found, seg, note)) => {
                let app = shared();
                let Ok(mut a) = app.try_borrow_mut() else {
                    return;
                };
                {
                    if seg.is_some() {
                        a.segmenter = seg;
                    }
                    a.picture = Some(Picture {
                        path,
                        image: Arc::new(img),
                        mask: Arc::new(mask),
                        found,
                    });
                    a.made = None;
                    if let Some(p) = &a.picture {
                        if p.found {
                            ui.set_sensitivity(model::auto_sensitivity(&p.mask));
                        } else {
                            // No subject finder: the whole picture it is.
                            ui.set_cut_out(false);
                        }
                    }
                }
                ui.set_model_ready(found);
                ui.set_model_status(if found {
                    "Subject finder: U²-Net-p, on this computer".into()
                } else {
                    format!("Subject finder unavailable: {note}").into()
                });
                ui.set_has_picture(true);
                a.remake(ui);
            }
            Err(e) => {
                ui.set_busy(false);
                perox_ui::msgbox::error(ui, "Couldn't open the picture", &e);
            }
        },
    );
}

const PICTURES: [(&str, &[&str]); 1] =
    [("Pictures", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])];

impl MainWindowHandlers for App {
    fn open_clicked(&mut self, ui: &MainWindow) {
        if let Some(path) = perox_ui::files::open(ui, "Open a picture", &PICTURES) {
            open_picture(ui, path, self.segmenter.clone());
        }
    }

    fn settings_changed(&mut self, ui: &MainWindow) {
        self.remake(ui);
    }

    fn auto_sensitivity(&mut self, ui: &MainWindow) {
        if let Some(p) = &self.picture {
            ui.set_sensitivity(model::auto_sensitivity(&p.mask));
            self.remake(ui);
        }
    }

    fn palette_picked(&mut self, ui: &MainWindow, index: i32) {
        // Colours only: no new tracing needed.
        ui.set_palette(index);
        self.show(ui);
    }

    fn tones_picked(&mut self, ui: &MainWindow, index: i32) {
        ui.set_tones_index(index);
        self.remake(ui);
    }

    fn grid_picked(&mut self, ui: &MainWindow, index: i32) {
        ui.set_grid(index);
        self.show(ui);
    }

    fn view_picked(&mut self, ui: &MainWindow, index: i32) {
        ui.set_view(index);
        self.show(ui);
    }

    fn export_svg(&mut self, ui: &MainWindow) {
        let Some(svg) = self.svg(ui) else { return };
        let name = self.stem();
        let suffix = if ui.get_grid() == 1 { "-grid" } else { "-pop" };
        if let Some(path) = perox_ui::files::save(
            ui,
            "Export SVG",
            &format!("{name}{suffix}.svg"),
            &[("SVG", &["svg"])],
        ) {
            match std::fs::write(&path, svg) {
                Ok(()) => ui.set_info(format!("Saved {}", path.display()).into()),
                Err(e) => perox_ui::msgbox::error(ui, "Couldn't save", &e.to_string()),
            }
        }
    }

    fn export_stencils(&mut self, ui: &MainWindow) {
        let Some(m) = self.made.clone() else { return };
        let name = self.stem();
        let Some(first) = perox_ui::files::save(
            ui,
            "Export stencils",
            &format!("{name}-stencil-1.svg"),
            &[("SVG", &["svg"])],
        ) else {
            return;
        };
        // The first file is named; the others go beside it, numbered.
        let dir = first.parent().map(PathBuf::from).unwrap_or_default();
        let stem = first
            .file_stem()
            .map(|s| {
                s.to_string_lossy()
                    .trim_end_matches("-1")
                    .trim_end_matches("-stencil")
                    .to_owned()
            })
            .unwrap_or(name);
        let colors = pop::tone_colors(palette(ui), m.levels.tones);
        let n = m.layers.len();
        for (i, l) in m.layers.iter().enumerate() {
            let file = dir.join(format!("{stem}-stencil-{}.svg", i + 1));
            if let Err(e) = std::fs::write(
                &file,
                svg::stencil(&m.levels, l, colors[(l.tone - 1) as usize], i, n),
            ) {
                perox_ui::msgbox::error(ui, "Couldn't save", &e.to_string());
                return;
            }
        }
        ui.set_info(format!("Saved {n} stencils in {}", dir.display()).into());
    }

    fn about_clicked(&mut self, ui: &MainWindow) {
        if let Ok(about) = AboutDialog::new() {
            let _ = about.exec(Some(ui.window()), |_| {});
        }
    }
}

impl App {
    fn stem(&self) -> String {
        self.picture
            .as_ref()
            .and_then(|p| p.path.file_stem())
            .map_or_else(|| "pop".into(), |s| s.to_string_lossy().into_owned())
    }
}

/// Start-up: a picture to open, and `--view original|subject|pop|stencils`,
/// `--palette <n>`, `--tones <2-5>`, `--grid`, `--whole` (no cut-out) (for trying things out and for
/// screenshots).
fn apply_args(ui: &MainWindow, args: &[String]) {
    let mut it = args.iter();
    let mut picture = None;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--view" => {
                let v = match it.next().map(String::as_str) {
                    Some("original") => VIEW_ORIGINAL,
                    Some("subject") => VIEW_SUBJECT,
                    Some("stencils") => VIEW_STENCILS,
                    _ => VIEW_POP,
                };
                ui.set_view(v);
            }
            "--palette" => ui.set_palette(it.next().and_then(|v| v.parse().ok()).unwrap_or(0)),
            "--tones" => {
                ui.set_tones_index(it.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(4) - 2)
            }
            "--grid" => ui.set_grid(1),
            "--whole" => ui.set_cut_out(false),
            p => picture = Some(PathBuf::from(p)),
        }
    }
    if let Some(p) = picture {
        open_picture(ui, p, None);
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    ui.set_palettes(palettes());
    if model::is_present() {
        ui.set_model_ready(true);
        ui.set_model_status("Subject finder: U²-Net-p, on this computer".into());
    }
    let app = ui.connect(App::default());
    APP.with(|a| *a.borrow_mut() = Some(app));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(20), move || {
        if let Some(ui) = weak.upgrade() {
            apply_args(&ui, &args);
        }
    });
    ui.run()
}
