#!/bin/sh
# A full-height picture of the website's download page, for the videos' "download it"
# moments: media/build/download-page.png (2x, cropped to its content).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
PROFILE=$(mktemp -d)
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --disable-gpu --hide-scrollbars \
  --user-data-dir="$PROFILE" --blink-settings=preferredColorScheme=0 --force-device-scale-factor=2 \
  --virtual-time-budget=5000 --window-size=1280,2400 --screenshot="$HERE/build/download-full.png" \
  "https://deveshrai.github.io/perox-tools/download/" >/dev/null 2>&1
rm -rf "$PROFILE"
"${PYTHON:-python3}" - "$HERE/build/download-full.png" "$HERE/build/download-page.png" <<'PY'
import sys
import numpy as np
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
a = np.array(im.convert("L"))
last = int(np.where(a.std(1) > 3)[0].max()) + 60
im.crop((0, 0, im.width, min(last, im.height))).save(sys.argv[2])
print(sys.argv[2], im.width, last)
PY
