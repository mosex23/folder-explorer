# Disegna l'icona del programma (assets/icon.ico): fondo scuro arrotondato,
# anello blu al centro e tre nodi colorati collegati, come la mappa delle cartelle.
# Ogni grandezza è disegnata a parte (più grande e poi rimpicciolita) per restare nitida.
# Uso: python assets/crea_icona.py   (serve Pillow)

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

GRANDEZZE = [16, 20, 24, 32, 40, 48, 64, 128, 256]
FONDO = (13, 17, 23, 255)
INTERNO = (5, 7, 12, 255)
BLU = (64, 148, 255)
NODI = [((0.22, 0.24), (179, 115, 255)), ((0.80, 0.22), (26, 217, 184)), ((0.78, 0.80), (255, 148, 31))]
CENTRO = (0.47, 0.54)


def disegna(s: int) -> Image.Image:
    k = 8  # disegna 8 volte più grande, poi rimpicciolisce (bordi morbidi)
    S = s * k
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((0, 0, S - 1, S - 1), radius=int(S * 0.22), fill=FONDO)

    # spessori minimi in pixel veri, così a 16 px si vede ancora tutto
    r_c = S * 0.22
    anello = max(S * 0.065, 1.6 * k)
    r_n = max(S * 0.085, 1.7 * k)
    linea = max(S * 0.03, 1.0 * k)
    cx, cy = CENTRO[0] * S, CENTRO[1] * S

    luce = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    dl = ImageDraw.Draw(luce)
    for (nx, ny), col in NODI:
        x, y = nx * S, ny * S
        d.line((cx, cy, x, y), fill=col + (170,), width=int(linea))
        dl.ellipse((x - r_n * 1.6, y - r_n * 1.6, x + r_n * 1.6, y + r_n * 1.6), fill=col + (120,))
    dl.ellipse((cx - r_c - anello, cy - r_c - anello, cx + r_c + anello, cy + r_c + anello), outline=BLU + (200,), width=int(anello * 2))

    # alone al neon solo dalle grandezze in cui si vede
    if s >= 40:
        luce = luce.filter(ImageFilter.GaussianBlur(S * 0.03))
        img = Image.alpha_composite(img, luce)
        d = ImageDraw.Draw(img)

    d.ellipse((cx - r_c, cy - r_c, cx + r_c, cy + r_c), fill=INTERNO, outline=BLU + (255,), width=int(anello))
    for (nx, ny), col in NODI:
        x, y = nx * S, ny * S
        d.ellipse((x - r_n, y - r_n, x + r_n, y + r_n), fill=col + (255,))

    # icona della cartella dentro l'anello, solo quando c'è spazio
    if s >= 32:
        u = r_c * 0.95
        w = max(S * 0.02, 1.0 * k)
        x0, y0 = cx - u * 0.5, cy - u * 0.32
        d.rounded_rectangle((x0, y0 - u * 0.16, x0 + u * 0.45, y0 + u * 0.06), radius=u * 0.06, outline=BLU + (255,), width=int(w))
        d.rounded_rectangle((x0, y0, x0 + u, y0 + u * 0.64), radius=u * 0.08, fill=INTERNO, outline=BLU + (255,), width=int(w))

    return img.resize((s, s), Image.LANCZOS)


def main():
    qui = Path(__file__).parent
    immagini = [disegna(s) for s in GRANDEZZE]
    immagini[-1].save(qui / "icon.ico", sizes=[(s, s) for s in GRANDEZZE], append_images=immagini[:-1])
    immagini[-1].save(qui / "icon.png")
    print("fatto:", qui / "icon.ico")


if __name__ == "__main__":
    main()
