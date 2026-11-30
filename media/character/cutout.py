"""Cuts the character out of anvil-source.png: an RGBA sprite with a clean edge, the
background and its shadow removed. Writes build/anvil-full.png and build/debug-*.png."""
import os
import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
src = np.array(Image.open(f"{HERE}/anvil-source.png").convert("RGB")).astype(np.float32)
h, w, _ = src.shape
r, g, b = src[..., 0], src[..., 1], src[..., 2]
mx, mn = src.max(-1), src.min(-1)
sat = (mx - mn) / np.maximum(mx, 1)
lum = 0.299 * r + 0.587 * g + 0.114 * b

# Background and its shadow: light-ish and unsaturated (greys and grey-blues).
bgish = (lum > 150) & (sat < 0.2)
# Only what's connected to the border is background (the headband is white too).
lab, _ = ndimage.label(bgish)
border = set(np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))) - {0}
bg = np.isin(lab, list(border))
# The watermark sparkle at the bottom right: background too.
bg[int(h * 0.85):, int(w * 0.9):] = True
fg = ~bg
fg = ndimage.binary_fill_holes(fg)
# Keep the biggest piece (the character), drop specks.
lab, n = ndimage.label(fg)
sizes = ndimage.sum(fg, lab, range(1, n + 1))
fg = lab == (1 + int(np.argmax(sizes)))

# Soft edge: the outline is black, so on the anti-aliased rim alpha comes from darkness
# against the background's own brightness.
bg_lum = 236.0
rim = ndimage.binary_dilation(fg, iterations=3) & ~ndimage.binary_erosion(fg, iterations=1)
alpha = fg.astype(np.float32)
dark = np.clip((bg_lum - lum) / (bg_lum - 8), 0, 1)
alpha[rim & bg] = dark[rim & bg]
alpha[rim & fg] = np.maximum(dark[rim & fg], ndimage.binary_erosion(fg, iterations=1)[rim & fg])
rgb = src.copy()
# Rim pixels outside the shape are outline ink: make them black, the alpha does the rest.
edge_out = rim & bg
rgb[edge_out] = 8
ys, xs = np.nonzero(alpha > 0.02)
y0, y1, x0, x1 = ys.min() - 4, ys.max() + 5, xs.min() - 4, xs.max() + 5
out = np.dstack([rgb, alpha * 255]).clip(0, 255).astype(np.uint8)[y0:y1, x0:x1]
Image.fromarray(out).save(f"{HERE}/build/anvil-full.png")
print("crop", (x0, y0, x1, y1), "size", out.shape[1], out.shape[0])
# Check it on a contrasting backdrop.
check = Image.new("RGBA", (out.shape[1], out.shape[0]), (40, 160, 90, 255))
check.alpha_composite(Image.fromarray(out))
check.convert("RGB").save(f"{HERE}/build/debug-cutout.png")
