# Draws the sample avatars in assets/demo/av. They are made up and belong to nobody.
from PIL import Image, ImageDraw
import os
K = 4; N = 150*K
SKIN = [(245,205,48),(234,184,146),(204,142,105),(124,92,70),(245,205,48),(255,204,153),(160,120,90),(234,184,146)]
SHIRT = [(98,84,180),(52,120,200),(46,140,96),(190,70,70),(60,60,68),(214,140,50),(70,150,160),(150,80,140)]
HAIR = [(60,40,30),(30,30,34),(190,110,50),(24,20,20),(240,240,240),(110,60,30),(40,60,110),(222,186,90)]
BACK = [(52,48,74),(38,54,78),(36,62,52),(70,42,44),(48,48,54),(76,60,38),(36,62,68),(64,42,62)]
os.makedirs('assets/demo/av', exist_ok=True)
for i in range(8):
    im = Image.new('RGB', (N, N), BACK[i]); d = ImageDraw.Draw(im)
    r = lambda x0,y0,x1,y1,c,q=0,**k: d.rounded_rectangle((x0*K,y0*K,x1*K,y1*K), q*K, fill=c, **k)
    dark = tuple(int(v*.82) for v in SKIN[i]); h = HAIR[i]; ink = (28,24,24)
    r(26,118,124,170,SHIRT[i],10); r(62,104,88,124,dark,4)              # body, neck
    if i in (2,7): r(32,40,118,120,h,24)                                # long hair behind
    r(42,36,108,112,SKIN[i],20)                                         # head
    if i == 0: r(36,24,114,54,h,16); r(36,40,50,72,h,5)
    if i == 1: r(36,22,114,56,(214,64,64),18); r(34,48,132,58,(170,44,44),5)      # cap
    if i == 2: r(36,24,114,54,h,16)
    if i == 3: r(34,18,116,58,h,22)
    if i == 4: r(36,20,114,56,(86,64,170),18); r(34,46,116,60,(120,96,214),6); r(68,8,82,24,(230,226,255),7) # beanie
    if i == 5: [r(36+n*13,18+(n%2)*6,54+n*13,54,h,7) for n in range(5)]
    if i == 6: r(38,26,112,52,h,14)
    if i == 7: r(36,22,114,52,h,16); r(36,40,48,96,h,6); r(102,40,114,96,h,6)
    for x in (61, 89): r(x-4,68,x+4,80,ink,4)
    if i in (3,6):                                                      # glasses
        for x in (60, 90): r(x-13,63,x+13,85,(20,20,24),6)
        r(70,70,80,75,(20,20,24))
        for x in (60, 90): r(x-8,67,x-2,72,(120,130,150),2)
    if i in (1,4): d.line([(62*K,95*K),(88*K,95*K)], fill=ink, width=4*K)
    else: d.arc((60*K,80*K,90*K,100*K), 20, 160, fill=ink, width=4*K)
    im.resize((150,150), Image.LANCZOS).save(f'assets/demo/av/{i}.png')
