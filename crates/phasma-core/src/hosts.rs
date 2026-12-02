//! Hôtes appelés par les widgets (G-12) : un widget venu d'ailleurs ne doit pas pouvoir
//! interroger le réseau local (box, NAS, imprimante, services de la machine) sans l'accord de
//! l'utilisateur. Pur : classement d'un nom ou d'une adresse, sans résolution DNS.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKind {
    /// Internet.
    Public,
    /// Machine locale, réseau local ou adresse réservée.
    Local,
}

/// Suffixes de noms qui désignent le réseau local.
const LOCAL_SUFFIXES: [&str; 6] = [
    ".local",
    ".localhost",
    ".lan",
    ".home",
    ".internal",
    ".home.arpa",
];

pub fn classify_ip(ip: IpAddr) -> HostKind {
    let local = match ip {
        IpAddr::V4(v4) => local_v4(v4),
        IpAddr::V6(v6) => match embedded_v4(v6) {
            Some(v4) => local_v4(v4) || local_v6(v6),
            None => local_v6(v6),
        },
    };
    if local {
        HostKind::Local
    } else {
        HostKind::Public
    }
}

fn local_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        // 100.64.0.0/10 : réseau partagé des opérateurs (CGNAT, Tailscale).
        || (a == 100 && (64..128).contains(&b))
        // 0.0.0.0/8 et 240.0.0.0/4 : réservés.
        || a == 0
        || a >= 240
}

/// Adresse IPv4 contenue dans une IPv6 : `::ffff:a.b.c.d`, NAT64 (`64:ff9b::/96`) ou 6to4
/// (`2002:abcd:efgh::/48`).
fn embedded_v4(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return Some(v4);
    }
    let seg = ip.segments();
    let from = |hi: u16, lo: u16| Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo));
    if seg[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return Some(from(seg[6], seg[7]));
    }
    if seg[0] == 0x2002 {
        return Some(from(seg[1], seg[2]));
    }
    None
}

fn local_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // fc00::/7 : adresses locales uniques ; fe80::/10 : lien local.
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
}

/// Classe un hôte d'URL (nom ou adresse, IPv6 avec ou sans crochets).
pub fn classify_host(host: &str) -> HostKind {
    let h = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if let Ok(ip) = h.parse::<IpAddr>() {
        return classify_ip(ip);
    }
    // Un nom sans point (`nas`, `routeur`) ne se résout que sur le réseau local.
    if h == "localhost" || !h.contains('.') || LOCAL_SUFFIXES.iter().any(|s| h.ends_with(s)) {
        return HostKind::Local;
    }
    HostKind::Public
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_addresses() {
        for h in [
            "127.0.0.1",
            "10.0.0.5",
            "172.16.3.4",
            "192.168.1.1",
            "169.254.1.1",
            "100.100.1.1",
            "0.0.0.0",
            "255.255.255.255",
            "[::1]",
            "::1",
            "fd12:3456::1",
            "fe80::1",
            "::ffff:192.168.1.1",
            "64:ff9b::7f00:1",
            "2002:c0a8:101::1",
            "localhost",
            "LOCALHOST.",
            "nas",
            "imprimante.local",
            "routeur.home.arpa",
            "jellyfin.lan",
            "api.localhost",
        ] {
            assert_eq!(classify_host(h), HostKind::Local, "{h}");
        }
    }

    #[test]
    fn public_addresses() {
        for h in [
            "api.open-meteo.com",
            "8.8.8.8",
            "100.128.0.1",
            "2606:4700::1111",
            "[2606:4700::1111]",
            "64:ff9b::808:808",
            "example.org.",
        ] {
            assert_eq!(classify_host(h), HostKind::Public, "{h}");
        }
    }
}
