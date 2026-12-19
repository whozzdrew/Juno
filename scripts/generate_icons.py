"""Generate Juno macOS/Tauri icons, tray template icons, and UI mascot assets.

Reads docs/assets/juno-mascot.png (matte-black 6-lobe cloud with tilted white pill eyes
on a white background) and produces:
  - src-tauri/icons/: icon.png (512), 32x32.png, 64x64.png, 128x128.png,
    128x128@2x.png (256), icon.icns (multi-res PNG-chunk ICNS), icon.ico,
    tray-template.png (22x22 monochrome white + eye cutouts),
    tray-template@2x.png (44x44 monochrome white + eye cutouts)
  - src/assets/: juno-mascot.png (transparent exterior, original black cloud + white eyes),
    juno-mascot-light.png (transparent exterior, warm ivory cloud + transparent eye cutouts)
"""

from __future__ import annotations

import struct
from collections import deque
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SRC_MASCOT = ROOT / "docs" / "assets" / "juno-mascot.png"
TAURI_ICONS = ROOT / "src-tauri" / "icons"
UI_ASSETS = ROOT / "src" / "assets"


def flood_fill_exterior(img: Image.Image, threshold: int = 232) -> tuple[list[list[bool]], int, int]:
    """BFS flood-fill from image border over near-white pixels to isolate exterior background."""
    rgba = img.convert("RGBA")
    w, h = rgba.size
    pixels = rgba.load()
    assert pixels is not None

    visited = [[False] * w for _ in range(h)]
    q: deque[tuple[int, int]] = deque()

    def is_bg(x: int, y: int) -> bool:
        r, g, b, _ = pixels[x, y]
        return r >= threshold and g >= threshold and b >= threshold

    for x in range(w):
        for y in (0, h - 1):
            if not visited[y][x] and is_bg(x, y):
                visited[y][x] = True
                q.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if not visited[y][x] and is_bg(x, y):
                visited[y][x] = True
                q.append((x, y))

    while q:
        cx, cy = q.popleft()
        for nx, ny in ((cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)):
            if 0 <= nx < w and 0 <= ny < h and not visited[ny][nx] and is_bg(nx, ny):
                visited[ny][nx] = True
                q.append((nx, ny))

    return visited, w, h


def build_transparent_mascot(src: Image.Image, exterior: list[list[bool]]) -> Image.Image:
    """Create RGBA mascot preserving matte-black 3D shading and white pill eyes with clean anti-aliased edge."""
    rgba = src.convert("RGBA")
    w, h = rgba.size
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    sp = rgba.load()
    dp = out.load()
    assert sp is not None and dp is not None

    for y in range(h):
        row = exterior[y]
        for x in range(w):
            if row[x]:
                dp[x, y] = (0, 0, 0, 0)
            else:
                r, g, b, _ = sp[x, y]
                # Soften near-white fringe pixels touching the exterior background.
                touches_ext = False
                for nx, ny in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)):
                    if 0 <= nx < w and 0 <= ny < h and exterior[ny][nx]:
                        touches_ext = True
                        break
                if touches_ext:
                    lum = (r + g + b) / 3.0
                    # Map luminance 30..240 -> alpha 255..0 for crisp dark cloud halo removal.
                    alpha = int(max(0.0, min(255.0, (240.0 - lum) / 210.0 * 255.0)))
                    dp[x, y] = (min(r, 26), min(g, 26), min(b, 28), alpha)
                else:
                    dp[x, y] = (r, g, b, 255)

    # Second-pass edge cleanup for 2px white halo.
    dp2 = out.copy().load()
    assert dp2 is not None
    for y in range(1, h - 1):
        for x in range(1, w - 1):
            if not exterior[y][x]:
                r, g, b, a = dp2[x, y]
                if a == 255:
                    lum = (r + g + b) / 3.0
                    if lum > 160:
                        near_trans = any(
                            dp2[nx, ny][3] < 128
                            for nx, ny in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1))
                        )
                        if near_trans:
                            alpha = int(max(0.0, min(255.0, (245.0 - lum) / 140.0 * 255.0)))
                            dp[x, y] = (20, 20, 22, alpha)

    bbox = out.getbbox()
    assert bbox is not None
    pad = 16
    cx0 = max(0, bbox[0] - pad)
    cy0 = max(0, bbox[1] - pad)
    cx1 = min(w, bbox[2] + pad)
    cy1 = min(h, bbox[3] + pad)
    cropped = out.crop((cx0, cy0, cx1, cy1))

    # Fit centered inside a clean square canvas.
    side = max(cropped.size)
    square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    square.paste(cropped, ((side - cropped.width) // 2, (side - cropped.height) // 2))
    return square


def build_silhouette_mask(src: Image.Image, exterior: list[list[bool]]) -> Image.Image:
    """Create high-res grayscale alpha mask of the cloud silhouette with transparent eye cutouts."""
    rgba = src.convert("RGBA")
    w, h = rgba.size
    sp = rgba.load()
    assert sp is not None

    mask = Image.new("L", (w, h), 0)
    mp = mask.load()
    assert mp is not None

    for y in range(h):
        row = exterior[y]
        for x in range(w):
            if row[x]:
                mp[x, y] = 0
            else:
                r, g, b, _ = sp[x, y]
                lum = (r + g + b) / 3.0
                # Cloud body is very dark (< 80); interior white pill eyes are bright (> 200).
                val = int(max(0.0, min(255.0, (215.0 - lum) / 145.0 * 255.0)))
                mp[x, y] = val

    bbox = mask.getbbox()
    assert bbox is not None
    pad = 24
    cropped = mask.crop(
        (max(0, bbox[0] - pad), max(0, bbox[1] - pad), min(w, bbox[2] + pad), min(h, bbox[3] + pad))
    )
    side = max(cropped.size)
    square = Image.new("L", (side, side), 0)
    square.paste(cropped, ((side - cropped.width) // 2, (side - cropped.height) // 2))
    return square


def build_squircle_app_icon(mascot: Image.Image, size: int = 1024) -> Image.Image:
    """Render macOS HIG-proportioned rounded-squircle icon on warm alabaster #F7F6F2."""
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))

    # macOS Big Sur–Tahoe icon grid: ~824/1024 body centered with subtle drop shadow.
    inset = int(size * 0.0975)
    rect_size = size - 2 * inset
    radius = int(rect_size * 0.2237)

    # Subtle ambient drop shadow matching macOS dock icons.
    shadow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shadow)
    sd.rounded_rectangle(
        (inset, inset + int(size * 0.014), inset + rect_size, inset + rect_size + int(size * 0.014)),
        radius=radius,
        fill=(0, 0, 0, 56),
    )
    shadow = shadow.filter(ImageFilter.GaussianBlur(radius=size * 0.022))
    canvas.alpha_composite(shadow)

    # Render squircle body at 2x for razor-sharp anti-aliased border curves.
    ss = size * 2
    s_inset = int(ss * 0.0975)
    s_rect = ss - 2 * s_inset
    s_radius = int(s_rect * 0.2237)
    body_ss = Image.new("RGBA", (ss, ss), (0, 0, 0, 0))
    bd = ImageDraw.Draw(body_ss)
    bd.rounded_rectangle(
        (s_inset, s_inset, s_inset + s_rect, s_inset + s_rect),
        radius=s_radius,
        fill=(247, 246, 242, 255),
        outline=(226, 222, 213, 255),
        width=max(2, ss // 256),
    )
    body = body_ss.resize((size, size), Image.Resampling.LANCZOS)

    # Place mascot generously inside the squircle (~78% of body width).
    mascot_size = int(rect_size * 0.78)
    m_resized = mascot.resize((mascot_size, mascot_size), Image.Resampling.LANCZOS)
    mx = (size - mascot_size) // 2
    my = (size - mascot_size) // 2 - int(size * 0.004)
    body.alpha_composite(m_resized, (mx, my))

    canvas.alpha_composite(body)
    return canvas


def png_bytes(img: Image.Image) -> bytes:
    import io

    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def write_icns(master: Image.Image, out_path: Path) -> None:
    """Write a valid multi-resolution Apple ICNS file containing PNG icon chunks."""
    # Standard macOS PNG-encoded ICNS OSTypes.
    entries = [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"icp6", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
        (b"ic11", 32),   # 16x16@2x
        (b"ic12", 64),   # 32x32@2x
        (b"ic13", 256),  # 128x128@2x
        (b"ic14", 512),  # 256x256@2x
    ]
    chunks: list[bytes] = []
    for ostype, dim in entries:
        resized = master.resize((dim, dim), Image.Resampling.LANCZOS)
        data = png_bytes(resized)
        chunks.append(ostype + struct.pack(">I", 8 + len(data)) + data)

    body = b"".join(chunks)
    header = b"icns" + struct.pack(">I", 8 + len(body))
    out_path.write_bytes(header + body)


def main() -> None:
    if not SRC_MASCOT.exists():
        raise FileNotFoundError(f"Missing source mascot: {SRC_MASCOT}")

    TAURI_ICONS.mkdir(parents=True, exist_ok=True)
    UI_ASSETS.mkdir(parents=True, exist_ok=True)

    src = Image.open(SRC_MASCOT).convert("RGBA")
    exterior, _, _ = flood_fill_exterior(src, threshold=232)

    mascot = build_transparent_mascot(src, exterior)
    mascot_512 = mascot.resize((512, 512), Image.Resampling.LANCZOS)
    mascot_512.save(UI_ASSETS / "juno-mascot.png", format="PNG", optimize=True)

    mask = build_silhouette_mask(src, exterior)

    # Warm ivory monochrome variant for dark surfaces (transparent eye cutouts, zero RGB ringing).
    mask_512 = mask.resize((512, 512), Image.Resampling.LANCZOS)
    ivory = Image.new("RGBA", (512, 512), (242, 239, 233, 255))
    ivory.putalpha(mask_512)
    ivory.save(UI_ASSETS / "juno-mascot-light.png", format="PNG", optimize=True)

    # App icon master + Tauri PNG set.
    master = build_squircle_app_icon(mascot, size=1024)
    master.resize((512, 512), Image.Resampling.LANCZOS).save(TAURI_ICONS / "icon.png", format="PNG", optimize=True)
    master.resize((32, 32), Image.Resampling.LANCZOS).save(TAURI_ICONS / "32x32.png", format="PNG", optimize=True)
    master.resize((64, 64), Image.Resampling.LANCZOS).save(TAURI_ICONS / "64x64.png", format="PNG", optimize=True)
    master.resize((128, 128), Image.Resampling.LANCZOS).save(TAURI_ICONS / "128x128.png", format="PNG", optimize=True)
    master.resize((256, 256), Image.Resampling.LANCZOS).save(TAURI_ICONS / "128x128@2x.png", format="PNG", optimize=True)

    # Apple ICNS and fallback ICO.
    write_icns(master, TAURI_ICONS / "icon.icns")
    master.save(
        TAURI_ICONS / "icon.ico",
        format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )

    # Monochrome white template icons for macOS menu bar (icon_as_template(true)).
    for dim, name in ((22, "tray-template.png"), (44, "tray-template@2x.png")):
        canvas = Image.new("RGBA", (dim, dim), (0, 0, 0, 0))
        inner = int(round(dim * 0.90))
        alpha_scaled = mask.resize((inner, inner), Image.Resampling.LANCZOS)
        white = Image.new("RGBA", (inner, inner), (255, 255, 255, 255))
        white.putalpha(alpha_scaled)
        canvas.paste(white, ((dim - inner) // 2, (dim - inner) // 2))
        canvas.save(TAURI_ICONS / name, format="PNG", optimize=True)

    print("Generated Juno icons and mascot assets successfully.")


if __name__ == "__main__":
    main()
