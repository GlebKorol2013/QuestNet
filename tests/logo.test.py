"""Optional asset checks; requires Pillow. Run: python tests/logo.test.py"""
from pathlib import Path
from PIL import Image
root = Path(__file__).resolve().parents[1]
original = Image.open(root/'src-tauri/icons/logo.png').convert('RGBA')
dark = Image.open(root/'src/assets/hero-logo-dark.png').convert('RGBA')
light = Image.open(root/'src/assets/hero-logo-light.png').convert('RGBA')
assert original.size == dark.size == light.size
assert dark.getpixel((0, 0))[3] == light.getpixel((0, 0))[3] == 0
# The enclosed black fill must stay opaque and invert to white for light theme.
assert original.getpixel((500, 500)) == (0, 0, 0, 255)
assert dark.getpixel((500, 500)) == (0, 0, 0, 255)
assert light.getpixel((500, 500)) == (255, 255, 255, 255)
found_red = found_white = False
for src, d, l in zip(original.getdata(), dark.getdata(), light.getdata()):
    if src == (255, 0, 0, 255):
        found_red = True
        assert d == l == (255, 0, 0, 255)
    elif src == (255, 255, 255, 255):
        found_white = True
        assert d == (255, 255, 255, 255) and l == (0, 0, 0, 255)
assert found_red and found_white
icon = Image.open(root/'src-tauri/icons/icon.ico')
for size in icon.ico.sizes():
    img = icon.ico.getimage(size).convert('RGBA')
    assert img.getpixel((0, 0))[3] <= 5, (size, img.getpixel((0, 0)))
    assert img.getpixel((size[0]//2, 0))[3] >= 250
print('Logo assets: transparent background, theme colors and rounded ICO verified')
