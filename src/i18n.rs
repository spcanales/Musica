//! The app's languages. The English text is the key, so anything without a translation stays readable.
//! `assets/lang/*.txt`: blocks of one line per language, in `Lang::ALL` order, separated by a blank line.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Pt,
    Es,
    Fr,
    No,
    Sv,
    Nl,
    It,
    Uk,
    Zh,
    Ko,
    Ja,
}

impl Lang {
    pub const ALL: [Lang; 12] = [Lang::En, Lang::Pt, Lang::Es, Lang::Fr, Lang::No, Lang::Sv, Lang::Nl, Lang::It, Lang::Uk, Lang::Zh, Lang::Ko, Lang::Ja];

    pub fn code(self) -> &'static str {
        ["en", "pt", "es", "fr", "no", "sv", "nl", "it", "uk", "zh", "ko", "ja"][self as usize]
    }

    /// The language's name in itself.
    pub fn name(self) -> &'static str {
        ["English", "Português", "Español", "Français", "Norsk", "Svenska", "Nederlands", "Italiano", "Українська", "中文", "한국어", "日本語"][self as usize]
    }

    /// From a locale such as "pt_PT.UTF-8", "nb-NO" or "zh-Hans-CN".
    pub fn from_locale(locale: &str) -> Option<Lang> {
        let code = locale.split(['_', '-', '.', '@']).next()?.to_ascii_lowercase();
        let code = match code.as_str() {
            "nb" | "nn" => "no",
            c => c,
        };
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }
}

/// The computer's language, when Senthym has it.
pub fn detect() -> Option<Lang> {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // The variable that decides the language of messages wins; LANGUAGE is a preference list.
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty())?;
        if locale.starts_with("C.") || locale == "C" || locale == "POSIX" {
            return None;
        }
        if let Ok(list) = std::env::var("LANGUAGE") {
            if let Some(l) = list.split(':').find_map(Lang::from_locale) {
                return Some(l);
            }
        }
        Lang::from_locale(&locale)
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    {
        sys_locale::get_locales().find_map(|l| Lang::from_locale(&l))
    }
}

/// The computer's language as a two-letter code, whether or not Senthym is translated into it.
pub fn computer_code() -> Option<String> {
    #[cfg(all(unix, not(target_os = "macos")))]
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty());
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let locale = sys_locale::get_locale();
    let code = locale?.split(['_', '-', '.', '@']).next()?.to_ascii_lowercase();
    (code.len() == 2 || code.len() == 3).then_some(code).filter(|c| c != "c")
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Applies the saved choice: a language code, or empty for the computer's language (English if unknown).
pub fn set(choice: &str) {
    let lang = Lang::ALL.into_iter().find(|l| l.code() == choice).or_else(detect).unwrap_or(Lang::En);
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    Lang::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

const FILES: [&str; 8] = [
    include_str!("../assets/lang/1.txt"),
    include_str!("../assets/lang/2.txt"),
    include_str!("../assets/lang/3.txt"),
    include_str!("../assets/lang/4.txt"),
    include_str!("../assets/lang/5.txt"),
    include_str!("../assets/lang/6.txt"),
    include_str!("../assets/lang/7.txt"),
    include_str!("../assets/lang/8.txt"),
];

fn table() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static TABLE: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut map = HashMap::new();
        for file in FILES {
            let mut block = Vec::with_capacity(Lang::ALL.len());
            // `lines` also strips the CR of a Windows checkout.
            for line in file.lines().chain([""]) {
                if !line.is_empty() {
                    block.push(line);
                } else if !block.is_empty() {
                    map.insert(block[0], std::mem::take(&mut block));
                }
            }
        }
        map
    })
}

fn lookup<'a>(lang: Lang, text: &'a str) -> &'a str {
    if lang == Lang::Es {
        match text {
            "No updates are installed without your confirmation." => return "Musica solo instala la actualización si la confirmas.",
            "About Musica" => return "Acerca de Musica",
            "Update and restart" => return "Actualizar y reiniciar",
            "Check GitHub for updates on startup" => return "Buscar actualizaciones en GitHub al iniciar",
            "Musica will save your queue and restart after installing." => return "Musica guardará la cola y se reiniciará al terminar la instalación.",
            "Verifying and installing…" => return "Verificando e instalando…",
            "Update installed. Reopen Musica to finish." => return "Actualización instalada. Vuelve a abrir Musica para terminar.",
            "No compatible package for Musica {} yet." => return "Todavía no hay un paquete compatible de Musica {}.",
            "This update is not compatible with your installation." => return "Esta actualización no es compatible con tu instalación.",
            "The update package size is invalid." => return "El tamaño de la actualización no es válido.",
            "The update has no valid checksum." => return "La actualización no tiene una suma de verificación válida.",
            "The signature of the new app is invalid." => return "La firma de la nueva app no es válida.",
            "Move Musica to your Applications folder and try again." => return "Mueve Musica a tu carpeta Aplicaciones y vuelve a intentarlo.",
            "The update could not be unpacked." => return "No se pudo descomprimir la actualización.",
            "Could not replace Musica ({})." => return "No se pudo reemplazar Musica ({}).",
            "Restore the original app from {}" => return "Recupera la app anterior desde {}",
            "Install pkexec to authorize updates on Debian." => return "Instala pkexec para autorizar las actualizaciones en Debian.",
            "Update cancelled." => return "Actualización cancelada.",
            "Stream interrupted. Press Play to retry." => return "Se interrumpió la conexión. Pulsa Reproducir para reintentar.",
            "Couldn't decode the audio file." => return "No se pudo decodificar el archivo de audio.",
            "Couldn't seek in this file." => return "No se pudo cambiar la posición en este archivo.",
            "Could not authorize the update. Check that your desktop's Polkit agent is running and try again." => return "No se pudo autorizar la actualización. Comprueba que el agente de Polkit de tu escritorio esté activo y vuelve a intentarlo.",
            "Debian could not install the update. Please try again." => return "Debian no pudo instalar la actualización. Vuelve a intentarlo.",
            "Download status" => return "Descarga",
            "Not downloaded" => return "Sin descargar",
            "Queued" => return "En cola",
            "Retry download" => return "Reintentar",
            "Local file" => return "Archivo local",
            "Online only" => return "Solo en línea",
            "{} of {}" => return "{} de {}",
            "{} of {} downloaded" => return "{} de {} descargadas",
            "Pending: {}" => return "Pendientes · {}",
            "Failed: {}" => return "Fallidas · {}",
            "Download missing tracks" => return "Descargar las que faltan",
            "Quick start" => return "Inicio rápido",
            "Prepare the first search results, hovered tracks and next audio in memory." => return "Prepara en memoria los primeros resultados, la pista bajo el cursor y la siguiente de la cola.",
            "Type in the search bar and press Enter." => return "Escribe en la barra de búsqueda y pulsa Intro.",
            "Listen online" => return "Escuchar en línea",
            "On this Mac" => return "En este Mac",
            "Your music" => return "Tu música",
            "Drag files or folders from Finder" => return "Arrastra archivos o carpetas desde Finder",
            "Drop to import" => return "Suelta para importar",
            "Sleep timer" => return "Temporizador",
            "Sleep timer finished" => return "Temporizador finalizado",
            "Scan folders for new music" => return "Buscar música nueva en las carpetas",
            "Play directly from your Mac without copying files." => return "Se reproduce desde tu Mac sin copiar los archivos.",
            "Explore online" => return "Explorar en línea",
            "{} paths could not be read" => return "No se pudieron leer {} rutas",
            "20,000 songs imported. Scan again to continue." => return "Se importaron 20.000 pistas. Vuelve a escanear para continuar.",
            "{} songs · {} h {} min" => return "{} canciones · {} h {} min",
            "No results" => return "Sin resultados",
            "Clear" => return "Borrar",
            _ => {}
        }
    }
    if lang == Lang::En {
        return text;
    }
    table().get(text).and_then(|row| row.get(lang as usize)).copied().unwrap_or(text)
}

pub fn tr(text: &str) -> &str {
    lookup(current(), text)
}

fn fill(pattern: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut parts = pattern.split("{}");
    out.push_str(parts.next().unwrap_or(""));
    for (i, part) in parts.enumerate() {
        if let Some(a) = args.get(i) {
            out.push_str(&a.to_string());
        }
        out.push_str(part);
    }
    out
}

/// `tr` for a sentence with `{}` places.
pub fn trf(text: &str, args: &[&dyn Display]) -> String {
    fill(tr(text), args)
}

/// Text naming a shortcut, with the key the system really uses.
pub fn keys(text: &str) -> String {
    let t = tr(text);
    if cfg!(target_os = "macos") { t.replace("Ctrl+", "⌘") } else { t.to_string() }
}

/// A service's subtitle ("Song • Artist"): only the leading kind word is translated.
pub fn sub(text: &str) -> String {
    match text.split_once(" • ") {
        Some((kind, rest)) if matches!(kind, "Song" | "Video" | "Album" | "Single" | "Artist" | "Playlist" | "Episode" | "Podcast") => format!("{} • {rest}", tr(kind)),
        _ if matches!(text, "Song" | "Video" | "Album" | "Single" | "Artist" | "Playlist" | "Episode" | "Podcast") => tr(text).to_string(),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_every_language_and_the_same_places() {
        assert!(table().len() > 450);
        for (key, row) in table() {
            assert_eq!(row.len(), Lang::ALL.len(), "{key}");
            for v in row {
                assert_eq!(v.matches("{}").count(), key.matches("{}").count(), "{key}: {v}");
            }
        }
    }

    #[test]
    fn locales_map_to_languages() {
        assert_eq!(Lang::from_locale("pt_PT.UTF-8"), Some(Lang::Pt));
        assert_eq!(Lang::from_locale("nb-NO"), Some(Lang::No));
        assert_eq!(Lang::from_locale("zh-Hans-CN"), Some(Lang::Zh));
        assert_eq!(Lang::from_locale("de_DE"), None);
    }

    #[test]
    fn translates_fills_and_falls_back() {
        assert_eq!(lookup(Lang::Fr, "Settings"), "Réglages");
        assert_eq!(lookup(Lang::Fr, "a song title"), "a song title");
        assert_eq!(fill(lookup(Lang::Es, "Added to {}"), &[&"Mix"]), "Añadida a Mix");
    }
}
