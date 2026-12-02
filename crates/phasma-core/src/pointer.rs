//! Lien « souris » entre la page d'accueil et le fond parallax (LNX-20, LNX-32).
//!
//! Sous COSMIC, la surface qui reçoit le pointeur au-dessus du bureau est celle de l'accueil
//! (couche « bottom »), pas le fond (couche « background »). L'accueil envoie donc la position
//! du pointeur au fond, en datagrammes texte sur un socket Unix de `$XDG_RUNTIME_DIR` :
//! - `P <écran> <x> <y> <largeur> <hauteur>` : pointeur en (x, y) sur une surface de cette taille
//!   (pixels logiques) posée sur l'écran nommé (`eDP-1`…) ;
//! - `L <écran>` : le pointeur a quitté le bureau de cet écran.
//!
//! Pur : format des messages et chemin du socket.

use std::path::PathBuf;

/// Nom du socket dans `$XDG_RUNTIME_DIR`.
pub const SOCKET_NAME: &str = "phasma-pointer.sock";

#[derive(Debug, Clone, PartialEq)]
pub enum PointerMessage {
    At {
        output: String,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    Left {
        output: String,
    },
}

/// Chemin du socket, ou `None` sans `XDG_RUNTIME_DIR` (jamais de repli dans `/tmp`, partagé).
pub fn socket_path(runtime_dir: Option<&str>) -> Option<PathBuf> {
    runtime_dir
        .filter(|d| d.starts_with('/'))
        .map(|d| PathBuf::from(d).join(SOCKET_NAME))
}

impl PointerMessage {
    pub fn encode(&self) -> String {
        match self {
            Self::At {
                output,
                x,
                y,
                width,
                height,
            } => format!("P {} {x:.1} {y:.1} {width:.1} {height:.1}", clean(output)),
            Self::Left { output } => format!("L {}", clean(output)),
        }
    }

    /// Lit un message ; `None` s'il est mal formé (ignoré par le fond).
    pub fn decode(text: &str) -> Option<Self> {
        let mut parts = text.split(' ');
        let kind = parts.next()?;
        let output = parts.next()?.to_string();
        let mut num =
            || -> Option<f64> { parts.next()?.parse::<f64>().ok().filter(|v| v.is_finite()) };
        let msg = match kind {
            "P" => {
                let (x, y, width, height) = (num()?, num()?, num()?, num()?);
                if width <= 0.0 || height <= 0.0 {
                    return None;
                }
                Self::At {
                    output,
                    x,
                    y,
                    width,
                    height,
                }
            }
            "L" => Self::Left { output },
            _ => return None,
        };
        parts.next().is_none().then_some(msg)
    }
}

/// Un nom d'écran sans espace (le format sépare par des espaces).
fn clean(output: &str) -> String {
    let s: String = output
        .chars()
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .collect();
    if s.is_empty() { "?".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let at = PointerMessage::At {
            output: "eDP-1".into(),
            x: 12.34,
            y: 1199.0,
            width: 1920.0,
            height: 1200.0,
        };
        assert_eq!(at.encode(), "P eDP-1 12.3 1199.0 1920.0 1200.0");
        let back = PointerMessage::decode(&at.encode()).unwrap();
        assert!(matches!(back, PointerMessage::At { x, .. } if (x - 12.3).abs() < 1e-9));
        let left = PointerMessage::Left {
            output: "HDMI-A-1".into(),
        };
        assert_eq!(PointerMessage::decode(&left.encode()), Some(left));
        assert_eq!(
            PointerMessage::Left {
                output: "mon écran".into()
            }
            .encode(),
            "L mon_écran"
        );
    }

    #[test]
    fn rejects_garbage() {
        for bad in [
            "",
            "P",
            "P eDP-1 1 2 3",
            "P eDP-1 1 2 0 10",
            "P eDP-1 NaN 2 3 4",
            "P eDP-1 1 2 3 4 5",
            "X eDP-1",
            "L",
        ] {
            assert_eq!(PointerMessage::decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn socket_only_in_the_runtime_dir() {
        assert_eq!(
            socket_path(Some("/run/user/1000")),
            Some(PathBuf::from("/run/user/1000/phasma-pointer.sock"))
        );
        assert_eq!(socket_path(None), None);
        assert_eq!(socket_path(Some("relatif")), None);
    }
}
