"""Dibuja las imágenes que pide Windows: el icono en todos los tamaños y la muestra del
widget que sale al elegirlo. Necesita Pillow.

    python paquete/imagenes.py
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

AQUI = Path(__file__).parent
OSCURO, VERDE, BLANCO = (20, 24, 33), (76, 195, 138), (240, 242, 247)
FINO = 8  # se dibuja a este aumento y se reduce, para que los bordes salgan suaves


def reloj(lado, ocupa=1.0):
    """Un disco oscuro con un anillo verde y las agujas; `ocupa` es la parte del lado que llena."""
    n = lado * FINO
    i = Image.new("RGBA", (n, n))
    d = ImageDraw.Draw(i)
    u = n * ocupa / 48  # el dibujo está pensado sobre 48 x 48
    punto = lambda x, y: (n / 2 + (x - 24) * u, n / 2 + (y - 24) * u)
    disco = lambda x, y, r, color: d.ellipse([*punto(x - r, y - r), *punto(x + r, y + r)], fill=color)
    disco(24, 24, 23.6, OSCURO)
    disco(24, 24, 22, VERDE)
    disco(24, 24, 16, OSCURO)
    grueso = 5.4 if lado < 32 else 4.6  # en pequeño, algo más gruesas para que se vean
    for punta in ((24, 13), (31.2, 28.2)):
        d.line([punto(24, 24), punto(*punta)], fill=BLANCO, width=round(grueso * u))
        disco(*punta, grueso / 2, BLANCO)
    disco(24, 24, grueso / 2, BLANCO)
    return i.resize((lado, lado), Image.LANCZOS)


def muestra(claro):
    """El widget mediano con un día de ejemplo, como se verá en el panel (300 x 304, al doble)."""
    z = 2 * 2  # al doble, y otra vez el doble para reducir
    fondo, tinta, suave, boton = ((251, 251, 251), (26, 26, 26), (96, 96, 96), (238, 238, 238)) if claro else ((43, 43, 43), (255, 255, 255), (200, 200, 200), (61, 61, 61))
    i = Image.new("RGBA", (300 * z, 304 * z), fondo)
    d = ImageDraw.Draw(i)
    letra = lambda tam, gruesa=False: ImageFont.truetype("seguisb.ttf" if gruesa else "segoeui.ttf", tam * z)
    pon = lambda x, y, t, tam, gruesa=False, color=tinta, sitio="lm": d.text((x * z, y * z), t, color, letra(tam, gruesa), sitio)

    i.alpha_composite(reloj(16 * z), (16 * z, 16 * z))
    pon(40, 24, "Bienestar", 12)
    for x in (277, 282, 287):
        d.ellipse([(x - 1) * z, 23 * z, (x + 1) * z, 25 * z], fill=tinta)

    apps = (("Navegador", "1 h 28 min", 88, (25, 97, 212)), ("Música", "47 min", 47, (198, 49, 112)), ("Juegos", "36 min", 36, (191, 123, 15)))
    otras = ((18, 183, 144), 22), ((107, 111, 120), 13)
    trozos = [(color, n) for *_, n, color in apps] + list(otras)
    total, desde = sum(n for _, n in trozos), 0
    x, y, r = 80, 144, 63.5  # centro y borde de fuera del círculo
    for color, n in trozos:
        a, b = (360 * v / total - 90 for v in (desde, desde + n))
        d.arc([(x - r) * z, (y - r) * z, (x + r) * z, (y + r) * z], a + 1, b - 1, color, 9 * z)
        desde += n
    pon(x, y - 3, "3 h 26 min", 19, True, sitio="mm")
    pon(x, y + 16, "Hoy", 12, color=suave, sitio="mm")

    for k, (nombre, tiempo, _, color) in enumerate(apps):
        y = 97 + 44 * k
        d.ellipse([165 * z, (y - 4) * z, 173 * z, (y + 4) * z], fill=color)
        pon(182, y, nombre, 12, color=suave)
        pon(182, y + 18, tiempo, 14, True)

    d.rounded_rectangle([16 * z, 248 * z, 284 * z, 280 * z], 4 * z, boton)
    pon(150, 264, "Ver el historial", 14, sitio="mm")
    return i.resize((600, 608), Image.LANCZOS)


def main():
    assets = AQUI / "Assets"
    assets.mkdir(exist_ok=True)
    # El que manda es el de 44: Inicio, la barra de tareas y «Aplicaciones instaladas».
    for nombre, lado, ocupa in (("Square44x44Logo", 44, 0.92), ("Square150x150Logo", 150, 0.6), ("StoreLogo", 50, 0.92)):
        for escala in (100, 125, 150, 200, 400):
            sufijo = "" if escala == 100 else f".scale-{escala}"
            reloj(round(lado * escala / 100), ocupa).save(assets / f"{nombre}{sufijo}.png")
    for lado in (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256):
        for forma in ("", "_altform-unplated", "_altform-lightunplated"):
            reloj(lado).save(assets / f"Square44x44Logo.targetsize-{lado}{forma}.png")
    reloj(176, 0.92).save(assets / "Widget.png")
    muestra(True).save(assets / "MuestraClara.png")
    muestra(False).save(assets / "MuestraOscura.png")
    # El del propio .exe.
    lados = (16, 20, 24, 32, 40, 48, 64, 128, 256)
    reloj(256).save(AQUI.parent / "recursos" / "Bienestar.ico", sizes=[(n, n) for n in lados], append_images=[reloj(n) for n in lados[:-1]])


if __name__ == "__main__":
    main()
