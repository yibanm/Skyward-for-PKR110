from __future__ import annotations

from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps
import math

ROOT = Path(__file__).resolve().parent
UI = ROOT / "ui"
OUT = ROOT / "posters"
OUT.mkdir(parents=True, exist_ok=True)
W, H = 2160, 2880
PAN_W = W * 3
SCALE = 4
SM_W, SM_H = PAN_W // SCALE, H // SCALE

FONT_REG = Path(r"C:\Windows\Fonts\msyh.ttc")
FONT_BOLD = Path(r"C:\Windows\Fonts\msyhbd.ttc")
BLUE = (63, 119, 246)
NAVY = (22, 39, 71)
INK = (28, 43, 67)
MUTED = (88, 105, 132)
WHITE = (255, 255, 255)
LANCZOS = getattr(getattr(Image, "Resampling", Image), "LANCZOS")


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONT_BOLD if bold else FONT_REG), size=size)


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def background() -> Image.Image:
    stops = [
        (0.0, (248, 245, 255)),
        (0.36, (238, 244, 255)),
        (0.68, (246, 248, 255)),
        (1.0, (231, 244, 255)),
    ]
    small = Image.new("RGB", (SM_W, SM_H))
    px = small.load()
    for x in range(SM_W):
        t = x / max(1, SM_W - 1)
        k = next(i for i in range(len(stops) - 1) if stops[i][0] <= t <= stops[i + 1][0])
        p0, c0 = stops[k]
        p1, c1 = stops[k + 1]
        col = mix(c0, c1, (t - p0) / (p1 - p0))
        for y in range(SM_H):
            lift = 0.07 * (y / (SM_H - 1))
            px[x, y] = mix(col, (255, 255, 255), lift)

    glows = Image.new("L", (SM_W, SM_H), 0)
    gd = ImageDraw.Draw(glows)
    for x, y, r, a in [
        (SM_W * 0.13, SM_H * 0.12, 190, 75),
        (SM_W * 0.34, SM_H * 0.76, 225, 66),
        (SM_W * 0.57, SM_H * 0.17, 220, 54),
        (SM_W * 0.81, SM_H * 0.73, 230, 74),
        (SM_W * 0.98, SM_H * 0.22, 165, 55),
    ]:
        gd.ellipse((x-r, y-r, x+r, y+r), fill=a)
    glows = glows.filter(ImageFilter.GaussianBlur(95))
    tint = Image.new("RGB", (SM_W, SM_H), (194, 211, 255))
    small = Image.composite(tint, small, glows)
    return small.resize((PAN_W, H), LANCZOS).convert("RGBA")


def draw_text(draw: ImageDraw.ImageDraw, xy, text: str, size: int, fill=INK,
              bold=False, spacing: int | None = None, anchor=None):
    f = font(size, bold)
    draw.multiline_text(xy, text, font=f, fill=fill,
                        spacing=spacing if spacing is not None else int(size * 0.32),
                        anchor=anchor, stroke_width=0)


def pill(draw: ImageDraw.ImageDraw, xy, label: str, size=38, fill=(255,255,255,225),
         color=BLUE, outline=(210,222,249,255), pad_x=28, pad_y=16):
    f = font(size, True)
    bbox = draw.textbbox((0, 0), label, font=f)
    width = bbox[2] - bbox[0] + pad_x * 2
    height = bbox[3] - bbox[1] + pad_y * 2
    x, y = xy
    draw.rounded_rectangle((x, y, x + width, y + height), radius=height // 2,
                           fill=fill, outline=outline, width=2)
    draw.text((x + pad_x, y + pad_y - bbox[1]), label, font=f, fill=color)
    return width, height


def section_header(im: Image.Image, index: int, title: str, x: int, total: int = 3):
    d = ImageDraw.Draw(im)
    draw_text(d, (x + 128, 101), "SKYWARD RECOVERY", 38, NAVY, True)
    draw_text(d, (x + 128, 146), "FOR ONEPLUS ACE 5 PRO", 23, MUTED, True)
    pill(d, (x + 1660, 100), f"{index:02d} / {total:02d}", 30,
         fill=(255,255,255,180), color=MUTED, outline=(220,227,242,220), pad_x=22, pad_y=13)
    d.line((x + 128, 205, x + 2032, 205), fill=(255,255,255,210), width=3)


def glass_panel(im: Image.Image, box, radius=42, fill=(255,255,255,214), outline=(255,255,255,240)):
    x0, y0, x1, y1 = box
    shadow = Image.new("RGBA", im.size, (0, 0, 0, 0))
    sd = ImageDraw.Draw(shadow)
    sd.rounded_rectangle((x0+8, y0+18, x1+8, y1+18), radius=radius, fill=(48,67,104,33))
    shadow = shadow.filter(ImageFilter.GaussianBlur(24))
    im.alpha_composite(shadow)
    d = ImageDraw.Draw(im)
    d.rounded_rectangle(box, radius=radius, fill=fill, outline=outline, width=3)


def load_ui(name: str) -> Image.Image:
    path = UI / name
    if not path.exists():
        raise FileNotFoundError(f"Missing real UI preview: {path}")
    return Image.open(path).convert("RGB")


def device(im: Image.Image, screen: Image.Image, x: int, y: int, width: int, height: int):
    # Preserve the original recovery screenshot and frame it as a phone display.
    available_width, available_height = width - 26, height - 26
    scale = min(available_width / screen.width, available_height / screen.height)
    iw, ih = round(screen.width * scale), round(screen.height * scale)
    fitted_width, fitted_height = iw + 26, ih + 26
    x += (width - fitted_width) // 2
    y += (height - fitted_height) // 2
    width, height = fitted_width, fitted_height
    frame = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    fd = ImageDraw.Draw(frame)
    fd.rounded_rectangle((0, 0, width-1, height-1), radius=86,
                         fill=(28, 36, 54, 255), outline=(255,255,255,230), width=5)
    image = screen.resize((iw, ih), LANCZOS)
    mask = Image.new("L", (iw, ih), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, iw-1, ih-1), radius=68, fill=255)
    frame.paste(image, (13, 13), mask)
    shadow = Image.new("RGBA", im.size, (0, 0, 0, 0))
    sm = Image.new("L", im.size, 0)
    ImageDraw.Draw(sm).rounded_rectangle((x+12, y+34, x+width+12, y+height+34), radius=90, fill=105)
    sm = sm.filter(ImageFilter.GaussianBlur(42))
    shade = Image.new("RGBA", im.size, (31, 47, 78, 0))
    shade.putalpha(sm)
    im.alpha_composite(shade)
    im.alpha_composite(frame, (x, y))


def continuity_ribbon(im: Image.Image, x: int, current: int):
    d = ImageDraw.Draw(im)
    y = H - 82
    d.line((x + 110, y, x + W - 110, y), fill=(104, 139, 220, 120), width=6)
    for k in range(3):
        cx = x + 150 + k * 62
        radius = 12 if k == current else 8
        fill = BLUE if k == current else (154, 171, 208, 190)
        d.ellipse((cx-radius, y-radius, cx+radius, y+radius), fill=fill)
    labels = ["适配更新", "解密与清理", "模块与网络"]
    draw_text(d, (x + W - 115, y - 26), labels[current], 26, MUTED, True, anchor="rm")
    if current < 2:
        d.line((x + W - 24, y - 18, x + W - 4, y, x + W - 24, y + 18), fill=(104,139,220,190), width=5)
    if current > 0:
        d.line((x + 24, y - 18, x + 4, y, x + 24, y + 18), fill=(104,139,220,190), width=5)


def info_card(im: Image.Image, box, title: str, lines: list[str], accent=BLUE, small=False):
    glass_panel(im, box, radius=34, fill=(255,255,255,232))
    d = ImageDraw.Draw(im)
    x0, y0, x1, y1 = box
    d.rounded_rectangle((x0+24, y0+25, x0+36, y1-25), radius=6, fill=accent)
    draw_text(d, (x0+64, y0+32), title, 43 if not small else 36, NAVY, True)
    text = "\n".join(lines)
    draw_text(d, (x0+64, y0+104), text, 32 if not small else 28, MUTED, False, spacing=15)


def render():
    im = background()

    # Card 1: the device-specific update and the actual Home page preview.
    x = 0
    section_header(im, 1, "适配更新", x)
    d = ImageDraw.Draw(im)
    draw_text(d, (x+145, 310), "OnePlus Ace 5 Pro", 47, BLUE, True)
    draw_text(d, (x+135, 405), "Recovery\n更新了。", 168, NAVY, True, spacing=8)
    draw_text(d, (x+145, 840), "Skyward v0.5.1", 58, INK, True)
    pill(d, (x+145, 935), "PKR110  ·  ColorOS 16  ·  Android 16", 30,
         fill=(255,255,255,215), color=MUTED, outline=(255,255,255,255), pad_x=25, pad_y=14)
    draw_text(d, (x+145, 1160), "把解密、清理、Root 模块和\nWi-Fi 管理放回 Recovery。", 48, MUTED, False, spacing=22)
    pill(d, (x+145, 1420), "本次分支更新", 32, fill=(225,235,255,240), color=BLUE)
    device(im, load_ui("cover-home-light.png"), x+1080, 845, 850, 1870)
    info_card(im, (x+140, 1810, x+975, 2180), "围绕 hummer 适配", [
        "OnePlus Ace 5 Pro · PKR110",
        "以 ColorOS 16 原厂固件构建",
    ], small=True)
    draw_text(d, (x+150, 2320), "从解密页开始，往后继续滑。", 38, MUTED, True)
    continuity_ribbon(im, x, 0)

    # Card 2: the upstream capabilities and local lock/wipe extensions.
    x = W
    section_header(im, 2, "解密与清理", x)
    d = ImageDraw.Draw(im)
    draw_text(d, (x+140, 290), "解密后，\n清理由你选。", 132, NAVY, True, spacing=6)
    draw_text(d, (x+145, 625), "两项常用操作，各自独立。", 43, MUTED)
    pill(d, (x+175, 720), "记住锁屏密码", 32, fill=(255,255,255,225), color=BLUE)
    pill(d, (x+1135, 720), "保留内部存储", 32, fill=(255,255,255,225), color=BLUE)
    device(im, load_ui("feature-decrypt-light.png"), x+170, 825, 830, 1570)
    device(im, load_ui("feature-wipe-light.png"), x+1160, 825, 830, 1570)
    info_card(im, (x+140, 2460, x+1050, 2730), "开机自动解密", [
        "密码以明文保存在 /metadata；按需开启。",
    ], small=True)
    info_card(im, (x+1110, 2460, x+2020, 2730), "内部存储单独勾选", [
        "清理应用数据时，可留下照片与文件。",
    ], accent=(103,131,208), small=True)
    continuity_ribbon(im, x, 1)

    # Card 3: Root modules, saved Wi-Fi, and the MCP configuration shortcut.
    x = W * 2
    section_header(im, 3, "模块与网络", x)
    d = ImageDraw.Draw(im)
    draw_text(d, (x+140, 290), "模块、网络、\n远程诊断。", 116, NAVY, True, spacing=6)
    pill(d, (x+145, 620), "ROOT 模块管理", 28, fill=(255,255,255,225), color=BLUE)
    pill(d, (x+785, 620), "Wi-Fi 自动重连", 28, fill=(255,255,255,225), color=BLUE)
    pill(d, (x+1425, 620), "MCP 配置复制", 28, fill=(255,255,255,225), color=BLUE)
    device(im, load_ui("feature-modules-light.png"), x+140, 755, 600, 1320)
    device(im, load_ui("feature-wlan-light.png"), x+780, 755, 600, 1320)
    device(im, load_ui("feature-mcp-light.png"), x+1420, 755, 600, 1320)
    info_card(im, (x+140, 2160, x+735, 2490), "管理已装模块", [
        "启用 / 禁用 / 移除",
        "也可从 ZIP 安装。",
    ], small=True)
    info_card(im, (x+782, 2160, x+1377, 2490), "保存已连接网络", [
        "默认关闭；凭据保存在",
        "本机设置，按需开启。",
    ], accent=(103,131,208), small=True)
    info_card(im, (x+1425, 2160, x+2020, 2490), "MCP 客户端配置", [
        "连接页复制完整 JSON",
        "供电脑客户端粘贴。",
    ], small=True)
    glass_panel(im, (x+140, 2520, x+2020, 2750), radius=28,
                fill=(255,255,255,218), outline=(255,255,255,240))
    draw_text(d, (x+175, 2570), "适配分支支持：锁屏解密、后台自动解密与 Root 模块管理。", 30, MUTED, True)
    draw_text(d, (x+175, 2622), "本次更新：Wi-Fi 凭据保存、导航设置、截屏 GIF 和 MCP。", 30, BLUE, True)
    draw_text(d, (x+175, 2672), "连接配置使用完整 JSON，一键复制给电脑端 MCP 客户端。", 30, MUTED, True)
    continuity_ribbon(im, x, 2)

    # Split one seamless artwork so swiping through the Coolapk gallery continues the same layout.
    cards = [im.crop((k*W, 0, (k+1)*W, H)).convert("RGB") for k in range(3)]
    names = ["01-ace5pro-update.png", "02-decrypt-and-wipe.png", "03-root-modules-and-wifi.png"]
    for card, name in zip(cards, names):
        card.save(OUT / name, format="PNG", optimize=True, compress_level=8)

    contact = Image.new("RGB", (900, 400), (240, 244, 252))
    for k, card in enumerate(cards):
        thumb = card.resize((300, 400), LANCZOS)
        contact.paste(thumb, (k*300, 0))
    contact.save(OUT / "_contact-sheet.png", format="PNG", optimize=True)
    print(f"Rendered {len(names)} connected Coolapk cards at {W}x{H} each")
    for name in names:
        p = OUT / name
        print(f"{p.name}: {p.stat().st_size:,} bytes")


if __name__ == "__main__":
    render()
