# Photo Organizer

A PeroxIDE showcase sample: the photos in your folders as one library, by month, however many there are. It never changes a photo: favourites, albums and turns are kept by the app. It's responsive: a sidebar and a wide grid on a desktop, tabs and three columns on a phone.

![The library](docs/library.png)

- **The library**: every photo in your folders and the folders inside them (JPEG, PNG, WebP, GIF, TIFF, BMP), newest first, under a heading per month. The grid's columns follow the window's width. Thumbnails are made on worker threads, cached on disk, and only the rows near the screen keep their pictures in memory, so a library of tens of thousands scrolls the same as one of thirty. A second start reads only new or changed files.
- **The viewer**: the photo at full size, upright by its EXIF orientation. Arrow keys, Escape, `f` (favourite) and `i` (details) work, and so do taps on the sides. The details show when it was taken, the camera and lens, the exposure, the size, the place (open it on a map), the albums it's in and the file. Show it in its folder or open it in another app.
- **Favourites and albums**: add one photo from the viewer, or pick several in the library (*Select*) and add them at once. An album opens like the library; take photos out of it the same way.
- **Turn** a photo a quarter at a time; the file stays as it was.
- **Duplicates**: finds files that are the same photo, byte for byte, wherever they are. The original is kept; the others go to the trash unless you tick them.
- **Import** from a camera's card or a phone's folder: copies the new photos into your first folder, in `year/month` folders, and skips the ones you already have.
- **Delete** moves a photo to a `.trash` folder inside its library folder, which the library doesn't show and your file manager does. It asks twice.
- **Sample photos**: on first start, 30 photos the app makes itself, with EXIF (cameras, exposures, some with places), a few favourites and an album.

| | |
|---|---|
| ![The viewer](docs/viewer.png) | ![Albums](docs/albums.png) |
| ![Duplicates](docs/duplicates.png) | ![Settings](docs/settings.png) |

On a phone:

| | | |
|---|---|---|
| ![Library](docs/phone-library.png) | ![Details](docs/phone-details.png) | ![Albums](docs/phone-albums.png) |

## Run it

```
cargo run -p photo-organizer
```

Or open the folder in PeroxIDE and press Run. Options for screenshots and tests:
- `--page albums|duplicates|settings` opens on a page.
- `--album 2` opens an album (1 is Favourites).
- `--view 3` opens the third photo; add `--details 1` for its details on a phone.
- `--dups 1` looks for copies.
- `--size 390x844` sets the window's size.

## What it doesn't do

- HEIC (iPhone) photos aren't read: the `image` crate has no HEIC decoder that builds everywhere without C libraries. Phones can save as JPEG, and photos exported or imported to a computer usually are.
- Videos aren't shown.
- Places are shown as coordinates with a link to OpenStreetMap, not as names.

## Files

- `src/library.rs`: finding photos, reading their EXIF, the cache, finding copies.
- `src/thumbs.rs`: thumbnails and full pictures on worker threads, upright.
- `src/store.rs`: folders, favourites, albums and turns; the trash.
- `src/sample.rs`: the sample photos, with EXIF written by hand.
- `src/main.rs`: the window's handlers, the grid that only fills what's on screen.
- `ui/`: the window and its parts, made in the form designer.

Data is kept in the system's app data folder, under `Photo Organizer`.
