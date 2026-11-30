"""A sheet of poses, to check the drawing."""
import time
from PIL import Image
from anvil import Anvil, Pose

a = Anvil(height=420)
poses = [
    ("rest", Pose()),
    ("talk open", Pose(mouth=0.8)),
    ("talk oh", Pose(mouth=0.7, round=1.0)),
    ("half", Pose(mouth=0.3, look=(0.6, -0.3))),
    ("blink", Pose(blink=1.0)),
    ("happy", Pose(happy_eyes=1.0, mouth=0.5)),
    ("point right", Pose(pointing=1.0, point=(600, -150), look=(1, -0.2), lean=3)),
    ("point up", Pose(pointing=1.0, point=(300, -700), look=(0.5, -1), mouth=0.4)),
    ("wave", Pose(wave=1.0, t=0.3, mouth=0.6)),
    ("hop", Pose(hop=0.15, squash=-0.6)),
]
cells = []
t = time.time()
for name, p in poses:
    img, foot = a.frame(p)
    cells.append(img)
print(f"{(time.time() - t) / len(poses) * 1000:.0f} ms a frame, size {cells[0].size}")
w, h = cells[0].size
sheet = Image.new("RGBA", (w * 5, h * 2), (236, 238, 242, 255))
for i, c in enumerate(cells):
    sheet.alpha_composite(c, ((i % 5) * w, (i // 5) * h))
sheet.convert("RGB").save("build/debug-poses.png")
