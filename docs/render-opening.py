#!/usr/bin/env python3
"""Elogos OS v30 opening animation + logo icon. Code-rendered, Pillow + ffmpeg.
1920x1080 30fps 5.5s. Chess pieces spring in from all sides onto a liquid-glass
board, hero knight settles, board glows, 'Elogos OS', fade to desktop hint
(notch top-centre attached + liquid-glass dock). Icon: liquid-glass squircle,
knight + E, blue/teal, transparent 1024.
"""
import math, os, subprocess, random
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageEnhance

OUT = os.path.expanduser("~/workspace/chess-os-iso/opening-v30")
os.makedirs(OUT, exist_ok=True)
W, H, FPS, DUR = 1920, 1080, 30, 5.5
N = int(FPS * DUR)
FD = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
FDB = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
F_TITLE = "/usr/share/fonts/truetype/noto/NotoSansDisplay-Bold.ttf"
F_UI = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"
F_UIR = "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"

def clamp(x, a=0.0, b=1.0): return max(a, min(b, x))
def lerp(a, b, t): return a + (b - a) * t
def ease_out_cubic(t): t = clamp(t); return 1 - (1 - t) ** 3
def ease_inout(t): t = clamp(t); return t * t * (3 - 2 * t)
def ease_out_back(t, s=1.9):
    t = clamp(t); u = t - 1
    return 1 + (s + 1) * u ** 3 + s * u ** 2
def seg(t, a, b): return clamp((t - a) / (b - a))

# ---------- helpers ----------
def vgrad(w, h, top, bot):
    im = Image.new("RGB", (1, h))
    for y in range(h):
        t = y / max(1, h - 1)
        im.putpixel((0, y), tuple(int(lerp(top[i], bot[i], t)) for i in range(3)))
    return im.resize((w, h))

def diag_grad(w, h, c1, c2, c3=None):
    small = 256
    im = Image.new("RGB", (small, small)); px = im.load()
    for y in range(small):
        for x in range(small):
            t = (x + y) / (2 * (small - 1))
            if c3 and t > 0.5:
                u = (t - 0.5) * 2; c = tuple(int(lerp(c2[i], c3[i], u)) for i in range(3))
            elif c3:
                u = t * 2; c = tuple(int(lerp(c1[i], c2[i], u)) for i in range(3))
            else:
                c = tuple(int(lerp(c1[i], c2[i], t)) for i in range(3))
            px[x, y] = c
    return im.resize((w, h), Image.BILINEAR)

def radial_glow(w, h, cx, cy, r, color, max_a):
    im = Image.new("L", (256, 256), 0); px = im.load()
    for y in range(256):
        for x in range(256):
            d = math.hypot(x - 128, y - 128) / 128
            px[x, y] = int(max_a * max(0.0, 1 - d) ** 2)
    im = im.resize((int(r * 2), int(r * 2)), Image.BILINEAR)
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    solid = Image.new("RGBA", im.size, color + (255,))
    solid.putalpha(im)
    layer.alpha_composite(solid, (int(cx - r), int(cy - r)))
    return layer

def squircle_mask(size, n=4.2, inset=0):
    S = size * 2
    m = Image.new("L", (S, S), 0); px = m.load()
    c = S / 2; r = c - inset * 2
    for y in range(S):
        dy = abs(y - c) / r
        if dy >= 1: continue
        xmax = r * (1 - dy ** n) ** (1 / n)
        x0, x1 = int(c - xmax), int(c + xmax)
        for x in range(x0, x1): px[x, y] = 255
    return m.resize((size, size), Image.LANCZOS)

def bez(p0, p1, p2, p3, steps=24):
    pts = []
    for i in range(steps + 1):
        t = i / steps; u = 1 - t
        pts.append((u**3*p0[0] + 3*u*u*t*p1[0] + 3*u*t*t*p2[0] + t**3*p3[0],
                    u**3*p0[1] + 3*u*u*t*p1[1] + 3*u*t*t*p2[1] + t**3*p3[1]))
    return pts

def knight_poly(scale, ox, oy):
    """Staunton-style knight facing left, unit box 0..100. Returns point list."""
    segs = [
        # muzzle -> forehead -> ear -> mane top
        ((14,46),(16,34),(26,24),(38,17)),
        ((38,17),(40,10),(44,5),(50,3)),      # ear front
        ((50,3),(53,9),(56,12),(62,15)),       # ear back
        ((62,15),(74,20),(80,32),(81,48)),     # mane curve
        ((81,48),(82,62),(78,72),(74,80)),     # neck back
        ((74,80),(80,82),(84,84),(84,88)),     # to base right
        ((84,88),(84,93),(82,95),(78,95)),
        ((78,95),(50,95),(30,95),(20,95)),     # base bottom
        ((20,95),(16,95),(15,92),(17,88)),
        ((17,88),(24,86),(30,84),(34,80)),     # base left up
        ((34,80),(33,70),(33,62),(36,54)),     # chest / jaw underside
        ((36,54),(30,56),(24,56),(19,54)),     # jaw to mouth
        ((19,54),(14,53),(12,50),(14,46)),     # muzzle underside
    ]
    pts = []
    for s in segs: pts += bez(*s, steps=20)
    return [(ox + x * scale / 100, oy + y * scale / 100) for x, y in pts]

# ---------- Elogos OS icon ----------
def make_icon(size=1024):
    SS = size * 2
    icon = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    # body gradient: deep navy -> blue -> teal
    body = diag_grad(SS, SS, (7, 18, 42), (13, 71, 161), (0, 184, 196)).convert("RGBA")
    # faint chessboard in lower-right, clipped later
    checker = Image.new("RGBA", (SS, SS), (0,0,0,0))
    bd = ImageDraw.Draw(checker)
    sq = SS // 8
    for r in range(8):
        for c in range(8):
            if (r + c) % 2 == 0:
                bd.rectangle([c*sq, r*sq, (c+1)*sq, (r+1)*sq], fill=(255, 255, 255, 16))
    body.alpha_composite(checker)
    # soft teal glow top-right, blue glow bottom-left
    body.alpha_composite(radial_glow(SS, SS, SS*0.82, SS*0.14, SS*0.55, (45, 226, 230), 110))
    body.alpha_composite(radial_glow(SS, SS, SS*0.10, SS*0.92, SS*0.55, (37, 99, 235), 110))
    mask = squircle_mask(SS, inset=int(SS*0.012))
    icon.paste(body, (0, 0), mask)
    d = ImageDraw.Draw(icon, "RGBA")

    # --- E : three rounded bars, teal->blue, behind knight on the right ---
    # vertical stem
    ex, ey, ew, eh, bar = SS*0.215, SS*0.235, SS*0.52, SS*0.53, SS*0.105
    e_layer = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    ed = ImageDraw.Draw(e_layer)
    ed.rounded_rectangle([ex, ey, ex+bar, ey+eh], radius=bar*0.42, fill=(255,255,255,255))
    ed.rounded_rectangle([ex, ey, ex+ew, ey+bar], radius=bar*0.42, fill=(255,255,255,255))
    ed.rounded_rectangle([ex, ey+eh/2-bar/2, ex+ew*0.82, ey+eh/2+bar/2], radius=bar*0.42, fill=(255,255,255,255))
    ed.rounded_rectangle([ex, ey+eh-bar, ex+ew, ey+eh], radius=bar*0.42, fill=(255,255,255,255))
    e_grad = diag_grad(SS, SS, (94, 234, 212), (56, 189, 248), (59, 130, 246)).convert("RGBA")
    e_grad.putalpha(e_layer.split()[3])
    # shadow for E
    sh = Image.new("RGBA", (SS, SS), (0,0,0,0))
    sh.putalpha(e_layer.split()[3].point(lambda a: int(a*0.45)))
    black = Image.new("RGBA", (SS, SS), (2, 8, 24, 255)); black.putalpha(sh.split()[3])
    icon.alpha_composite(black.filter(ImageFilter.GaussianBlur(SS*0.012)), (0, int(SS*0.014)))
    icon.alpha_composite(e_grad, (0, 0))
    d = ImageDraw.Draw(icon, "RGBA")

    # --- Knight: white glass silhouette overlapping E's right side ---
    ksize = SS * 0.60
    kx, ky = SS*0.345, SS*0.205
    kpts = knight_poly(ksize, kx, ky)
    # knight shadow
    ksh = Image.new("RGBA", (SS, SS), (0,0,0,0))
    ImageDraw.Draw(ksh).polygon(kpts, fill=(2, 8, 24, 150))
    icon.alpha_composite(ksh.filter(ImageFilter.GaussianBlur(SS*0.014)), (0, int(SS*0.016)))
    # knight fill: white -> pale blue vertical
    kfill = vgrad(SS, SS, (255, 255, 255), (191, 219, 254)).convert("RGBA")
    kmask = Image.new("L", (SS, SS), 0)
    ImageDraw.Draw(kmask).polygon(kpts, fill=255)
    icon.paste(kfill, (0, 0), kmask)
    d = ImageDraw.Draw(icon, "RGBA")
    # knight outline (dark navy, thin) for definition on E bars
    d.line(kpts + [kpts[0]], fill=(10, 32, 72, 160), width=max(2, int(SS*0.004)), joint="curve")
    # eye + nostril cutouts
    eye = (kx + ksize*0.395, ky + ksize*0.265); er = SS*0.016
    d.ellipse([eye[0]-er, eye[1]-er, eye[0]+er, eye[1]+er], fill=(11, 42, 92, 255))
    nos = (kx + ksize*0.185, ky + ksize*0.455); nr = SS*0.009
    d.ellipse([nos[0]-nr, nos[1]-nr, nos[0]+nr, nos[1]+nr], fill=(11, 42, 92, 200))
    # mane grooves
    for i, (gx, gy, gx2, gy2) in enumerate([(0.66,0.24,0.72,0.44),(0.60,0.20,0.65,0.42),(0.73,0.32,0.76,0.52)]):
        d.line([kx+ksize*gx, ky+ksize*gy, kx+ksize*gx2, ky+ksize*gy2],
               fill=(147, 197, 253, 80), width=max(2, int(SS*0.006)))

    # --- liquid glass: top sheen + rim ---
    sheen = Image.new("RGBA", (SS, SS), (0,0,0,0))
    sd = ImageDraw.Draw(sheen)
    sd.ellipse([-SS*0.25, -SS*0.62, SS*1.25, SS*0.42], fill=(255,255,255,64))
    sheen = sheen.filter(ImageFilter.GaussianBlur(SS*0.05))
    sheen.putalpha(Image.composite(sheen.split()[3], Image.new("L",(SS,SS),0), mask))
    icon.alpha_composite(sheen)
    # rim: bright top edge fading down (draw squircle outline strokes clipped)
    rim = Image.new("RGBA", (SS, SS), (0,0,0,0))
    rd = ImageDraw.Draw(rim)
    inset = SS*0.012
    rd.rounded_rectangle([inset, inset, SS-inset, SS-inset], radius=SS*0.235,
                         outline=(255,255,255,190), width=int(SS*0.006))
    # fade rim toward bottom
    alpha = rim.split()[3]
    fade = vgrad(SS, SS, (255,255,255), (70,70,70)).convert("L")
    rim.putalpha(Image.composite(alpha, Image.new("L",(SS,SS),0),
                                 alpha.point(lambda a: 255 if a else 0)))
    # simpler: multiply alpha by fade
    import numpy as np
    a = np.array(rim.split()[3]).astype(float) * (np.array(fade).astype(float)/255.0)
    rim.putalpha(Image.fromarray(a.astype("uint8")))
    icon.alpha_composite(rim)
    # inner bottom shade
    shade = Image.new("RGBA", (SS, SS), (0,0,0,0))
    ImageDraw.Draw(shade).ellipse([-SS*0.2, SS*0.78, SS*1.2, SS*1.45], fill=(2,8,24,70))
    shade = shade.filter(ImageFilter.GaussianBlur(SS*0.06))
    shade.putalpha(Image.composite(shade.split()[3], Image.new("L",(SS,SS),0), mask))
    icon.alpha_composite(shade)

    return icon.resize((size, size), Image.LANCZOS)

icon = make_icon(1024)
icon.save(f"{OUT}/elogos-os-1024.png")
# preview dark/light
prev = Image.new("RGB", (1400, 760), (24, 24, 28))
prev.paste(Image.new("RGB", (700, 760), (16, 20, 30)), (0, 0))
prev.paste(Image.new("RGB", (700, 760), (238, 241, 246)), (700, 0))
pi = icon.resize((520, 520), Image.LANCZOS)
prev.paste(pi, (90, 90), pi); prev.paste(pi, (790, 90), pi)
pd = ImageDraw.Draw(prev)
f = ImageFont.truetype(F_UIR, 30)
pd.text((90, 650), "on dark", font=f, fill=(200, 210, 225))
pd.text((790, 650), "on light", font=f, fill=(60, 70, 90))
prev.save(f"{OUT}/elogos-os-preview.jpg", quality=92)
print("icon done")

# ---------- chess piece sprites ----------
GLYPH = {"K":"♚","Q":"♛","R":"♜","B":"♝","N":"♞","P":"♟"}
def piece_sprite(kind, light, px=240):
    im = Image.new("RGBA", (px, px), (0,0,0,0))
    d = ImageDraw.Draw(im)
    font = ImageFont.truetype(FD, int(px*0.92))
    fill = (248, 250, 252, 255) if light else (13, 22, 40, 255)
    stroke = (15, 35, 70, 255) if light else (165, 200, 240, 255)
    d.text((px/2, px/2), GLYPH[kind], font=font, fill=fill, anchor="mm",
           stroke_width=max(2, px//60), stroke_fill=stroke)
    return im

SPR = {(k, l): piece_sprite(k, l) for k in GLYPH for l in (True, False)}
HERO = piece_sprite("N", True, 640)

# ---------- board ----------
BS = 640            # board image size incl frame
SQ = 72             # square
PAD = (BS - SQ*8) // 2
def make_board():
    im = Image.new("RGBA", (BS, BS), (0,0,0,0))
    d = ImageDraw.Draw(im, "RGBA")
    # glass frame
    d.rounded_rectangle([2, 2, BS-3, BS-3], radius=36, fill=(8, 16, 34, 235),
                        outline=(96, 165, 250, 200), width=3)
    d.rounded_rectangle([10, 10, BS-11, BS-11], radius=30, outline=(255,255,255,36), width=2)
    for r in range(8):
        for c in range(8):
            x, y = PAD + c*SQ, PAD + r*SQ
            col = (168, 186, 212, 255) if (r+c) % 2 == 0 else (27, 45, 78, 255)
            d.rectangle([x, y, x+SQ-1, y+SQ-1], fill=col)
    # coordinates hint dots on frame
    for i in range(8):
        cx = PAD + i*SQ + SQ//2
        d.ellipse([cx-3, BS-PAD//2-3, cx+3, BS-PAD//2+3], fill=(147,197,253,160))
        d.ellipse([PAD//2-3, PAD+i*SQ+SQ//2-3, PAD//2+3, PAD+i*SQ+SQ//2+3], fill=(147,197,253,120))
    # diagonal glass sheen
    sheen = Image.new("RGBA", (BS, BS), (0,0,0,0))
    ImageDraw.Draw(sheen).polygon([(0,0),(BS*0.55,0),(BS*0.15,BS),(0,BS)], fill=(255,255,255,26))
    sheen = sheen.filter(ImageFilter.GaussianBlur(18))
    m = Image.new("L", (BS, BS), 0)
    ImageDraw.Draw(m).rounded_rectangle([2,2,BS-3,BS-3], radius=36, fill=255)
    sheen.putalpha(Image.composite(sheen.split()[3], Image.new("L",(BS,BS),0), m))
    im.alpha_composite(sheen)
    return im
BOARD = make_board()

# starting position: (kind, light, col, row)  row0 = top (dark back rank)
back = ["R","N","B","Q","K","B","N","R"]
pieces = []
for c, k in enumerate(back):
    pieces.append([k, False, c, 0]); pieces.append([k, True, c, 7])
for c in range(8):
    pieces.append(["P", False, c, 1]); pieces.append(["P", True, c, 6])
# hero knight = light knight col6 row7, handled separately
HERO_IDX = [i for i,p in enumerate(pieces) if p[0]=="N" and p[1] and p[2]==6][0]
random.seed(30)
for i, p in enumerate(pieces):
    # entry direction: top rows from top, bottom from bottom, flanks from sides
    if p[2] in (0, 1): side = "L"
    elif p[2] in (6, 7): side = "R"
    elif not p[1]: side = "T"
    else: side = "B"
    p += [side, 0.65 + (i % 16) * 0.045 + random.uniform(0, 0.05),
          random.uniform(-28, 28)]

# ---------- backgrounds / desktop ----------
BG = vgrad(W, H, (0, 0, 2), (4, 10, 24)).convert("RGBA")
BG.alpha_composite(radial_glow(W, H, W//2, H//2-40, 760, (29, 78, 216), 90))
BG.alpha_composite(radial_glow(W, H, W//2, H//2-40, 380, (14, 165, 183), 55))
# dust particles
DUST = [(random.uniform(0,W), random.uniform(0,H), random.uniform(1,2.6),
         random.uniform(4,14), random.uniform(0,6.28)) for _ in range(70)]

def make_wallpaper():
    wp = diag_grad(W, H, (5, 12, 32), (10, 42, 92), (4, 90, 105)).convert("RGBA")
    wp.alpha_composite(radial_glow(W, H, W*0.78, H*0.18, 620, (37, 99, 235), 120))
    wp.alpha_composite(radial_glow(W, H, W*0.16, H*0.86, 560, (13, 148, 136), 100))
    # faint big knight watermark right
    wm = HERO.copy(); wm.putalpha(wm.split()[3].point(lambda a: int(a*0.10)))
    wp.alpha_composite(wm.resize((760,760), Image.LANCZOS), (W-760, H//2-380))
    return wp
WALL = make_wallpaper()

DOCK_ICONS = [(59,130,246),(20,184,166),(99,102,241),(14,165,233),
              (71,85,105),(37,99,235),(13,148,136),(100,116,139)]
def draw_desktop(t):
    """Desktop hint layer; notch/dock slide in with t in seconds (abs)."""
    im = WALL.copy()
    d = ImageDraw.Draw(im, "RGBA")
    # centre logo + name
    a = ease_out_cubic(seg(t, 4.15, 4.8))
    if a > 0:
        li = icon.resize((150, 150), Image.LANCZOS)
        li.putalpha(li.split()[3].point(lambda v: int(v*a)))
        im.alpha_composite(li, (W//2-75, H//2-150))
        d = ImageDraw.Draw(im, "RGBA")
        f = ImageFont.truetype(F_TITLE, 44)
        d.text((W//2, H//2+52), "Elogos OS", font=f, anchor="mm",
               fill=(235, 242, 252, int(235*a)))
    # notch: black, attached to top edge, rounded bottom corners
    ny = int(lerp(-46, 0, ease_out_back(seg(t, 4.25, 4.95), 1.2)))
    nw, nh = 360, 42
    d.rounded_rectangle([W//2-nw//2, ny-24, W//2+nw//2, ny+nh], radius=22, fill=(0,0,0,255))
    d.rectangle([W//2-nw//2, ny-24, W//2+nw//2, ny+6], fill=(0,0,0,255))
    f = ImageFont.truetype(F_UI, 21)
    d.text((W//2-118, ny+21), "9:41", font=f, anchor="mm", fill=(240,245,252,255))
    d.ellipse([W//2+96, ny+15, W//2+108, ny+27], fill=(38,52,74,255))
    d.ellipse([W//2+100, ny+19, W//2+104, ny+23], fill=(96,165,250,255))
    for i in range(4):  # signal bars
        bh = 6 + i*4
        d.rounded_rectangle([W//2+122+i*9, ny+30-bh, W//2+128+i*9, ny+30], radius=2,
                            fill=(240,245,252,255))
    # dock: liquid glass pill
    dy = int(lerp(150, 0, ease_out_back(seg(t, 4.35, 5.15), 1.1)))
    dw, dh = 820, 104
    dx, dyy = W//2-dw//2, H-36-dh+dy
    dock = Image.new("RGBA", (dw, dh), (0,0,0,0))
    dd = ImageDraw.Draw(dock, "RGBA")
    dd.rounded_rectangle([1,1,dw-2,dh-2], radius=32, fill=(200,220,245,52),
                         outline=(255,255,255,110), width=2)
    dd.rounded_rectangle([8,6,dw-9,dh//2], radius=26, fill=(255,255,255,28))
    glyphs = ["◐","✉","♞","⚙","♪","▦","✎","◉"]
    gf = ImageFont.truetype(FD, 40)
    for i, col in enumerate(DOCK_ICONS):
        ix = 34 + i*96
        dd.rounded_rectangle([ix, 16, ix+72, 88], radius=20, fill=col+(235,))
        dd.rounded_rectangle([ix+4, 19, ix+68, 50], radius=16, fill=(255,255,255,52))
        dd.text((ix+36, 54), glyphs[i], font=gf, anchor="mm", fill=(255,255,255,245))
        dd.ellipse([ix+33, 94, ix+39, 100], fill=(255,255,255,150))
    im.alpha_composite(dock, (dx, dyy))
    return im

# ---------- frame render ----------
def paste_centred(base, spr, cx, cy, scale=1.0, alpha=1.0, rot=0.0):
    if alpha <= 0.01 or scale <= 0.01: return
    s = max(2, int(spr.width * scale))
    im = spr.resize((s, s), Image.LANCZOS)
    if rot: im = im.rotate(rot, resample=Image.BICUBIC, expand=False)
    if alpha < 1: im.putalpha(im.split()[3].point(lambda v: int(v*alpha)))
    base.alpha_composite(im, (int(cx - s/2), int(cy - s/2)))

def board_geom(t):
    """board centre + scale over time"""
    intro = ease_out_cubic(seg(t, 0.35, 1.35))
    scale = lerp(0.78, 1.0, intro)
    cy = H//2 - 60
    # shrink + rise for title
    k = ease_inout(seg(t, 3.0, 3.8))
    scale = lerp(scale, 0.80, k); cy = lerp(cy, H//2 - 130, k)
    return W//2, cy, scale, intro

def square_xy(col, row, bcx, bcy, bs):
    x = bcx + (PAD + col*SQ + SQ/2 - BS/2) * bs
    y = bcy + (PAD + row*SQ + SQ/2 - BS/2) * bs
    return x, y

def render(t):
    frame = BG.copy()
    # dust
    d = ImageDraw.Draw(frame, "RGBA")
    da = clamp(seg(t, 0.2, 1.0)) * (1 - seg(t, 4.1, 4.7))
    if da > 0:
        for x, y, r, sp, ph in DUST:
            yy = (y - t*sp) % H; xx = x + math.sin(t*0.6+ph)*10
            d.ellipse([xx-r, yy-r, xx+r, yy+r], fill=(147,197,253,int(55*da)))
    bcx, bcy, bs, intro = board_geom(t)
    scene_a = 1 - ease_inout(seg(t, 4.15, 4.95))
    # board glow (pulse after settle)
    pulse = math.exp(-((t-2.95)**2)/0.08) if t > 2.4 else 0
    glow_a = int((70 + 130*pulse) * intro * scene_a)
    if glow_a > 0:
        frame.alpha_composite(radial_glow(W, H, bcx, bcy, 560*bs+160*pulse,
                                          (37, 99, 235), min(200, glow_a)))
    # expanding ring on settle
    rt = seg(t, 2.62, 3.35)
    if 0 < rt < 1:
        rr = lerp(BS*bs*0.52, BS*bs*0.63, ease_out_cubic(rt))
        d = ImageDraw.Draw(frame, "RGBA")
        d.rounded_rectangle([bcx-rr, bcy-rr, bcx+rr, bcy+rr], radius=60,
                            outline=(96,165,250,int(95*(1-rt)*scene_a)), width=3)
    # board
    if intro > 0 and scene_a > 0:
        paste_centred(frame, BOARD, bcx, bcy, scale=bs, alpha=intro*scene_a)
        # light sweep across board after settle
        sw = seg(t, 2.7, 3.5)
        if 0 < sw < 1:
            sweep = Image.new("RGBA", (BS, BS), (0,0,0,0))
            sx = lerp(-BS*0.4, BS*1.2, sw)
            ImageDraw.Draw(sweep).polygon(
                [(sx,0),(sx+BS*0.22,0),(sx-BS*0.1,BS),(sx-BS*0.32,BS)],
                fill=(255,255,255,44))
            sweep = sweep.filter(ImageFilter.GaussianBlur(24))
            m = Image.new("L", (BS, BS), 0)
            ImageDraw.Draw(m).rounded_rectangle([2,2,BS-3,BS-3], radius=36, fill=255)
            sweep.putalpha(Image.composite(sweep.split()[3], Image.new("L",(BS,BS),0), m))
            paste_centred(frame, sweep, bcx, bcy, scale=bs, alpha=scene_a)
    # pieces
    for i, p in enumerate(pieces):
        if i == HERO_IDX: continue
        kind, light, col, row, side, delay, rot0 = p
        tx, ty = square_xy(col, row, bcx, bcy, bs)
        pt = seg(t, delay, delay + 0.95)
        if pt <= 0: continue
        e = ease_out_back(pt, 1.55)
        if side == "L": sx, sy = -90, ty + (row-3.5)*36
        elif side == "R": sx, sy = W+90, ty + (row-3.5)*36
        elif side == "T": sx, sy = tx + (col-3.5)*30, -90
        else: sx, sy = tx + (col-3.5)*30, H+90
        x, y = lerp(sx, tx, e), lerp(sy, ty, e)
        # arc lift
        y -= math.sin(clamp(pt)*math.pi) * 46
        sc = (SQ*0.94/240) * bs * lerp(1.9, 1.0, ease_out_cubic(pt))
        rot = rot0 * (1 - ease_out_cubic(pt))
        alpha = clamp(pt*3) * scene_a
        # ghost trail
        if pt < 0.92:
            pe = ease_out_back(seg(t-0.055, delay, delay+0.95), 1.55)
            gx, gy = lerp(sx, tx, pe), lerp(sy, ty, pe)
            paste_centred(frame, SPR[(kind, light)], gx, gy-30, scale=sc, alpha=alpha*0.28, rot=rot)
        # shadow when near board
        paste_centred(frame, SPR[(kind, light)], x, y, scale=sc, alpha=alpha, rot=rot)
    # hero knight: big centre -> its square
    hp = pieces[HERO_IDX]
    tx, ty = square_xy(hp[2], hp[3], bcx, bcy, bs)
    ha = ease_out_cubic(seg(t, 0.55, 1.15)) * scene_a
    if ha > 0:
        move = ease_inout(seg(t, 1.95, 2.62))
        bob = math.sin(t*2.2) * 7 * (1-move)
        hx = lerp(bcx, tx, ease_out_back(move, 1.25))
        hy = lerp(bcy-6+bob, ty, ease_out_back(move, 1.25)) - math.sin(move*math.pi)*120
        hero_sc = lerp(0.52, (SQ*0.94/640)*bs, ease_inout(move))
        # hero glow
        if move < 1:
            frame.alpha_composite(radial_glow(W, H, hx, hy, 300*(1-move)+80,
                                              (56,189,248), int(120*ha*(1-move*0.7))))
        paste_centred(frame, HERO, hx, hy, scale=hero_sc, alpha=ha,
                      rot=lerp(-4, 0, move))
    # title
    ta = ease_out_cubic(seg(t, 3.15, 3.85)) * scene_a
    if ta > 0:
        rise = lerp(36, 0, ease_out_cubic(seg(t, 3.15, 3.85)))
        title = "Elogos OS"
        f = ImageFont.truetype(F_TITLE, 104)
        # letter-spaced width
        tracking = 6
        widths = [ImageDraw.Draw(frame).textlength(ch, font=f) for ch in title]
        total = sum(widths) + tracking*(len(title)-1)
        x = W/2 - total/2; y = H//2 + 300 + rise
        d = ImageDraw.Draw(frame, "RGBA")
        # soft shadow/glow copy
        for dx, dy, col in [(0, 4, (2,8,24,int(160*ta))), (0, 0, (240,246,255,int(255*ta)))]:
            xx = x + dx
            for ch, wd in zip(title, widths):
                d.text((xx, y+dy), ch, font=f, anchor="lm", fill=col)
                xx += wd + tracking
        # accent line
        lw = lerp(0, 360, ease_out_cubic(seg(t, 3.45, 4.05)))
        if lw > 2:
            d.rounded_rectangle([W/2-lw/2, y+74, W/2+lw/2, y+79], radius=3,
                                fill=(45, 212, 191, int(230*ta)))
    # desktop fade-in
    dk = ease_inout(seg(t, 4.15, 4.95))
    if dk > 0:
        desk = draw_desktop(t)
        if dk < 1:
            desk.putalpha(desk.split()[3].point(lambda v: int(v*dk)))
            frame.alpha_composite(desk)
        else:
            frame = desk
    # opening fade from black + gentle end hold (no fade out: desktop is the end state)
    fa = 1 - ease_out_cubic(seg(t, 0, 0.45))
    if fa > 0:
        black = Image.new("RGBA", (W, H), (0,0,0,int(255*fa)))
        frame.alpha_composite(black)
    return frame.convert("RGB")

if __name__ == "__main__":
    mp4 = f"{OUT}/chess-os-opening-v30.mp4"
    cmd = ["ffmpeg", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
           "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
           "-an", "-c:v", "libx264", "-pix_fmt", "yuv420p",
           "-crf", "17", "-preset", "medium", "-movflags", "+faststart", mp4]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    sheet_times = [0.3, 1.1, 1.8, 2.5, 3.1, 3.8, 4.6, 5.4]
    sheet = []
    for i in range(N):
        t = i / FPS
        fr = render(t)
        proc.stdin.write(fr.tobytes())
        if any(abs(t - s) < 0.5/FPS for s in sheet_times):
            sheet.append((t, fr.resize((640, 360), Image.LANCZOS)))
    proc.stdin.close(); proc.wait()
    # contact sheet 4x2 labelled
    cs = Image.new("RGB", (640*4+50, 360*2+90), (12, 14, 20))
    d = ImageDraw.Draw(cs); f = ImageFont.truetype(F_UIR, 24)
    for i, (t, im) in enumerate(sheet[:8]):
        x, y = 10 + (i % 4)*650, 10 + (i//4)*400
        cs.paste(im, (x, y))
        d.text((x+6, y+366), f"t={t:.1f}s", font=f, fill=(200,215,235))
    cs.save(f"{OUT}/contact-sheet.jpg", quality=90)
    print("mp4 + contact sheet done", mp4)
