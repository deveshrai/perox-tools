"""Makes the rig from build/anvil-full.png: the body with its face painted out
(build/body.png), and where the eyes and mouth were (build/rig.json), for animate.py to
draw them live. Each feature is filled by a smooth colour surface fitted to the body round
it, so the fill matches the body's gradient."""
import json, os
import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
im = np.array(Image.open(f"{HERE}/build/anvil-full.png")).astype(np.float32)
rgb, a = im[..., :3], im[..., 3]
h, w = a.shape
lum = rgb @ np.array([0.299, 0.587, 0.114])
inside = ndimage.binary_erosion(a > 250, iterations=30)

# Face features: dark pieces well inside the body (not the outline).
dark = (lum < 90) & inside
lab, n = ndimage.label(dark)
feats = []
for i in range(1, n + 1):
    ys, xs = np.nonzero(lab == i)
    if len(ys) < 150:
        continue
    feats.append(dict(x0=int(xs.min()), x1=int(xs.max()), y0=int(ys.min()), y1=int(ys.max()), n=len(ys)))
feats.sort(key=lambda f: -f["n"])
print("dark pieces:", [(f["x0"], f["y0"], f["x1"], f["y1"], f["n"]) for f in feats[:8]])

# The two eyes and the mouth: the dark pieces in the face's box.
face = [f for f in feats if 520 < (f["x0"] + f["x1"]) / 2 < 1120 and 330 < (f["y0"] + f["y1"]) / 2 < 720 and f["n"] < 30000]
face.sort(key=lambda f: (f["y0"] > 560, f["x0"]))
left_eye, right_eye, mouth = face[0], face[1], face[2]
print("eyes", left_eye, right_eye, "mouth", mouth)

yy, xx = np.mgrid[0:h, 0:w]
body = rgb.copy()


holes = np.zeros((h, w), bool)


def hole(box, pad, down):
    """Marks the box (padded, longer downwards for the pink lines under it) as a rounded
    square to paint over; returns where the feature was."""
    x0, y0, x1, y1 = box["x0"] - pad, box["y0"] - pad, box["x1"] + pad, box["y1"] + pad + down
    cx, cy, rx, ry = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2
    holes[(np.abs((xx - cx) / rx) ** 4 + np.abs((yy - cy) / ry) ** 4) <= 1.0] = True
    return dict(cx=float((box["x0"] + box["x1"]) / 2), cy=float((box["y0"] + box["y1"]) / 2),
                w=float(box["x1"] - box["x0"]), h=float(box["y1"] - box["y0"]))


def paint():
    """One smooth (cubic) colour surface over the whole face, fitted to the body round
    the features, painted into them with a wide soft edge."""
    near = ndimage.distance_transform_edt(~holes)
    sat = (rgb.max(-1) - rgb.min(-1)) / np.maximum(rgb.max(-1), 1)
    fit = (near > 6) & (near < 130) & inside & (sat > 0.35) & (lum > 70) & (lum < 200)
    ys, xs = np.nonzero(holes | fit)
    cx, cy, sx, sy = xs.mean(), ys.mean(), xs.std(), ys.std()
    def terms(x, y):
        x, y = (x - cx) / sx, (y - cy) / sy
        return np.stack([x ** i * y ** j for i in range(4) for j in range(4 - i)], -1)
    area = near < 30
    A = terms(xx[fit], yy[fit])
    for c in range(3):
        coef, *_ = np.linalg.lstsq(A, rgb[..., c][fit], rcond=None)
        val = terms(xx[area], yy[area]) @ coef
        k = np.clip(1 - near[area] / 30, 0, 1)  # 1 in the hole, fading out over 30 px
        body[..., c][area] = val * k + rgb[..., c][area] * (1 - k)


rig = {
    "size": [w, h],
    "left_eye": hole(left_eye, 20, 22),
    "right_eye": hole(right_eye, 20, 22),
    "mouth": hole(mouth, 24, 26),
}
paint()
out = np.dstack([body, a]).clip(0, 255).astype(np.uint8)
Image.fromarray(out).save(f"{HERE}/build/body.png")
json.dump(rig, open(f"{HERE}/build/rig.json", "w"), indent=1)
check = Image.new("RGBA", (w, h), (40, 160, 90, 255))
check.alpha_composite(Image.fromarray(out))
check.convert("RGB").crop((450, 250, 1200, 800)).save(f"{HERE}/build/debug-face.png")
print(json.dumps(rig))

# The small arm on the viewer's right goes: animate.py draws a live one behind the body
# (resting as this one did, or pointing). Right of the body's outline in its rows, all
# becomes transparent; the outline itself (about 30 px thick) stays.
body_a = np.array(Image.open(f"{HERE}/build/body.png"))
alpha = body_a[..., 3].copy()
L = body_a[..., :3].astype(np.float32) @ np.array([0.299, 0.587, 0.114])
# Redraw the outline there as a band of even width outward from the body's (smooth)
# inner edge: the body's red, found as the non-dark area joined to its middle.
x0, x1, y0, y1 = 1040, 1260, 590, 910
lab, _ = ndimage.label((L > 60) & (alpha > 200))
interior = lab == lab[700, 900]
win = np.zeros_like(interior)
win[y0:y1, x0:x1] = True
dist = ndimage.distance_transform_edt(~interior)
# The outline's own width, measured just above the window where it's untouched.
T = 27.0
band = win & ~interior
cov = np.clip(T + 0.5 - dist, 0, 1)
alpha = alpha.astype(np.float32)
alpha[band] = cov[band] * 255
body_a[..., :3][band] = 0
# Blend the window's top and bottom rows into the original over 12 px.
orig = np.array(Image.open(f"{HERE}/build/body.png"))[..., 3].astype(np.float32)
for i in range(12):
    k = i / 12
    for y in (y0 + i, y1 - 1 - i):
        alpha[y, x0:x1] = alpha[y, x0:x1] * k + orig[y, x0:x1] * (1 - k)
alpha = alpha.clip(0, 255).astype(np.uint8)
body_a[..., 3] = alpha
Image.fromarray(body_a).save(f"{HERE}/build/body.png")
# The live arm's shoulder: on the outline, where the old arm joined.
rig["shoulder"] = [1118.0, 700.0]
rig["arm_colors"] = {"fill": [150, 44, 74], "shade": [118, 33, 58], "light": [196, 84, 116]}
rig["outline"] = 30
json.dump(rig, open(f"{HERE}/build/rig.json", "w"), indent=1)
check = Image.new("RGBA", (w, h), (40, 160, 90, 255))
check.alpha_composite(Image.fromarray(body_a))
check.convert("RGB").resize((w // 2, h // 2)).save(f"{HERE}/build/debug-body.png")

# The artist's stub arm (the small one on the viewer's right), cut out on its own with a
# full outline, so animate can swing it from its shoulder. Drawn behind the body.
src = np.array(Image.open(f"{HERE}/build/anvil-full.png")).astype(np.float32)
srgb, sa = src[..., :3], src[..., 3]
sL = srgb @ np.array([0.299, 0.587, 0.114])
lab, _ = ndimage.label((sL > 60) & (sa > 200))
win = np.zeros((h, w), bool)
win[590:910, 1040:1260] = True
pieces = [i for i in np.unique(lab[win]) if i and i != lab[700, 900] and (lab == i).sum() > 1000]
stub = np.isin(lab, pieces)
dist = ndimage.distance_transform_edt(~stub)
T = 27.0
cov = np.clip(T + 0.5 - dist, 0, 1)
ys, xs = np.nonzero(cov > 0)
x0, y0, x1, y1 = xs.min() - 2, ys.min() - 2, xs.max() + 3, ys.max() + 3
sprite = np.zeros((y1 - y0, x1 - x0, 4), np.float32)
sub_rgb = srgb[y0:y1, x0:x1]
inside = stub[y0:y1, x0:x1]
sprite[..., :3] = np.where(inside[..., None], sub_rgb, 0)
sprite[..., 3] = np.where(inside, 255, cov[y0:y1, x0:x1] * 255)
Image.fromarray(sprite.clip(0, 255).astype(np.uint8)).save(f"{HERE}/build/arm-stub.png")
iy, ix = np.nonzero(stub)
# The shoulder: the middle of where it meets the body (its left side); the tip: the
# point of it furthest from there.
near = ix < ix.min() + 14
pivot = [float(ix[near].mean()), float(iy[near].mean())]
far = np.argmax((ix - pivot[0]) ** 2 + (iy - pivot[1]) ** 2)
rig["stub"] = {"origin": [int(x0), int(y0)], "pivot": pivot, "tip": [float(ix[far]), float(iy[far])]}
rig["dots"] = [[434, 208, [254, 85, 88]], [518, 196, [254, 203, 60]], [602, 187, [51, 204, 88]]]
json.dump(rig, open(f"{HERE}/build/rig.json", "w"), indent=1)
print("stub", rig["stub"])
