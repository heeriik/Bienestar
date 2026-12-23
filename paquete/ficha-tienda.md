# Ficha de la Microsoft Store

Lo que se escribe en Partner Center al enviar una versión. Cada título lleva el nombre del
campo. Los dos últimos textos van en inglés porque los lee quien revisa la app, no el público.

## Short description

```text
Mira en qué se te va el tiempo en el PC y pon un límite a las apps que te enganchan. Al llegar, Bienestar te avisa o las pausa para que descanses. Con historial, contador flotante y widget.
```

## Description

```text
Bienestar te enseña cuánto usas cada app del PC y te ayuda a parar a tiempo.

Abre la ventana y verás tu día repartido por apps en un círculo. Si alguna se te va de las manos, ponle un límite diario, desde 1 minuto. Cuando se acaba, Bienestar hace lo que hayas elegido:

• Pausar un rato: tienes 1 minuto para guardar lo que estés haciendo y la app se minimiza. Descansas 15 minutos, o los que pongas, y el límite vuelve a empezar.
• Pausar hasta el día siguiente: lo mismo, pero hasta las 00:00.
• Solo alarma: suena al llegar y se repite mientras sigas.

Difícil de saltarse
Con el límite en marcha puedes endurecerlo, pero no aflojarlo ni quitarlo hasta las 00:00. Si te equivocas al ponerlo, tienes 10 minutos para corregirlo.

Tu historial
Mira qué usaste cada día y cada semana, y comprueba si vas a menos.

A tu gusto
• Elige con qué te avisa cada app: la alarma clásica, un sonido de Windows, o un sonido o un vídeo tuyo.
• Un contador flotante te dice cuánto te queda. Ponlo donde quieras o escóndelo.
• Un widget enseña tu tiempo de hoy en el panel de Windows 11.

Tus datos se quedan en tu PC
Sin cuentas, sin anuncios y sin conexión a internet. Bienestar apunta qué app tienes delante y durante cuánto tiempo, no lo que haces en ella.

Bienestar solo cuenta mientras está abierta, aunque sea en segundo plano. Para que se abra sola al encender el PC, actívalo en Ajustes.
```

## Product features

Uno por casilla:

```text
Tu tiempo de hoy, repartido por apps en un círculo
Límites diarios para cada app, desde 1 minuto
Al llegar: pausa de un rato, pausa hasta las 00:00 o solo alarma
Tú eliges cuánto dura la pausa y cada cuánto se repite la alarma
Alarmas con un sonido o un vídeo tuyo
Historial por días y por semanas
Contador flotante, donde quieras u oculto
Widget para el panel de Windows 11
Sin cuentas, sin anuncios y sin conexión a internet
```

## Screenshots

En este orden, cada una con su texto:

```text
Hoy: tu día, repartido por apps
Historial: qué usaste cada día y cada semana
Límites: cuánto llevas y cuánto te queda de cada uno
Eliges cuánto tiempo y qué pasa al llegar
Al llegar, te avisa antes de pausar la app
```

## Search terms

Uno por casilla:

```text
tiempo de uso
límite de tiempo
tiempo de pantalla
control de apps
bienestar digital
descansos
concentración
```

## Restricted capabilities: runFullTrust

```text
Bienestar is a classic Win32 desktop app packaged as MSIX, so it needs runFullTrust to run at all. It uses it for the app's only purpose: showing users how long they use each app and helping them stop.

1. Time per app. Once per second it checks which app is in the foreground and counts that second for it. It never reads window contents, window titles or keystrokes. It stops counting after 5 minutes without keyboard or mouse input, unless the app is full screen.

2. Limits. Only for the apps the user picks, after the user sets a daily limit. When the time is up it shows a notice, waits one minute and minimizes that app's window for the break the user chose. For League of Legends it closes the launcher instead, never a match in progress.

3. Floating counter and notification area icon. A small window that stays on top shows the time left. The user can move it or hide it.

4. Widget. The same program is the out-of-process COM server for its Windows 11 widget.

All data stays in the app's local folder on the PC. The app has no network code, accounts, ads or telemetry. It starts with Windows only if the user turns that on in the app (StartupTask, disabled by default).
```

## Notes for certification

```text
The app is in Spanish. It needs no account and no internet connection.

How to try a limit in about 3 minutes:
1. Open Bienestar and leave it open. Then open Notepad and use it for a few seconds, so that Bienestar knows it.
2. Go back to Bienestar. In "Límites", press "Elegir apps", tick Notepad and press "Continuar".
3. Set 00 horas : 01 minutos, keep "Pausar 15 min" selected and press "Guardar".
4. Go back to Notepad and use it. When its minute is over a notice appears, and one minute later Bienestar minimizes Notepad. It does so again if you reopen it, until the break ends.

These are by design, and only for limits the user has set:
- While a limited app is in use, or once its time is up, "Salir" is disabled, and the limit cannot be loosened until midnight, so that users do not skip it on impulse. None of this applies during the first 10 minutes after setting a limit: until then it can be changed or removed, and "Salir" works.
- Bienestar always closes when Windows asks it to (sign out, restart, update), and it can be uninstalled at any time.

Closing the window keeps the app running in the notification area. Right-click its icon there and choose "Salir" to close it.

Widget: Win + W, then +, then Bienestar.
```
