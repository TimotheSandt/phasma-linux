//! Lanceur PHASMA (LNX-74) sans interface : recherche dans les apps, les Screen States et les
//! pages, catégories des apps (grille LA1), fichiers récents (menu de la barre LA4).

use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

/// Socket où l'accueil attend `phasma-shell launcher` (touche Super), dans `$XDG_RUNTIME_DIR`.
pub const SOCKET_NAME: &str = "phasma-lanceur.sock";
/// Message envoyé : montrer le lanceur, ou le cacher s'il est montré.
pub const TOGGLE: &[u8] = b"basculer";
/// Message envoyé par `phasma-shell dashboard` (Super + W) : montrer ou cacher le tableau de
/// bord des widgets (WD4, LNX-75), sur le même socket.
pub const DASHBOARD: &[u8] = b"tableau";

pub fn socket_path(runtime_dir: Option<&str>) -> Option<PathBuf> {
    runtime_dir
        .filter(|d| d.starts_with('/'))
        .map(|d| PathBuf::from(d).join(SOCKET_NAME))
}

/// Socket de l'accueil pris par `claim_socket`. Rendu (fichier effacé) quand il est lâché, mais
/// seulement si le fichier est toujours le sien : un successeur qui l'a déjà repris le garde.
#[derive(Debug)]
pub struct Claimed {
    pub socket: UnixDatagram,
    path: PathBuf,
    inode: Option<u64>,
}

impl Drop for Claimed {
    fn drop(&mut self) {
        use std::os::unix::fs::MetadataExt;
        let ours = std::fs::metadata(&self.path).ok().map(|m| m.ino()) == self.inode;
        if ours && self.inode.is_some() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Prend le socket de l'accueil. Un fichier laissé par un accueil arrêté est remplacé ; un
/// accueil qui écoute encore le garde (erreur `AddrInUse`) : le dernier lancé ne vole plus les
/// demandes du premier (revue de #44).
pub fn claim_socket(path: &Path) -> io::Result<Claimed> {
    use std::os::unix::fs::MetadataExt;
    let socket = match UnixDatagram::bind(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
            if UnixDatagram::unbound()?.connect(path).is_ok() {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "un autre accueil écoute déjà",
                ));
            }
            std::fs::remove_file(path)?;
            UnixDatagram::bind(path)?
        }
        Err(e) => return Err(e),
    };
    Ok(Claimed {
        socket,
        path: path.to_path_buf(),
        inode: std::fs::metadata(path).ok().map(|m| m.ino()),
    })
}

/// `claim_socket`, en attendant jusqu'à `wait` qu'un écouteur qui s'en va rende le socket : un
/// abonnement relancé trouve parfois l'ancien fil pas encore réveillé (revue de #53).
pub fn claim_socket_within(path: &Path, wait: std::time::Duration) -> io::Result<Claimed> {
    let until = std::time::Instant::now() + wait;
    loop {
        match claim_socket(path) {
            Err(e) if e.kind() == io::ErrorKind::AddrInUse && std::time::Instant::now() < until => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            other => return other,
        }
    }
}

/// Texte comparable : minuscules, sans accents courants, espaces simples.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            'œ' => {
                out.push('o');
                'e'
            }
            'æ' => {
                out.push('a');
                'e'
            }
            c if c.is_whitespace() || c == '-' || c == '_' || c == '.' => ' ',
            c => c,
        };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        out.push(c);
    }
    out.trim_end().to_string()
}

/// Score d'un texte pour une recherche (plus haut = mieux), `None` s'il ne correspond pas :
/// texte égal, puis début du texte, début d'un mot, morceau du texte, enfin lettres dans
/// l'ordre (« lbo » trouve « LibreOffice »).
pub fn score(query: &str, text: &str) -> Option<u32> {
    let (q, t) = (normalize(query), normalize(text));
    if q.is_empty() {
        return Some(1);
    }
    if t == q {
        return Some(1000);
    }
    if t.starts_with(&q) {
        return Some(800);
    }
    if t.split(' ').any(|w| w.starts_with(&q)) {
        return Some(600);
    }
    if t.contains(&q) {
        return Some(400);
    }
    // Lettres dans l'ordre, à partir du début d'un mot (sinon trop de bruit).
    let letters: Vec<char> = q.chars().filter(|c| *c != ' ').collect();
    let starts = t
        .char_indices()
        .filter(|(i, _)| *i == 0 || t[..*i].ends_with(' '))
        .map(|(i, _)| i);
    for start in starts {
        let mut chars = t[start..].chars().filter(|c| *c != ' ');
        if chars.next() == letters.first().copied()
            && letters[1..].iter().all(|c| chars.any(|x| x == *c))
        {
            return Some(100);
        }
    }
    None
}

/// Une entrée cherchable : son nom, puis d'autres textes (nom générique, mots-clés), moins
/// importants.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<K> {
    pub key: K,
    pub name: String,
    pub extra: Vec<String>,
    /// Ajouté au score (ex. les Screen States avant les apps à score égal).
    pub boost: u32,
}

/// Entrées qui correspondent, de la meilleure à la moins bonne, puis par nom.
pub fn search<K: Clone>(query: &str, entries: &[Entry<K>], limit: usize) -> Vec<K> {
    let mut hits: Vec<(u32, String, &K)> = entries
        .iter()
        .filter_map(|e| {
            let best = score(query, &e.name)
                .into_iter()
                .chain(
                    e.extra
                        .iter()
                        .filter_map(|x| score(query, x).map(|s| s / 2)),
                )
                .max()?;
            Some((best + e.boost, normalize(&e.name), &e.key))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    hits.into_iter().take(limit).map(|h| h.2.clone()).collect()
}

/// Catégories de la grille LA1 (catégories principales freedesktop).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Internet,
    Office,
    Media,
    Graphics,
    Development,
    Games,
    Education,
    Science,
    Utilities,
    System,
    Settings,
}

impl Category {
    pub const ALL: [Category; 11] = [
        Category::Internet,
        Category::Office,
        Category::Media,
        Category::Graphics,
        Category::Development,
        Category::Games,
        Category::Education,
        Category::Science,
        Category::Utilities,
        Category::System,
        Category::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Internet => "Internet",
            Category::Office => "Bureautique",
            Category::Media => "Son et vidéo",
            Category::Graphics => "Graphisme",
            Category::Development => "Développement",
            Category::Games => "Jeux",
            Category::Education => "Éducation",
            Category::Science => "Sciences",
            Category::Utilities => "Accessoires",
            Category::System => "Système",
            Category::Settings => "Réglages",
        }
    }

    /// Catégorie d'une app d'après ses `Categories=` (la première reconnue).
    pub fn of(categories: &[String]) -> Option<Category> {
        categories.iter().find_map(|c| {
            Some(match c.as_str() {
                "Network" | "WebBrowser" | "Email" | "Chat" => Category::Internet,
                "Office" => Category::Office,
                "AudioVideo" | "Audio" | "Video" => Category::Media,
                "Graphics" => Category::Graphics,
                "Development" => Category::Development,
                "Game" => Category::Games,
                "Education" => Category::Education,
                "Science" => Category::Science,
                "Utility" => Category::Utilities,
                "System" => Category::System,
                "Settings" => Category::Settings,
                _ => return None,
            })
        })
    }
}

/// Un fichier récent (`recently-used.xbel`).
#[derive(Debug, Clone, PartialEq)]
pub struct RecentFile {
    /// Adresse `file://…` telle qu'écrite.
    pub uri: String,
    /// Nom affiché (dernier morceau du chemin, décodé).
    pub name: String,
    /// Date de modification, au format ISO (comparée comme texte).
    pub modified: String,
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = tag[start..].find('"')?;
    Some(&tag[start..start + len])
}

fn unescape_xml(s: &str) -> String {
    s.replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Décode les `%XX` d'une adresse (octets UTF-8).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        let digit = |k: usize| b.get(k).copied().and_then(hex);
        if b[i] == b'%'
            && let (Some(h), Some(l)) = (digit(i + 1), digit(i + 2))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Nom affiché d'un fichier local (`file://…`) : dernier morceau de l'adresse, décodé. `None`
/// pour une autre adresse ou un dossier.
pub fn file_name(uri: &str) -> Option<String> {
    let path = uri.strip_prefix("file://")?;
    let name = percent_decode(path.rsplit('/').next()?);
    (!name.is_empty()).then_some(name)
}

/// Les `limit` fichiers locaux les plus récents d'un `recently-used.xbel`.
pub fn recent_files(xbel: &str, limit: usize) -> Vec<RecentFile> {
    let mut out: Vec<RecentFile> = xbel
        .split("<bookmark ")
        .skip(1)
        .filter_map(|chunk| {
            let tag = format!(" {}", &chunk[..chunk.find('>')?]);
            let uri = unescape_xml(attr(&tag, "href")?);
            let name = file_name(&uri)?;
            let modified = attr(&tag, "modified").unwrap_or_default().to_string();
            Some(RecentFile {
                uri,
                name,
                modified,
            })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_drops_case_accents_and_separators() {
        assert_eq!(
            normalize("  Éditeur  de-Texte_œuvre "),
            "editeur de texte oeuvre"
        );
        assert_eq!(normalize("Paramètres"), "parametres");
    }

    #[test]
    fn scores_rank_exact_prefix_word_substring_letters() {
        assert_eq!(score("firefox", "Firefox"), Some(1000));
        assert_eq!(score("fire", "Firefox"), Some(800));
        assert_eq!(score("off", "LibreOffice Writer"), Some(400));
        assert_eq!(score("wri", "LibreOffice Writer"), Some(600));
        assert_eq!(score("lbo", "LibreOffice"), Some(100));
        assert_eq!(
            score("ter", "Éditeur de texte"),
            None,
            "lettres hors début de mot"
        );
        assert_eq!(score("parametres", "Paramètres"), Some(1000));
        assert_eq!(score("zz", "Firefox"), None);
        assert_eq!(score("", "Firefox"), Some(1), "sans recherche, tout");
    }

    #[test]
    fn search_orders_and_uses_keywords() {
        let e = |k: &'static str, n: &str, extra: &[&str], boost| Entry {
            key: k,
            name: n.into(),
            extra: extra.iter().map(|s| s.to_string()).collect(),
            boost,
        };
        let entries = vec![
            e("files", "Fichiers", &["explorateur", "dossier"], 0),
            e("term", "Terminal", &["console"], 0),
            e("text", "Éditeur de texte", &[], 0),
            e("course", "Course F1", &[], 50),
            e("ter", "Terre", &[], 0),
        ];
        assert_eq!(search("ter", &entries, 10), vec!["term", "ter"]);
        assert_eq!(search("console", &entries, 10), vec!["term"], "mot-clé");
        assert_eq!(search("e", &entries, 2).len(), 2, "limite");
        // Les états passent devant à score égal (boost).
        assert_eq!(search("c", &entries, 1), vec!["course"]);
    }

    #[test]
    fn categories() {
        let c = |v: &[&str]| Category::of(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            c(&["GTK", "Network", "WebBrowser"]),
            Some(Category::Internet)
        );
        assert_eq!(c(&["Audio", "Player"]), Some(Category::Media));
        assert_eq!(c(&["X-Foo"]), None);
        assert_eq!(Category::Utilities.label(), "Accessoires");
    }

    #[test]
    fn recent_files_newest_first_decoded() {
        let xbel = r#"<?xml version="1.0"?><xbel>
  <bookmark href="file:///home/a/T%C3%A9l%C3%A9chargements/vieux.pdf" added="x" modified="2026-10-31T23:39:18Z" visited="x">
  </bookmark>
  <bookmark href="file:///home/a/rapport%20final.odt" modified="2026-11-06T00:07:46Z">
  </bookmark>
  <bookmark href="https://exemple.fr/page" modified="2026-12-01T00:00:00Z"></bookmark>
  <bookmark href="file:///home/a/Tom&amp;Jerry.txt" modified="2026-11-01T00:00:00Z"></bookmark>
</xbel>"#;
        let r = recent_files(xbel, 10);
        let names: Vec<&str> = r.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["rapport final.odt", "Tom&Jerry.txt", "vieux.pdf"]
        );
        assert_eq!(r[0].uri, "file:///home/a/rapport%20final.odt");
        assert_eq!(recent_files(xbel, 1).len(), 1);
        assert!(recent_files("pas du xml", 5).is_empty());
    }

    #[test]
    fn file_name_reads_any_local_uri() {
        // Revue de #44 : un « " » ou un « > » dans l'adresse cassait le nom affiché.
        assert_eq!(
            file_name("file:///tmp/a\"b>c%20d.txt").as_deref(),
            Some("a\"b>c d.txt")
        );
        assert_eq!(
            file_name("file:///home/a/rapport.odt").as_deref(),
            Some("rapport.odt")
        );
        assert_eq!(file_name("https://exemple.fr/page"), None);
        assert_eq!(file_name("file:///home/a/"), None);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("phasma-lanceur-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn claim_socket_keeps_a_live_home_and_replaces_a_stale_one() {
        let dir = temp_dir("claim");
        let path = dir.join(SOCKET_NAME);
        // Aucun socket : pris.
        let first = claim_socket(&path).unwrap();
        // Revue de #44 : un second accueil ne vole plus le socket d'un accueil vivant.
        assert!(claim_socket(&path).is_err());
        // Rendu : le fichier part avec lui.
        drop(first);
        assert!(!path.exists());
        // Socket laissé par un accueil arrêté net (le fichier reste) : remplacé.
        drop(UnixDatagram::bind(&path).unwrap());
        assert!(path.exists());
        let again = claim_socket(&path).unwrap();
        UnixDatagram::unbound()
            .unwrap()
            .send_to(TOGGLE, &path)
            .unwrap();
        let mut buf = [0u8; 16];
        let n = again.socket.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], TOGGLE);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restarted_listener_waits_for_the_old_one_and_keeps_its_socket() {
        // Revue de #53 : l'abonnement relancé pendant que l'ancien fil dort encore.
        let dir = temp_dir("relance");
        let path = dir.join(SOCKET_NAME);
        let old = claim_socket(&path).unwrap();
        let leaving = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(old);
        });
        // Le nouveau attend que l'ancien rende le socket, au lieu d'abandonner.
        let new = claim_socket_within(&path, std::time::Duration::from_secs(2)).unwrap();
        leaving.join().unwrap();
        // L'ancien, parti après, n'a pas effacé le socket du nouveau.
        assert!(path.exists());
        UnixDatagram::unbound()
            .unwrap()
            .send_to(TOGGLE, &path)
            .unwrap();
        let mut buf = [0u8; 16];
        assert_eq!(new.socket.recv(&mut buf).unwrap(), TOGGLE.len());
        // Un accueil qui ne part pas : refus au bout du délai.
        assert!(claim_socket_within(&path, std::time::Duration::from_millis(200)).is_err());
        drop(new);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
