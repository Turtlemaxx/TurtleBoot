# Draws assets/logo.png, icon.ico and tray.png from assets/turtle.png
from PIL import Image, ImageDraw
import math
T = Image.open('assets/turtle.png').convert('RGBA').getchannel('A'); T = T.crop(T.getbbox())
def mark(n, pad, wide=1.0, turtle=1.10):
    N = 2048; a = Image.new('L', (N, N)); d = ImageDraw.Draw(a)
    r = N/2*(1-pad); w = r*.135*wide; R = r-w/2; c = N/2
    gap = 25
    for i in range(1601):
        t = math.radians(-90+gap+(360-2*gap)*i/1600); x, y = c+math.cos(t)*R, c+math.sin(t)*R
        d.ellipse((x-w/2, y-w/2, x+w/2, y+w/2), fill=255)
    top, end = c-r, c-r*.50
    d.rounded_rectangle((c-w/2, top, c+w/2, end), w/2, fill=255)
    tw = int(r*turtle); t = T.resize((tw, int(tw*T.height/T.width)), Image.LANCZOS)
    a.paste(t, (int(c-tw/2), int(c+r*.13-t.height/2)), t)
    o = Image.new('RGBA', (N, N), (245, 245, 245, 0)); o.putalpha(a)
    return o.resize((n, n), Image.LANCZOS)
def tile(n):
    k = 8; b = Image.new('RGBA', (n*k, n*k)); ImageDraw.Draw(b).rounded_rectangle((0, 0, n*k-1, n*k-1), n*k*.22, fill=(14, 14, 14, 255)); b = b.resize((n, n), Image.LANCZOS)
    small = n <= 32
    b.alpha_composite(mark(n, .07 if small else .17, 1.1 if small else 1.0, 1.42 if small else 1.36)); return b
ims = [tile(n) for n in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
ims[-1].save('assets/icon.ico', sizes=[i.size for i in ims], append_images=ims[:-1]); ims[3].save('assets/tray.png')
import os; os.makedirs('docs', exist_ok=True); tile(256).save('docs/icon.png')
mark(256, .01, 1.0, 1.42).save('assets/logo.png')
# macOS icons keep a margin around the tile
m = Image.new('RGBA', (1024, 1024)); m.alpha_composite(tile(824), (100, 100)); m.quantize(256, method=Image.FASTOCTREE).save('assets/mac.png', optimize=True)
