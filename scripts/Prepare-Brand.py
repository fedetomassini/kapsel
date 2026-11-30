"""Regenerate app assets from the approved white-on-black original (requires Pillow)."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageOps

root = Path(__file__).resolve().parent.parent
source = root / "assets/branding/original.png"
with Image.open(source) as image:
    luminance = image.convert("L")
    # Remove near-black compression noise while retaining antialiased edges.
    alpha = luminance.point(lambda value: round(max(0, min(255, (value - 8) * 255 / 247))))
    bounds = alpha.point(lambda value: 255 if value > 32 else 0).getbbox()
    if bounds is None:
        raise ValueError("The approved source contains no visible symbol.")
    symbol = Image.new("RGBA", image.size, "white")
    symbol.putalpha(alpha)
    symbol = symbol.crop(bounds)
    symbol = ImageOps.contain(symbol, (864, 864), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", (1024, 1024))
    canvas.alpha_composite(symbol, ((1024 - symbol.width) // 2, (1024 - symbol.height) // 2))
    canvas.save(root / "assets/logo.png")
    sizes = [(size, size) for size in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
    icon = Image.new("RGBA", (1024, 1024))
    ImageDraw.Draw(icon).rounded_rectangle((0, 0, 1023, 1023), radius=200, fill="#181818")
    icon.alpha_composite(canvas)
    icon.save(root / "assets/kapsel.ico", sizes=sizes)
    print(f"Approved symbol bounds: {bounds}; generated transparent PNG and ICO: {sizes}")
