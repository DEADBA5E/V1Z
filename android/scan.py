# /// script
# dependencies = ["numpy", "opencv-python-headless"]
# ///
import sys
import cv2
import numpy as np

folder = out = sys.argv[1]
load = lambda i: cv2.imread(f"{folder}/p{i:02d}.jpg")
white, black = load(0), load(1)
gray = lambda im: im.astype(np.float32).max(axis=2)
lit = gray(white) - gray(black)

def axis(first):
    value = np.zeros(lit.shape, np.int32)
    last = np.zeros(lit.shape, np.int32)
    sure = lit > 12
    for bit in range(9):
        d = gray(load(first + bit * 2)) - gray(load(first + bit * 2 + 1))
        last ^= (d > 0).astype(np.int32)
        value = value * 2 + last
        if bit < 7:
            sure &= np.abs(d) > np.maximum(4, lit * 0.1)
    return value * 4 + 2, sure

x, sx = axis(2)
y, sy = axis(20)
ok = sx & sy & (x < 1920) & (y < 1080)
cy, cx = np.nonzero(ok)
px, py = x[ok], y[ok]

CELL = 8
w, h = 1920 // CELL, 1080 // CELL
index = (py // CELL) * w + px // CELL
count = np.bincount(index, minlength=w * h).astype(np.float32)
mapx = np.bincount(index, cx, w * h) / np.maximum(count, 1)
mapy = np.bincount(index, cy, w * h) / np.maximum(count, 1)
have = (count >= 3).reshape(h, w)
mapx, mapy = (cv2.medianBlur(m.reshape(h, w).astype(np.float32), 3) for m in (mapx, mapy))
hole = (~have).astype(np.uint8)
def fill(m):
    weight = have.astype(np.float32)
    total = np.where(have, m, 0).astype(np.float32)
    result, got = np.where(have, m, 0), have.copy()
    for k in (3, 7, 15, 31, 63, 127, 255):
        a, b = cv2.blur(total, (k, k)), cv2.blur(weight, (k, k))
        new = ~got & (b > 1e-3)
        result[new] = (a / np.maximum(b, 1e-6))[new]
        got |= new
    return result.astype(np.float32)
mapx, mapy = (cv2.resize(fill(m), (1920, 1080), interpolation=cv2.INTER_LINEAR) for m in (mapx, mapy))
seen = cv2.remap(white, mapx, mapy, cv2.INTER_LINEAR)
cv2.imwrite(f"{out}/projector-view.png", seen)
cv2.imwrite(f"{out}/coverage.png", cv2.resize(have.astype(np.uint8) * 255, (1920, 1080), interpolation=cv2.INTER_NEAREST))
np.savez_compressed(f"{out}/map.npz", mapx=mapx, mapy=mapy, have=have, cx=cx, cy=cy, px=px, py=py, lit=lit)
print("decoded", int(ok.sum()), "camera pixels; cells covered", f"{have.mean():.0%}")
