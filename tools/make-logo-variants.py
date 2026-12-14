"""Rebuild the theme-aware home images and rounded Windows icon.
Requires Pillow, NumPy and SciPy. Not needed for the regular application build.
"""
from pathlib import Path
import numpy as np
from scipy import ndimage
from PIL import Image, ImageChops, ImageDraw

root = Path(__file__).resolve().parents[1]
original = Image.open(root / 'src-tauri/icons/logo.png').convert('RGBA')
width, height = original.size
pixels = np.asarray(original, dtype=np.uint8)
rgb = pixels[:, :, :3].astype(np.int16)
intensity = rgb.max(axis=2)
# Only the near-black background connected to the canvas edge is removed.
background = intensity < 16
seeds = np.zeros(background.shape, dtype=bool)
seeds[0, :] = seeds[-1, :] = True
seeds[:, 0] = seeds[:, -1] = True
outside = ndimage.binary_propagation(seeds & background, mask=background)
# Isolate antialiased outer edges and unmatte them against the original black.
edge = ndimage.binary_dilation(outside, iterations=2) & ~outside & (intensity < 255)
a = np.full(intensity.shape, 255, dtype=np.uint8)
a[outside] = 0
a[edge] = intensity[edge]
dark_rgb = rgb.copy()
light_rgb = np.stack((255-rgb[:,:,1], 255-rgb[:,:,0], 255-rgb[:,:,0]), axis=2)
for c in range(3):
    unmatte = np.minimum(255, (rgb[:,:,c].astype(np.int32)*255 + np.maximum(intensity,1)//2)//np.maximum(intensity,1))
    dark_rgb[:,:,c][edge] = unmatte[edge]
# Edge artwork: grey/white becomes black, red remains red.
light_rgb[:,:,0][edge] = np.minimum(255, ((rgb[:,:,0]-rgb[:,:,2]).astype(np.int32)*255 + np.maximum(intensity,1)//2)//np.maximum(intensity,1))[edge]
light_rgb[:,:,1][edge] = 0
light_rgb[:,:,2][edge] = 0
assets = root / 'src/assets'
assets.mkdir(parents=True, exist_ok=True)
for name, color in [('dark', dark_rgb), ('light', light_rgb)]:
    out = np.dstack((color.clip(0,255).astype(np.uint8), a))
    Image.fromarray(out, 'RGBA').save(assets / f'hero-logo-{name}.png', optimize=True)
# Keep the icon's entire original black background, except the rounded corners.
scale = 4
mask = Image.new('L', (width*scale, height*scale), 0)
ImageDraw.Draw(mask).rounded_rectangle((0, 0, width*scale-1, height*scale-1), radius=round(width*0.29*scale), fill=255)
mask = mask.resize((width, height), Image.Resampling.LANCZOS)
rounded = original.copy()
rounded.putalpha(ImageChops.multiply(original.getchannel('A'), mask))
rounded.save(root / 'src-tauri/icons/logo-rounded.png', optimize=True)
print('Готово. Затем выполните: cargo tauri icon src-tauri/icons/logo-rounded.png')
