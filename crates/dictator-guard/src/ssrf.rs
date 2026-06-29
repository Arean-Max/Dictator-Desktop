use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

use dictator_core::CoreError;

pub fn is_restricted_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_restricted_v4(v4),
        IpAddr::V6(v6) => is_restricted_v6(v6),
    }
}

fn is_restricted_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_unspecified()
        || (o[0] == 100 && (64..=127).contains(&o[1]))
        || (o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2))
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
}

fn is_restricted_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_restricted_v4(mapped);
    }
    let seg = ip.segments();
    ip.is_loopback()
        || ip.is_multicast()
        || ip.is_unspecified()
        || (seg[0] & 0xfe00) == 0xfc00
        || (seg[0] & 0xffc0) == 0xfe80
}

pub fn validate_public_url(raw: &str) -> Result<(String, u16), CoreError> {
    let (scheme, rest) = raw
        .split_once("://")
        .ok_or_else(|| CoreError::InvalidInput("url missing scheme".into()))?;
    if !matches!(scheme, "http" | "https") {
        return Err(CoreError::Permission("unsupported url scheme".into()));
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(CoreError::Permission("invalid url authority".into()));
    }
    let (host, port) = split_host_port(authority, if scheme == "https" { 443 } else { 80 })?;
    let lower = host.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".local") || lower.ends_with(".internal") {
        return Err(CoreError::Permission("local host denied for external fetch".into()));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_restricted_ip(ip) {
            return Err(CoreError::Permission("restricted IP denied".into()));
        }
        return Ok((lower, port));
    }
    if let Ok(addrs) = (lower.as_str(), port).to_socket_addrs() {
        for addr in addrs {
            if is_restricted_ip(addr.ip()) {
                return Err(CoreError::Permission("DNS resolved to restricted IP".into()));
            }
        }
    }
    Ok((lower, port))
}

pub fn is_local_ai_endpoint(raw: &str) -> bool {
    let Some((scheme, rest)) = raw.split_once("://") else { return false };
    let Some(authority) = rest.split(['/', '?', '#']).next() else { return false };
    let Ok((host, _)) = split_host_port(authority, 80) else { return false };
    let lower = host.to_ascii_lowercase();
    if scheme == "https" {
        return !lower.is_empty();
    }
    if scheme != "http" {
        return false;
    }
    lower == "localhost"
        || lower.ends_with(".local")
        || lower.parse::<IpAddr>().is_ok_and(is_restricted_ip)
}

fn split_host_port(authority: &str, default_port: u16) -> Result<(String, u16), CoreError> {
    if let Some(inner) = authority.strip_prefix('[') {
        let (host, tail) = inner.split_once(']').ok_or_else(|| CoreError::InvalidInput("invalid ipv6".into()))?;
        let port = match tail.strip_prefix(':') {
            Some(p) => p.parse().map_err(|_| CoreError::InvalidInput("invalid port".into()))?,
            None if tail.is_empty() => default_port,
            None => return Err(CoreError::InvalidInput("invalid authority".into())),
        };
        return Ok((host.to_string(), port));
    }
    match authority.rsplit_once(':') {
        Some((host, p)) => Ok((
            host.to_string(),
            p.parse().map_err(|_| CoreError::InvalidInput("invalid port".into()))?,
        )),
        None => Ok((authority.to_string(), default_port)),
    }
}

