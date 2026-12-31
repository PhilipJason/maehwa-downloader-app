from pathlib import Path
from PIL import Image

root = Path(__file__).resolve().parent.parent
icons = root / "src-tauri" / "icons"
logo = Image.open(next((root / "로고").glob("*.png"))).convert("RGBA")
icon_path = next((root / "아이콘").glob("*.ico"))
icon = Image.open(icon_path).convert("RGBA")
for name, size in [("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)]:
    icon.resize((size, size), Image.Resampling.LANCZOS).save(icons / name, "PNG")
if icon_path.resolve() != (icons / "icon.ico").resolve():
    (icons / "icon.ico").write_bytes(icon_path.read_bytes())
icon.resize((1024, 1024), Image.Resampling.LANCZOS).save(icons / "icon.icns", "ICNS")
for name in ("StoreLogo", "Square30x30Logo", "Square44x44Logo", "Square71x71Logo", "Square89x89Logo", "Square107x107Logo", "Square142x142Logo", "Square150x150Logo", "Square284x284Logo", "Square310x310Logo"):
    target = icons / (name + ".png")
    if target.exists():
        with Image.open(target) as old:
            size = old.size
        icon.resize(size, Image.Resampling.LANCZOS).save(target, "PNG")
logo.thumbnail((256, 256), Image.Resampling.LANCZOS)
logo.save(root / "src" / "assets" / "maehwa-logo.png", "PNG")
