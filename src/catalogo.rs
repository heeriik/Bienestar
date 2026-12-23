//! De un programa o un acceso directo a la clave con la que se cuenta su tiempo.

use crate::registro::LOL;

/// Cosas de Windows que no son apps: ni suman tiempo ni se pueden limitar.
const SISTEMA: [&str; 20] = [
    "applicationframehost.exe",
    "bienestar.exe",
    "consent.exe",
    "dwm.exe",
    "explorer.exe",
    "limitelol.exe",
    "lockapp.exe",
    "logonui.exe",
    "openwith.exe",
    "pickerhost.exe",
    "rundll32.exe",
    "searchapp.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "startmenuexperiencehost.exe",
    "taskmgr.exe",
    "textinputhost.exe",
    "widgetboard.exe",
    "widgets.exe",
];

pub fn es_de_windows(clave: &str) -> bool {
    SISTEMA.contains(&clave)
}

pub const LOL_PARTIDA: &str = "league of legends.exe";

pub fn es_cliente_lol(exe: &str) -> bool {
    ["leagueclient.exe", "leagueclientux.exe", "leagueclientuxrender.exe"].contains(&exe.to_lowercase().as_str())
}

/// Si un programa es de la app de la Tienda que dice Windows (`Nombre_editor!App`). Los que
/// abre esa app llevan su mismo identificador, pero no están en su carpeta.
pub fn es_de_la_app(ruta: &str, id: &str) -> bool {
    let en_la_ruta = |nombre: &str| ruta.to_lowercase().contains(&format!(r"\{}_", nombre.to_lowercase()));
    id.split_once('_').is_some_and(|(nombre, _)| en_la_ruta(nombre))
}

/// Clave de un `.exe` (solo el nombre, sin carpeta). Junta los que son una misma app.
pub fn clave_de_exe(exe: &str) -> Option<String> {
    let e = exe.to_lowercase();
    if es_de_windows(&e) || !e.ends_with(".exe") {
        return None;
    }
    if e == LOL_PARTIDA || es_cliente_lol(&e) {
        return Some(LOL.into());
    }
    Some(if e == "steamwebhelper.exe" { "steam.exe".into() } else { e })
}

/// Clave de un acceso directo del menú Inicio. None si no es una app que limitar.
pub fn clave_de_acceso(nombre: &str, destino: &str, argumentos: &str, windows: &str) -> Option<String> {
    let (d, args, n) = (destino.to_lowercase(), argumentos.to_lowercase(), nombre.to_lowercase());
    // Riot abre todos sus juegos con el mismo programa.
    if args.contains("league_of_legends") {
        return Some(LOL.into());
    }
    if args.contains("launch-product=valorant") {
        return Some("valorant-win64-shipping.exe".into());
    }
    // Discord y otras: "Update.exe --processStart Discord.exe".
    if let Some((_, resto)) = args.split_once("--processstart") {
        let r = resto.trim_start_matches([' ', '=']);
        let exe = match r.strip_prefix('"') {
            Some(entre_comillas) => entre_comillas.split('"').next(),
            None => r.split(' ').next(),
        };
        return clave_de_exe(exe?);
    }
    let exe = d.rsplit(['\\', '/']).next()?;
    let sobra = ["unins", "desinstal", "setup", "_proxy.exe"].iter().any(|s| exe.contains(s) || n.contains(s));
    if sobra || d.starts_with(&windows.to_lowercase()) {
        return None;
    }
    clave_de_exe(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claves() {
        assert_eq!(clave_de_exe("Chrome.EXE").as_deref(), Some("chrome.exe"));
        for e in ["League of Legends.exe", "LeagueClientUx.exe", "LeagueClient.exe"] {
            assert_eq!(clave_de_exe(e).as_deref(), Some(LOL));
        }
        assert_eq!(clave_de_exe("explorer.exe"), None);
        assert_eq!(clave_de_exe("WidgetBoard.exe"), None);
        assert_eq!(clave_de_exe("System"), None);
    }

    #[test]
    fn accesos_directos() {
        let c = |n, d, a| clave_de_acceso(n, d, a, r"C:\Windows");
        let riot = r"C:\Riot Games\Riot Client\RiotClientServices.exe";
        assert_eq!(c("League of Legends", riot, "--launch-product=league_of_legends --launch-patchline=live").as_deref(), Some(LOL));
        assert_eq!(c("VALORANT", riot, "--launch-product=valorant").as_deref(), Some("valorant-win64-shipping.exe"));
        assert_eq!(c("Discord", r"C:\u\Update.exe", "--processStart Discord.exe").as_deref(), Some("discord.exe"));
        assert_eq!(c("X", r"C:\u\Update.exe", "--processStart \"X App.exe\" -a").as_deref(), Some("x app.exe"));
        assert_eq!(c("Google Chrome", r"C:\P\chrome.exe", "").as_deref(), Some("chrome.exe"));
        assert_eq!(c("Uninstall Foo", r"C:\P\foo.exe", ""), None);
        assert_eq!(c("Bloc de notas", r"C:\WINDOWS\system32\notepad.exe", ""), None);
        assert_eq!(c("Manual", r"C:\P\manual.pdf", ""), None);
        assert_eq!(c("Vacío", "", ""), None);
    }

    #[test]
    fn el_identificador_vale_solo_para_los_programas_de_esa_app() {
        let bloc = "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App";
        assert!(es_de_la_app(r"C:\Program Files\WindowsApps\Microsoft.WindowsNotepad_11.0.0.0_x64__8wekyb3d8bbwe\Notepad\Notepad.exe", bloc));
        assert!(es_de_la_app(r"D:\WindowsApps\microsoft.windowsnotepad_11.0.0.0_x64__8wekyb3d8bbwe\Notepad\Notepad.exe", bloc));
        assert!(!es_de_la_app(r"C:\Python\python.exe", bloc)); // lo ha abierto el Bloc de notas
        assert!(!es_de_la_app("", bloc));
        assert!(!es_de_la_app(r"C:\_\python.exe", "sin editor"));
    }
}
