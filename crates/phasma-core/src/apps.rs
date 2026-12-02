//! Applications installées (LNX-30) : lecture des fichiers `.desktop` (spécification
//! freedesktop « Desktop Entry », version 1.5) et transformation de `Exec` en ligne de commande.
//!
//! Pur : on reçoit le texte du fichier et son identifiant ; la recherche des fichiers dans les
//! dossiers XDG se fait dans `phasma-shell`.

use std::collections::HashMap;

use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum AppError {
    #[error("pas de groupe [Desktop Entry]")]
    NoGroup,
    #[error("type « {0} » : seul Application se lance")]
    NotAnApplication(String),
    #[error("clé obligatoire absente : {0}")]
    Missing(&'static str),
    #[error("Exec invalide : {0}")]
    BadExec(String),
}

/// Une application lisible dans le lanceur.
#[derive(Debug, Clone, PartialEq)]
pub struct DesktopEntry {
    /// Identifiant freedesktop : chemin sous `applications/`, `/` remplacés par `-`, sans
    /// `.desktop` (ex. `org.mozilla.firefox`). Sert de clé dans les pages.
    pub id: String,
    /// Nom traduit dans la langue de l'utilisateur.
    pub name: String,
    pub generic_name: Option<String>,
    pub comment: Option<String>,
    /// Nom d'icône du thème, ou chemin absolu.
    pub icon: Option<String>,
    pub exec: Option<String>,
    pub try_exec: Option<String>,
    pub path: Option<String>,
    pub terminal: bool,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub no_display: bool,
    pub hidden: bool,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    /// Lançable par D-Bus (`DBusActivatable=true`) : `Exec` peut alors manquer.
    pub dbus_activatable: bool,
}

/// Langues à essayer pour `Name[…]`, de la plus précise à la moins précise, d'après une valeur
/// de `LC_MESSAGES` / `LANG` (`fr_CA.UTF-8@euro` → `fr_CA@euro`, `fr_CA`, `fr@euro`, `fr`).
pub fn locale_candidates(lang: &str) -> Vec<String> {
    let (rest, modifier) = match lang.split_once('@') {
        Some((r, m)) => (r, Some(m)),
        None => (lang, None),
    };
    let rest = rest.split('.').next().unwrap_or("");
    let (language, country) = match rest.split_once('_') {
        Some((l, c)) => (l, Some(c)),
        None => (rest, None),
    };
    if language.is_empty() || language == "C" || language == "POSIX" {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let (Some(c), Some(m)) = (country, modifier) {
        out.push(format!("{language}_{c}@{m}"));
    }
    if let Some(c) = country {
        out.push(format!("{language}_{c}"));
    }
    if let Some(m) = modifier {
        out.push(format!("{language}@{m}"));
    }
    out.push(language.to_string());
    out
}

/// Identifiant d'un fichier d'après son chemin relatif au dossier `applications/`
/// (`kde/konsole.desktop` → `kde-konsole`).
pub fn desktop_file_id(relative: &str) -> String {
    relative
        .trim_end_matches(".desktop")
        .trim_start_matches('/')
        .replace('/', "-")
}

/// Annule les échappements d'une valeur de chaîne (`\s`, `\n`, `\t`, `\r`, `\\`).
fn unescape_value(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            // Échappement inconnu (`\;` dans une liste, `\"` dans Exec…) : gardé tel quel.
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Liste séparée par `;` (`\;` est un `;` littéral), éléments vides ignorés.
fn split_list(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(';') => cur.push(';'),
                Some(o) => {
                    cur.push('\\');
                    cur.push(o);
                }
                None => cur.push('\\'),
            },
            ';' => {
                if !cur.is_empty() {
                    out.push(unescape_value(&cur));
                }
                cur.clear();
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(unescape_value(&cur));
    }
    out
}

impl DesktopEntry {
    /// Lit le groupe `[Desktop Entry]` de `text`. `locales` vient de [`locale_candidates`].
    pub fn parse(id: &str, text: &str, locales: &[String]) -> Result<Self, AppError> {
        // Clés du groupe principal : « clé » ou « clé[langue] » → valeur brute.
        let mut keys: HashMap<&str, &str> = HashMap::new();
        let mut in_group = false;
        let mut seen_group = false;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                in_group = line == "[Desktop Entry]";
                seen_group |= in_group;
                continue;
            }
            if !in_group {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                // Le premier gagne (une clé répétée est une erreur de fichier, sans gravité).
                keys.entry(k.trim()).or_insert(v.trim());
            }
        }
        if !seen_group {
            return Err(AppError::NoGroup);
        }
        let ty = keys.get("Type").copied().unwrap_or("");
        if ty != "Application" {
            return Err(AppError::NotAnApplication(ty.to_string()));
        }
        let localized = |key: &str| -> Option<String> {
            locales
                .iter()
                .find_map(|l| keys.get(format!("{key}[{l}]").as_str()))
                .or_else(|| keys.get(key))
                .map(|v| unescape_value(v))
        };
        let plain = |key: &str| keys.get(key).map(|v| unescape_value(v));
        let flag = |key: &str| keys.get(key).is_some_and(|v| *v == "true");
        let list = |key: &str| keys.get(key).map(|v| split_list(v)).unwrap_or_default();
        let localized_list = |key: &str| -> Vec<String> {
            locales
                .iter()
                .find_map(|l| keys.get(format!("{key}[{l}]").as_str()))
                .or_else(|| keys.get(key))
                .map(|v| split_list(v))
                .unwrap_or_default()
        };
        let entry = Self {
            id: id.to_string(),
            name: localized("Name").ok_or(AppError::Missing("Name"))?,
            generic_name: localized("GenericName"),
            comment: localized("Comment"),
            icon: localized("Icon").filter(|s| !s.is_empty()),
            exec: plain("Exec").filter(|s| !s.is_empty()),
            try_exec: plain("TryExec").filter(|s| !s.is_empty()),
            path: plain("Path").filter(|s| !s.is_empty()),
            terminal: flag("Terminal"),
            categories: list("Categories"),
            keywords: localized_list("Keywords"),
            no_display: flag("NoDisplay"),
            hidden: flag("Hidden"),
            only_show_in: list("OnlyShowIn"),
            not_show_in: list("NotShowIn"),
            dbus_activatable: flag("DBusActivatable"),
        };
        // Une entrée masquée n'est jamais lancée : Exec peut manquer (ex. qemu.desktop d'Ubuntu).
        if entry.exec.is_none() && !entry.dbus_activatable && !entry.no_display && !entry.hidden {
            return Err(AppError::Missing("Exec"));
        }
        Ok(entry)
    }

    /// À montrer dans le lanceur du bureau `desktops` (valeur de `XDG_CURRENT_DESKTOP`,
    /// séparée par `:`, par ex. `COSMIC`).
    pub fn shown_in(&self, desktops: &str) -> bool {
        if self.no_display || self.hidden {
            return false;
        }
        let current: Vec<&str> = desktops.split(':').filter(|d| !d.is_empty()).collect();
        let matches = |list: &[String]| list.iter().any(|d| current.contains(&d.as_str()));
        if !self.only_show_in.is_empty() && !matches(&self.only_show_in) {
            return false;
        }
        !matches(&self.not_show_in)
    }

    /// Texte sur lequel chercher (nom, nom générique, mots-clés), en minuscules.
    pub fn search_text(&self) -> String {
        let mut s = self.name.to_lowercase();
        for extra in self.generic_name.iter().chain(&self.keywords) {
            s.push('\n');
            s.push_str(&extra.to_lowercase());
        }
        s
    }

    /// Ligne de commande à lancer sans fichier ni URL : `Exec` découpé en arguments, codes de
    /// champ remplacés (`%i`, `%c`, `%k`) ou retirés (`%f`, `%u`…). `location` est le chemin du
    /// fichier `.desktop` (pour `%k`).
    pub fn command(&self, location: &str) -> Result<Vec<String>, AppError> {
        let exec = self.exec.as_deref().ok_or(AppError::Missing("Exec"))?;
        let mut out = Vec::new();
        for arg in split_exec(exec)? {
            match arg.as_str() {
                "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
                "%i" => {
                    if let Some(icon) = &self.icon {
                        out.push("--icon".into());
                        out.push(icon.clone());
                    }
                }
                _ => {
                    let expanded = expand_codes(&arg, &self.name, location)?;
                    out.push(expanded);
                }
            }
        }
        if out.is_empty() {
            return Err(AppError::BadExec("aucun programme".into()));
        }
        Ok(out)
    }
}

/// Remplace les codes de champ à l'intérieur d'un argument (`%%`, `%c`, `%k` ; les codes de
/// fichier ou d'URL disparaissent).
fn expand_codes(arg: &str, name: &str, location: &str) -> Result<String, AppError> {
    let mut out = String::with_capacity(arg.len());
    let mut chars = arg.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('c') => out.push_str(name),
            Some('k') => out.push_str(location),
            Some('f' | 'F' | 'u' | 'U' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm' | 'i') => {}
            Some(o) => return Err(AppError::BadExec(format!("code de champ inconnu %{o}"))),
            None => return Err(AppError::BadExec("% seul en fin d'argument".into())),
        }
    }
    Ok(out)
}

/// Découpe `Exec` en arguments : espaces hors guillemets doubles ; entre guillemets, `\"`,
/// `` \` ``, `\$` et `\\` sont des caractères littéraux.
fn split_exec(exec: &str) -> Result<Vec<String>, AppError> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut has_arg = false;
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (false, ' ' | '\t') => {
                if has_arg {
                    args.push(std::mem::take(&mut cur));
                    has_arg = false;
                }
            }
            (false, '"') => {
                quoted = true;
                has_arg = true;
            }
            (true, '"') => quoted = false,
            (true, '\\') => match chars.next() {
                Some(e @ ('"' | '`' | '$' | '\\')) => cur.push(e),
                Some(o) => {
                    cur.push('\\');
                    cur.push(o);
                }
                None => return Err(AppError::BadExec("\\ en fin de ligne".into())),
            },
            (_, c) => {
                cur.push(c);
                has_arg = true;
            }
        }
    }
    if quoted {
        return Err(AppError::BadExec("guillemet non fermé".into()));
    }
    if has_arg {
        args.push(cur);
    }
    Ok(args)
}

/// Garde la première entrée de chaque identifiant (les dossiers sont donnés du plus prioritaire
/// au moins prioritaire, comme `XDG_DATA_HOME` puis `XDG_DATA_DIRS`), puis trie par nom.
/// Une entrée cachée (`Hidden=true`) masque aussi les suivantes du même identifiant. Un fichier
/// illisible n'arrive pas ici : il ne masque donc pas une copie valide moins prioritaire.
pub fn merge(entries: impl IntoIterator<Item = DesktopEntry>, desktops: &str) -> Vec<DesktopEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<DesktopEntry> = entries
        .into_iter()
        .filter(|e| seen.insert(e.id.clone()))
        .filter(|e| e.shown_in(desktops))
        .collect();
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fr() -> Vec<String> {
        locale_candidates("fr_CA.UTF-8")
    }

    const FIREFOX: &str = "[Desktop Entry]
Version=1.0
Name=Firefox
Name[fr]=Navigateur Firefox
GenericName=Web Browser
GenericName[fr]=Navigateur web
Comment=Browse the Web
Exec=/usr/lib/firefox/firefox %u
Icon=firefox
Terminal=false
Type=Application
Categories=GNOME;GTK;Network;WebBrowser;
Keywords=Internet;WWW;Browser;Web;Explorer
Keywords[fr]=internet;web;navigateur;

[Desktop Action new-window]
Name=New Window
Exec=/usr/lib/firefox/firefox --new-window %u
";

    #[test]
    fn locales_from_most_to_least_precise() {
        assert_eq!(
            locale_candidates("fr_CA.UTF-8@euro"),
            ["fr_CA@euro", "fr_CA", "fr@euro", "fr"]
        );
        assert_eq!(locale_candidates("fr_FR.UTF-8"), ["fr_FR", "fr"]);
        assert_eq!(locale_candidates("de"), ["de"]);
        assert!(locale_candidates("C.UTF-8").is_empty());
        assert!(locale_candidates("").is_empty());
    }

    #[test]
    fn reads_a_real_entry_in_french() {
        let e = DesktopEntry::parse("firefox", FIREFOX, &fr()).unwrap();
        assert_eq!(e.name, "Navigateur Firefox");
        assert_eq!(e.generic_name.as_deref(), Some("Navigateur web"));
        assert_eq!(e.comment.as_deref(), Some("Browse the Web"));
        assert_eq!(e.icon.as_deref(), Some("firefox"));
        assert_eq!(e.categories, ["GNOME", "GTK", "Network", "WebBrowser"]);
        assert_eq!(e.keywords, ["internet", "web", "navigateur"]);
        // Les actions (« Nouvelle fenêtre ») ne remplacent pas l'Exec principal.
        assert_eq!(
            e.command("/x.desktop").unwrap(),
            ["/usr/lib/firefox/firefox"]
        );
        assert!(e.search_text().contains("navigateur web"));
    }

    #[test]
    fn english_without_locale() {
        let e = DesktopEntry::parse("firefox", FIREFOX, &[]).unwrap();
        assert_eq!(e.name, "Firefox");
        assert_eq!(e.keywords[0], "Internet");
    }

    #[test]
    fn rejects_what_cannot_be_launched() {
        let link = "[Desktop Entry]\nType=Link\nName=Doc\nURL=https://example.org\n";
        assert_eq!(
            DesktopEntry::parse("doc", link, &[]),
            Err(AppError::NotAnApplication("Link".into()))
        );
        assert_eq!(
            DesktopEntry::parse("x", "Name=X\n", &[]),
            Err(AppError::NoGroup)
        );
        let no_exec = "[Desktop Entry]\nType=Application\nName=X\n";
        assert_eq!(
            DesktopEntry::parse("x", no_exec, &[]),
            Err(AppError::Missing("Exec"))
        );
        let masked = "[Desktop Entry]\nType=Application\nName=X\nNoDisplay=true\n";
        assert!(DesktopEntry::parse("x", masked, &[]).is_ok());
        // Lançable par D-Bus : Exec facultatif.
        let dbus = "[Desktop Entry]\nType=Application\nName=X\nDBusActivatable=true\n";
        assert!(DesktopEntry::parse("x", dbus, &[]).is_ok());
    }

    fn entry(exec: &str) -> DesktopEntry {
        let text =
            format!("[Desktop Entry]\nType=Application\nName=Mon App\nIcon=mon-app\nExec={exec}\n");
        DesktopEntry::parse("mon-app", &text, &[]).unwrap()
    }

    #[test]
    fn exec_quoting_and_field_codes() {
        assert_eq!(
            entry(r#"flatpak run --branch=stable org.gnome.Maps @@u %U @@"#)
                .command("/a.desktop")
                .unwrap(),
            [
                "flatpak",
                "run",
                "--branch=stable",
                "org.gnome.Maps",
                "@@u",
                "@@"
            ]
        );
        assert_eq!(
            entry(r#""/opt/Mon Appli/bin" --titre "dit \"bonjour\" \$HOME" %F"#)
                .command("/a.desktop")
                .unwrap(),
            ["/opt/Mon Appli/bin", "--titre", r#"dit "bonjour" $HOME"#]
        );
        assert_eq!(
            entry("app %i --nom=%c --fichier=%k 100%%")
                .command("/usr/share/applications/a.desktop")
                .unwrap(),
            [
                "app",
                "--icon",
                "mon-app",
                "--nom=Mon App",
                "--fichier=/usr/share/applications/a.desktop",
                "100%"
            ]
        );
        // `\s` de la valeur est un espace, mais à l'intérieur d'un argument.
        assert_eq!(entry(r#""a\sb" c"#).command("").unwrap(), ["a b", "c"]);
        assert!(matches!(
            entry(r#""ouvert"#).command(""),
            Err(AppError::BadExec(_))
        ));
        assert!(matches!(
            entry("app %z").command(""),
            Err(AppError::BadExec(_))
        ));
        assert!(matches!(entry("%U").command(""), Err(AppError::BadExec(_))));
    }

    #[test]
    fn visibility_rules() {
        let mut e = entry("app");
        assert!(e.shown_in("COSMIC"));
        e.only_show_in = vec!["GNOME".into()];
        assert!(!e.shown_in("COSMIC"));
        assert!(e.shown_in("ubuntu:GNOME"));
        e.only_show_in.clear();
        e.not_show_in = vec!["COSMIC".into()];
        assert!(!e.shown_in("pop:COSMIC"));
        e.not_show_in.clear();
        e.no_display = true;
        assert!(!e.shown_in("COSMIC"));
    }

    #[test]
    fn lists_with_escaped_semicolons() {
        assert_eq!(split_list(r"a;b\;c;;d"), ["a", "b;c", "d"]);
    }

    #[test]
    fn ids_and_precedence() {
        assert_eq!(desktop_file_id("kde/konsole.desktop"), "kde-konsole");
        assert_eq!(desktop_file_id("firefox.desktop"), "firefox");
        let user = DesktopEntry {
            name: "Ma version".into(),
            ..entry("app")
        };
        let mut hidden = entry("autre");
        hidden.id = "cachee".into();
        hidden.hidden = true;
        let mut system_copy = entry("autre");
        system_copy.id = "cachee".into();
        let mut zed = entry("z");
        zed.id = "zed".into();
        zed.name = "aaa".into();
        let all = merge([user, hidden, entry("app"), system_copy, zed], "COSMIC");
        // L'entrée de l'utilisateur masque celle du système ; « Hidden » masque l'identifiant
        // partout ; tri par nom sans tenir compte de la casse.
        let names: Vec<_> = all.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["aaa", "Ma version"]);
    }
}
