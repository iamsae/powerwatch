"""Generate the app icons (png, ico, icns source) with Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw

out = Path(__file__).resolve().parent.parent / "assets"
out.mkdir(exist_ok=True)

def draw(size: int) -> Image.Image:
    s = size * 4  # supersample for smooth edges
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((s*0.04, s*0.04, s*0.96, s*0.96), radius=s*0.22, fill=(32, 32, 32, 255))
    # battery body + terminal
    d.rounded_rectangle((s*0.18, s*0.32, s*0.78, s*0.68), radius=s*0.06, outline=(76, 194, 255, 255), width=int(s*0.04))
    d.rounded_rectangle((s*0.79, s*0.43, s*0.85, s*0.57), radius=s*0.02, fill=(76, 194, 255, 255))
    # bolt
    d.polygon([(s*0.50, s*0.37), (s*0.38, s*0.52), (s*0.47, s*0.52), (s*0.43, s*0.64),
               (s*0.60, s*0.46), (s*0.51, s*0.46)], fill=(76, 194, 255, 255))
    return img.resize((size, size), Image.LANCZOS)

big = draw(1024)
big.save(out / "powerwatch.png")
draw(256).save(out / "powerwatch.ico", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
try:
    big.save(out / "powerwatch.icns")
except Exception as e:  # Pillow can write icns on all platforms; ignore if unavailable
    print("icns skipped:", e)
print("icons written to", out)
