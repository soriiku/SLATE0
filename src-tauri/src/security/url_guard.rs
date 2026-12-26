use crate::error::{AppError, AppResult};
use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};

const ALLOWED_GOOGLE_HOSTS: &[&str] = &[
    "accounts.google.com",
    "oauth2.googleapis.com",
    "www.googleapis.com",
];

/// Validates that a URL targets only explicitly allowed Google OAuth / Drive HTTPS hosts.
pub fn validate_google_api_url(raw: &str) -> AppResult<()> {
    let parsed = reqwest::Url::parse(raw)
        .map_err(|_| AppError::Validation("Invalid remote URL.".into()))?;
    if parsed.scheme() != "https" {
        return Err(AppError::Validation("Only HTTPS endpoints are permitted.".into()));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| AppError::Validation("Missing hostname.".into()))?;
    if !ALLOWED_GOOGLE_HOSTS.contains(&host) {
        return Err(AppError::Validation("Disallowed remote host.".into()));
    }
    Ok(())
}

/// Checks whether an IP address is private, loopback, link-local, or otherwise non-public.
pub fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_disallowed_ipv4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_disallowed_ipv4(mapped);
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                // Unique local fc00::/7
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                // Link-local fe80::/10
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

fn is_disallowed_ipv4(v4: Ipv4Addr) -> bool {
    let o = v4.octets();
    v4.is_loopback()                  // 127.0.0.0/8
        || v4.is_private()            // 10/8, 172.16/12, 192.168/16
        || v4.is_link_local()         // 169.254.0.0/16
        || v4.is_unspecified()        // 0.0.0.0/8
        || v4.is_broadcast()
        || v4.is_multicast()
        || (o[0] == 100 && (o[1] & 0xC0) == 64) // CGNAT 100.64.0.0/10
}

/// General SSRF guard for any user-supplied HTTP/HTTPS URL: checks scheme, blocks literal
/// private IPs, resolves DNS, and verifies every resolved address is public before connecting.
pub fn validate_public_http_url(raw: &str) -> AppResult<()> {
    let parsed = reqwest::Url::parse(raw)
        .map_err(|_| AppError::Validation("Invalid URL.".into()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::Validation("Only http and https URLs are allowed.".into()));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| AppError::Validation("Missing hostname.".into()))?;
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_disallowed_ip(ip) {
            return Err(AppError::Validation("Private or loopback addresses are blocked.".into()));
        }
        return Ok(());
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    let addrs = (host, port)
        .to_socket_addrs()
        .map_err(|_| AppError::Validation("Could not resolve host.".into()))?;
    let mut seen = false;
    for addr in addrs {
        seen = true;
        if is_disallowed_ip(addr.ip()) {
            return Err(AppError::Validation("Host resolves to a blocked private address.".into()));
        }
    }
    if !seen {
        return Err(AppError::Validation("Host resolved to no addresses.".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_google_https_endpoints() {
        assert!(validate_google_api_url("https://www.googleapis.com/drive/v3/files").is_ok());
        assert!(validate_google_api_url("https://oauth2.googleapis.com/token").is_ok());
        assert!(validate_google_api_url("http://www.googleapis.com/drive/v3/files").is_err());
        assert!(validate_google_api_url("https://evil.example/drive").is_err());
    }

    #[test]
    fn blocks_private_and_loopback_ips() {
        assert!(is_disallowed_ip("127.0.0.1".parse().unwrap()));
        assert!(is_disallowed_ip("10.0.0.5".parse().unwrap()));
        assert!(is_disallowed_ip("172.16.0.1".parse().unwrap()));
        assert!(is_disallowed_ip("192.168.1.2".parse().unwrap()));
        assert!(is_disallowed_ip("169.254.169.254".parse().unwrap()));
        assert!(is_disallowed_ip("::1".parse().unwrap()));
        assert!(is_disallowed_ip("fc00::1".parse().unwrap()));
        assert!(!is_disallowed_ip("8.8.8.8".parse().unwrap()));
    }
}
