//! Appels d'API des widgets (LNX-31).
//!
//! Garde-fous (G-12) :
//! - le réseau local (machine, box, NAS, adresses réservées) est refusé, sauf pour un widget que
//!   l'utilisateur a autorisé : nom de l'hôte, puis adresses obtenues par DNS. Le contrôle des
//!   adresses se fait dans le résolveur de ureq, sur celles qui servent vraiment à la connexion
//!   (un DNS hostile ne peut pas répondre une adresse publique au contrôle puis une adresse
//!   locale à la connexion) ;
//! - pas de redirection suivie (une adresse publique ne peut pas renvoyer vers le réseau local) ;
//! - délais et taille de réponse bornés ;
//! - les en-têtes (jetons) et la requête de l'URL (clés d'API) n'apparaissent jamais dans les
//!   messages d'erreur.

use std::time::Duration;

use phasma_core::hosts::{HostKind, classify_host, classify_ip};
use phasma_core::widget::ApiConfig;
use thiserror::Error;

/// Taille maximale d'une réponse.
pub const MAX_BODY: u64 = 1 << 20;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const GLOBAL_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Error, PartialEq)]
pub enum NetError {
    #[error("{0} : adresse du réseau local, refusée sans votre accord")]
    LocalHost(String),
    #[error("URL invalide : {0}")]
    BadUrl(String),
    #[error("{0} : méthode {1} non supportée")]
    Method(String, String),
    #[error("{0} : {1}")]
    Request(String, String),
    #[error("{0} : réponse HTTP {1}")]
    Status(String, u16),
}

/// URL sans la requête ni l'identifiant : ce qu'on peut afficher dans un message.
pub fn display_url(url: &url::Url) -> String {
    format!(
        "{}://{}{}",
        url.scheme(),
        url.host_str().unwrap_or("?"),
        url.path()
    )
}

/// Vérifie que le nom de l'hôte de `url` n'est pas local, sauf si `allow_local`. Les adresses
/// obtenues par DNS sont vérifiées ensuite par `PublicResolver`, à la connexion.
pub fn check_host(url: &url::Url, allow_local: bool) -> Result<(), NetError> {
    let shown = display_url(url);
    let host = url
        .host_str()
        .ok_or_else(|| NetError::BadUrl(shown.clone()))?;
    if !allow_local && classify_host(host) == HostKind::Local {
        return Err(NetError::LocalHost(shown));
    }
    Ok(())
}

/// Erreur interne du résolveur : une adresse locale a été obtenue par DNS.
#[derive(Debug)]
struct LocalAddress;

impl std::fmt::Display for LocalAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("adresse du réseau local")
    }
}

impl std::error::Error for LocalAddress {}

/// Résolveur de ureq qui refuse les adresses locales (sauf accord) : il contrôle les adresses
/// avec lesquelles ureq se connecte réellement. La résolution garde le délai de ureq.
#[derive(Debug)]
struct PublicResolver {
    inner: ureq::unversioned::resolver::DefaultResolver,
    allow_local: bool,
}

impl ureq::unversioned::resolver::Resolver for PublicResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let addrs = self.inner.resolve(uri, config, timeout)?;
        if !self.allow_local && addrs.iter().any(|a| classify_ip(a.ip()) == HostKind::Local) {
            return Err(ureq::Error::Other(Box::new(LocalAddress)));
        }
        Ok(addrs)
    }
}

/// Agent ureq dont le résolveur refuse les adresses locales (sauf `allow_local`).
fn agent(config: ureq::config::Config, allow_local: bool) -> ureq::Agent {
    ureq::Agent::with_parts(
        config,
        ureq::unversioned::transport::DefaultConnector::new(),
        PublicResolver {
            inner: Default::default(),
            allow_local,
        },
    )
}

/// Appelle l'API d'un widget et renvoie le corps de la réponse.
pub fn fetch(api: &ApiConfig, allow_local: bool) -> Result<String, NetError> {
    use ureq::tls::{RootCerts, TlsConfig};
    let url = url::Url::parse(&api.url).map_err(|e| NetError::BadUrl(e.to_string()))?;
    let shown = display_url(&url);
    check_host(&url, allow_local)?;
    let config = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(GLOBAL_TIMEOUT))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("PHASMA-Linux")
        .build();
    let agent = agent(config, allow_local);
    // Les erreurs de ureq peuvent citer l'URL complète : on ne garde que leur nature.
    let req_err = |e: ureq::Error| match e {
        ureq::Error::Other(inner) if inner.is::<LocalAddress>() => {
            NetError::LocalHost(shown.clone())
        }
        e => NetError::Request(shown.clone(), error_kind(&e)),
    };
    let mut response = match api.method.as_str() {
        "GET" => {
            let mut r = agent.get(url.as_str());
            for (k, v) in &api.headers {
                r = r.header(k, v);
            }
            r.call().map_err(req_err)?
        }
        "POST" => {
            let mut r = agent.post(url.as_str());
            for (k, v) in &api.headers {
                r = r.header(k, v);
            }
            r.send_empty().map_err(req_err)?
        }
        other => return Err(NetError::Method(shown, other.to_string())),
    };
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(NetError::Status(shown, status));
    }
    response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_string()
        .map_err(req_err)
}

/// Nature d'une erreur ureq, sans URL ni en-tête.
fn error_kind(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "délai dépassé".into(),
        ureq::Error::HostNotFound => "hôte introuvable".into(),
        ureq::Error::ConnectionFailed => "connexion impossible".into(),
        ureq::Error::BodyExceedsLimit(_) => format!("réponse de plus de {MAX_BODY} octets"),
        ureq::Error::Io(io) => format!("réseau : {}", io.kind()),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => "erreur TLS (certificat)".into(),
        _ => "requête impossible".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Petit serveur HTTP local : répond `status` et `body` à une requête, et renvoie la
    /// requête reçue.
    fn serve_once(
        status: &'static str,
        body: &'static str,
    ) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://{}/donnees?cle=secrete",
            listener.local_addr().unwrap()
        );
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (url, handle)
    }

    fn api(url: &str, method: &str) -> ApiConfig {
        let mut headers = BTreeMap::new();
        headers.insert("Authorization".into(), "Bearer jeton-secret".into());
        ApiConfig {
            url: url.into(),
            method: method.into(),
            headers,
            polling_interval_sec: 900,
            event_interval_sec: None,
        }
    }

    #[test]
    fn local_network_refused_without_consent() {
        for url in [
            "http://127.0.0.1:8080/x",
            "http://192.168.1.10/api",
            "http://nas.local/api",
            "http://localhost/api?cle=secrete",
            "http://[::1]/x",
        ] {
            let err = fetch(&api(url, "GET"), false).unwrap_err();
            assert!(matches!(err, NetError::LocalHost(_)), "{url} : {err:?}");
            assert!(!err.to_string().contains("secrete"), "{err}");
        }
    }

    #[test]
    fn fetches_with_headers_when_allowed() {
        let (url, server) = serve_once("200 OK", r#"{"temperature": 7.5}"#);
        let body = fetch(&api(&url, "GET"), true).unwrap();
        assert_eq!(body, r#"{"temperature": 7.5}"#);
        let request = server.join().unwrap();
        assert!(
            request.starts_with("GET /donnees?cle=secrete HTTP/1.1"),
            "{request}"
        );
        assert!(
            request.contains("authorization: Bearer jeton-secret")
                || request.contains("Authorization: Bearer jeton-secret")
        );
    }

    #[test]
    fn errors_never_show_secrets() {
        let (url, server) = serve_once("401 Unauthorized", "{}");
        let err = fetch(&api(&url, "POST"), true).unwrap_err();
        assert!(matches!(err, NetError::Status(_, 401)), "{err:?}");
        let msg = err.to_string();
        assert!(!msg.contains("secrete") && !msg.contains("jeton"), "{msg}");
        assert!(server.join().unwrap().starts_with("POST "));
        // Redirection vers le réseau local : jamais suivie.
        let (url, server) = serve_once("302 Found\r\nLocation: http://192.168.1.1/", "");
        let err = fetch(&api(&url, "GET"), true).unwrap_err();
        assert!(matches!(err, NetError::Status(_, 302)), "{err:?}");
        server.join().unwrap();
        // Hôte injoignable : message sans la requête de l'URL.
        let err = fetch(&api("http://127.0.0.1:9/x?cle=secrete", "GET"), true).unwrap_err();
        assert!(!err.to_string().contains("secrete"), "{err}");
    }

    #[test]
    fn resolver_checks_the_addresses_actually_used() {
        // Le nom passe le premier contrôle (pas un nom local connu) mais se résout en 127.0.0.1 :
        // c'est le résolveur qui refuse, au moment de la connexion (protection contre le « DNS
        // rebinding »). « localhost. » avec un point final suffit à le montrer sans réseau.
        let config = ureq::Agent::config_builder().build();
        let err = agent(config.clone(), false)
            .get("http://localhost.:9/x")
            .call()
            .unwrap_err();
        assert!(
            matches!(&err, ureq::Error::Other(e) if e.is::<LocalAddress>()),
            "{err:?}"
        );
        // Autorisé : on va jusqu'à la connexion (refusée, le port 9 n'écoute pas).
        let err = agent(config, true)
            .get("http://127.0.0.1:9/x")
            .call()
            .unwrap_err();
        assert!(!matches!(&err, ureq::Error::Other(_)), "{err:?}");
    }

    #[test]
    fn display_url_hides_query_and_credentials() {
        let u = url::Url::parse("https://moi:motdepasse@api.test/v1/meteo?cle=abc").unwrap();
        assert_eq!(display_url(&u), "https://api.test/v1/meteo");
    }
}
