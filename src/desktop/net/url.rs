/// Parsed HTTP/HTTPS/WS/WSS URL value object shared across permissions, streaming, and `WebSockets`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUrl {
    pub scheme: String,
    pub host_header: String,
    pub connect_addr: String,
    pub path_and_query: String,
}

impl ParsedUrl {
    /// Parses an `http://`, `https://`, `ws://`, or `wss://` URL into host, port, and path components.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let (scheme, default_port, rest) = [
            ("https://", "https", 443_u16),
            ("http://", "http", 80_u16),
            ("wss://", "wss", 443_u16),
            ("ws://", "ws", 80_u16),
        ]
        .iter()
        .find_map(|&(prefix, scheme_name, port)| {
            trimmed
                .get(..prefix.len())
                .filter(|head| head.eq_ignore_ascii_case(prefix))
                .map(|_| (scheme_name, port, &trimmed[prefix.len()..]))
        })
        .ok_or_else(|| {
            String::from("Only http://, https://, ws://, and wss:// URLs are supported")
        })?;

        let (authority, path_and_query) = rest.find(['/', '?', '#']).map_or_else(
            || (rest, String::from("/")),
            |idx| {
                let auth = &rest[..idx];
                let tail = &rest[idx..];
                let path = if tail.starts_with('/') {
                    tail.to_string()
                } else {
                    format!("/{tail}")
                };
                (auth, path)
            },
        );

        let host_port = authority.rsplit('@').next().unwrap_or(authority).trim();
        if host_port.is_empty() {
            return Err(String::from("Missing host in URL"));
        }

        let connect_addr = if host_port.contains(':') {
            host_port.to_string()
        } else {
            format!("{host_port}:{default_port}")
        };

        Ok(Self {
            scheme: String::from(scheme),
            host_header: host_port.to_string(),
            connect_addr,
            path_and_query,
        })
    }

    #[must_use]
    pub fn is_https(&self) -> bool {
        self.scheme == "https"
    }

    #[must_use]
    pub fn is_ws(&self) -> bool {
        self.scheme == "ws"
    }

    #[must_use]
    pub fn is_wss(&self) -> bool {
        self.scheme == "wss"
    }

    #[must_use]
    pub fn host_port_lowercase(&self) -> String {
        self.host_header.to_ascii_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_https_ws_and_wss_urls() {
        let http = ParsedUrl::parse("http://127.0.0.1:8080/stream?x=1").expect("http");
        assert_eq!(http.scheme, "http");
        assert_eq!(http.connect_addr, "127.0.0.1:8080");
        assert_eq!(http.path_and_query, "/stream?x=1");

        let wss = ParsedUrl::parse("WSS://API.GitHub.COM/live").expect("wss");
        assert!(wss.is_wss());
        assert_eq!(wss.host_port_lowercase(), "api.github.com");
        assert_eq!(wss.connect_addr, "API.GitHub.COM:443");
        assert_eq!(wss.path_and_query, "/live");

        assert!(ParsedUrl::parse("ftp://example.com").is_err());
        assert!(ParsedUrl::parse("https:///nohost").is_err());
    }
}
