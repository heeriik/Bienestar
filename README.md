# Bienestar

Cuánto usas cada app del PC y límites de tiempo para las que elijas, como
«Bienestar digital» de Android.

Se puede tener de dos formas:

- **Instalada**, desde la Microsoft Store (todavía no está publicada): se actualiza sola, sale
  en Inicio y tiene widget. Windows 11.
- **Suelta**, con `Bienestar.exe`: no instala nada y no tiene widget. Windows 10 u 11.

La web es <https://heeriik.github.io/Bienestar/>. Aquí está el código.

## De la suelta a la instalada

La primera vez que abres la instalada, copia los límites y el historial de la suelta. Desde
entonces cada una lleva los suyos, así que quédate con una: al abrir una, se cierra la otra.

El `.exe` suelto se actualiza abriendo el nuevo desde otra carpeta: cierra el anterior.

## La ventana

- El menú de la izquierda lleva a Hoy, Historial, Límites, Contador y Ajustes.
- Se puede agrandar, y se abre como la dejaste. Con sitio, el círculo y las barras van al
  lado de la lista de apps; si es estrecha, encima.
- Al cerrarla, Bienestar sigue en segundo plano. Para salir del todo, clic derecho en su
  icono, junto al reloj.
- Con el teclado: Tab va de una cosa a otra, Intro la abre y Esc vuelve atrás. En el menú
  también valen ↑ ↓.

## Límites

1. En «Límites», pulsa «Elegir apps» (o «Poner un límite a otra app», si ya tienes alguno),
   marca una o varias y ponles un límite. También puedes pulsar una app en «Hoy» o en
   «Historial».
2. El tiempo se pone como en un reloj digital, horas : minutos. Pulsa las horas o los
   minutos y escribe el número, o usa sus flechas. Con el teclado: ← → cambia de parte
   y ↑ ↓ sube o baja.

- Cada app suma tiempo solo mientras está en primer plano. Tras 5 minutos sin tocar
  nada deja de contar, salvo a pantalla completa (vídeos, juegos con mando).
- Al llegar al límite puedes elegir:
  - **Pausar un rato** (15 minutos o lo que pongas): avisa, da 1 minuto y la minimiza cada
    vez que la abras. Pasado ese rato, el límite vuelve a empezar. Dejar la app el mismo
    rato seguido por tu cuenta también vale como descanso.
  - **Pausar hasta el día siguiente**: lo mismo, pero hasta las 00:00.
  - **Solo alarma**: suena al llegar y cada 5 minutos, o cada cuanto pongas.
- También puedes elegir **con qué te avisa** cada app: la alarma clásica, una de las de
  Windows o un sonido o vídeo tuyo, que se ve en el propio aviso. Si es corto se repite, y
  al minuto se para. Bienestar no copia el archivo: si lo mueves o lo borras, suena la
  clásica.
- El día empieza a las 00:00. Una pausa corta que empiece antes dura entera.
- Con el límite en marcha, endurecerlo vale ya; aflojarlo o quitarlo, desde las 00:00.
  Uno recién puesto se puede corregir durante 10 minutos.
- League of Legends: una partida empezada nunca se corta. Al acabar, el cliente se
  cierra en 1 minuto. En otros juegos la pausa no sabe si estás en partida.

«Límites» los enseña todos juntos, con lo que llevas gastado de cada uno; arriba, el que está
más cerca de acabarse. Pulsa uno para cambiarlo o quitarlo.

## Hoy e historial

- «Hoy» reparte el día entre tus apps en un círculo. Pasa el ratón por un trozo, o por una
  app, para ver su tiempo.
- En «Historial» hay una barra por día. Pulsa una para ver qué usaste ese día, o «Semana»
  para ver la semana entera. Con las flechas, o con ← →, vas a otras semanas o días.
- Se guarda solo, también con el contador oculto. Bienestar solo cuenta mientras está
  abierta: activa «Abrir al encender el PC», en «Ajustes», para no perder ningún día. Si
  está instalada, también sale en Configuración > Aplicaciones > Inicio; si la desactivas
  ahí, solo se puede volver a activar ahí.

## Widget

- Abre el panel con Windows + W, pulsa +, elige Bienestar y pulsa «Agregar widget». Tiene
  tres tamaños, que se cambian en el menú ··· del propio widget.
- Enseña tu tiempo de hoy y las apps que más has usado, y se pone al día mientras lo ves.
  El botón abre el historial.
- El widget no cuenta: solo lee lo que guarda Bienestar. Si está cerrada, lo dice, y el
  botón la abre.

## Contador flotante

- En «Contador» eliges uno de los ocho sitios de la pantalla. También puedes
  arrastrarlo a donde quieras.
- Si lo quitas, Bienestar sigue contando, avisando y guardando el historial en segundo
  plano. Para abrirla, pulsa su icono junto al reloj de Windows (puede estar en la flecha ^)
  o ábrela otra vez desde Inicio.
- Doble clic en el contador abre Bienestar; clic derecho en él o en el icono, menú.

## Quitarla

- **Instalada:** Configuración > Aplicaciones > Aplicaciones instaladas > Bienestar >
  Desinstalar. Se va todo, también tus límites y tu historial.
- **Suelta:** desactiva «Abrir al encender el PC», en «Ajustes», sal desde el menú y borra el
  `.exe`. Tus datos se quedan en `%LOCALAPPDATA%\Bienestar`: si no los quieres, borra esa
  carpeta.

Tus datos solo están en tu PC. `datos.ini` tiene tus límites y lo de hoy, e `historial.txt`,
una línea por cada día anterior. Los de la instalada están en la carpeta que le da Windows,
dentro de `%LOCALAPPDATA%\Packages`.

## Compilarla

1. Con [Rust](https://rustup.rs) en Windows: `cargo build --release`. Desde WSL, con
   mingw-w64: `cargo build --release --target x86_64-pc-windows-gnu`. Pruebas de la lógica:
   `cargo test`.
2. Copia el `.exe` que sale en `target` a esta carpeta, como `Bienestar.exe`.
3. La primera vez, trae las herramientas de Microsoft para empaquetar. Son 25 MB, de
   nuget.org:

       powershell -ExecutionPolicy Bypass -File paquete\traer-herramientas.ps1

El número de versión se cambia en `Cargo.toml`.

### Probarla instalada en este PC

En Windows, desde esta carpeta:

    powershell -ExecutionPolicy Bypass -File paquete\empaquetar.ps1

Deja `Instalar Bienestar.msix` en la carpeta de fuera. Windows solo lo instala si se fía de su
certificado, que se crea en el PC donde se empaqueta. Hay que añadirlo una vez, en una consola
de administrador, y tener «Windows App Runtime» 2.4 o posterior, de Microsoft:

    certutil -addstore TrustedPeople paquete\Bienestar.cer

Para que Windows deje de fiarse de él, después de desinstalarla y también como administrador:

    certutil -delstore TrustedPeople Bienestar

La clave con la que se firma está en tu usuario de Windows y no se puede copiar a otro
sitio. Si no vas a hacer más pruebas, bórrala también, en PowerShell normal:

    Get-ChildItem Cert:\CurrentUser\My | Where-Object Subject -eq 'CN=Bienestar' | Remove-Item -DeleteKey

### Subirla a la Microsoft Store

1. Haz el paquete. Queda en la carpeta de fuera, como `Bienestar-1.2.3.msix`, y sin firmar,
   porque la firma la pone la Tienda:

       powershell -ExecutionPolicy Bypass -File paquete\empaquetar.ps1 -Tienda

   Los nombres que exige la Tienda van en `paquete/tienda.json`, y salen de «Product
   identity», en Partner Center.
2. Súbelo en Partner Center. Los textos de la ficha están en `paquete/ficha-tienda.md`.

### Qué hay en cada sitio

- `src/registro.rs`: tiempo, límites, avisos y pausas.
- `src/reloj.rs`: escribir un tiempo en horas y minutos.
- `src/alarma.rs`: con qué puede avisar una app.
- `src/catalogo.rs`: qué programa corresponde a cada app.
- `src/programas.rs`: qué programas hay en marcha, preguntándoselo a Windows lo menos posible.
- `src/historial.rs`: lo usado cada día.
- `src/fechas.rs`: días, semanas y sus nombres.
- `src/grafica.rs`: las cuentas del círculo y de las barras.
- `src/sitio.rs`: los sitios del contador.
- `src/tarjeta.rs` y `src/tarjeta.json`: lo que enseña el widget.
- `src/datos.rs`: guardado.
- `src/ventana/`: contador, widget, avisos, dibujo, sonido, vídeo y procesos. La ventana
  principal es `panel.rs`, y en `panel/` está cada una de sus pantallas.
- `paquete/`: la ficha de la app para Windows, sus iconos y el instalador. Los iconos se
  dibujan con `imagenes.py` (Python con Pillow). Lo que trae `traer-herramientas.ps1` es de
  Microsoft, con sus propias condiciones, y no está en el repositorio.
- `docs/`: la web y la página de privacidad que pide la Tienda. Las enseña GitHub Pages.
