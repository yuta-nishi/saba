use alloc::string::String;
use alloc::string::ToString;
use core::fmt;
use core::str::FromStr;

/// The scheme of a URL.
///
/// Only HTTP is supported for now. Adding HTTPS here (with its own default
/// port) is all the parser needs to accept it later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Http,
}

impl Scheme {
    fn parse(s: &str) -> Option<Self> {
        if s.eq_ignore_ascii_case("http") {
            Some(Self::Http)
        } else {
            None
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlError {
    MissingScheme,
    UnsupportedScheme(String),
    MissingHost,
    InvalidPort(String),
}

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingScheme => write!(f, "the URL has no scheme"),
            Self::UnsupportedScheme(scheme) => write!(f, "unsupported scheme: {scheme}"),
            Self::MissingHost => write!(f, "the URL has no host"),
            Self::InvalidPort(port) => write!(f, "invalid port: {port}"),
        }
    }
}

/// A parsed absolute HTTP URL.
///
/// `path` always starts with `/` and `query` never contains the leading `?`.
/// Fragments are dropped because they are not sent to the server.
/// IPv6 literals are not supported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    scheme: Scheme,
    host: String,
    port: u16,
    path: String,
    query: String,
}

impl Url {
    pub fn parse(url: &str) -> Result<Self, UrlError> {
        let (scheme, rest) = url.split_once("://").ok_or(UrlError::MissingScheme)?;
        let scheme =
            Scheme::parse(scheme).ok_or_else(|| UrlError::UnsupportedScheme(scheme.to_string()))?;

        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, rest) = rest.split_at(authority_end);
        let rest = rest.split('#').next().unwrap_or_default();

        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => {
                let port = port
                    .parse::<u16>()
                    .map_err(|_| UrlError::InvalidPort(port.to_string()))?;
                (host, port)
            }
            None => (authority, scheme.default_port()),
        };
        if host.is_empty() {
            return Err(UrlError::MissingHost);
        }

        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let path = if path.is_empty() { "/" } else { path };

        Ok(Self {
            scheme,
            host: host.to_string(),
            port,
            path: path.to_string(),
            query: query.to_string(),
        })
    }

    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn query(&self) -> &str {
        &self.query
    }
}

impl FromStr for Url {
    type Err = UrlError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).expect("failed to parse url")
    }

    #[test]
    fn host_only() {
        let url = url("http://example.com");
        assert_eq!(url.scheme(), Scheme::Http);
        assert_eq!(url.host(), "example.com");
        assert_eq!(url.port(), 80);
        assert_eq!(url.path(), "/");
        assert_eq!(url.query(), "");
    }

    #[test]
    fn trailing_slash_is_the_root_path() {
        assert_eq!(url("http://example.com/").path(), "/");
    }

    #[test]
    fn host_and_port() {
        let url = url("http://example.com:8888");
        assert_eq!(url.host(), "example.com");
        assert_eq!(url.port(), 8888);
        assert_eq!(url.path(), "/");
    }

    #[test]
    fn host_port_path_and_query() {
        let url = url("http://example.com:8888/index.html?a=123&b=456");
        assert_eq!(url.host(), "example.com");
        assert_eq!(url.port(), 8888);
        assert_eq!(url.path(), "/index.html");
        assert_eq!(url.query(), "a=123&b=456");
    }

    #[test]
    fn query_without_path() {
        let url = url("http://example.com?q=1");
        assert_eq!(url.host(), "example.com");
        assert_eq!(url.path(), "/");
        assert_eq!(url.query(), "q=1");
    }

    #[test]
    fn fragment_is_dropped() {
        let url = url("http://example.com/index.html?q=1#section");
        assert_eq!(url.path(), "/index.html");
        assert_eq!(url.query(), "q=1");
    }

    #[test]
    fn scheme_is_case_insensitive() {
        assert_eq!(url("HTTP://example.com").scheme(), Scheme::Http);
    }

    #[test]
    fn parse_through_from_str() {
        let url: Url = "http://example.com/a".parse().expect("failed to parse");
        assert_eq!(url.path(), "/a");
    }

    #[test]
    fn missing_scheme() {
        assert_eq!(Url::parse("example.com"), Err(UrlError::MissingScheme));
    }

    #[test]
    fn unsupported_scheme() {
        assert_eq!(
            Url::parse("https://example.com"),
            Err(UrlError::UnsupportedScheme("https".to_string()))
        );
    }

    #[test]
    fn missing_host() {
        assert_eq!(Url::parse("http://"), Err(UrlError::MissingHost));
        assert_eq!(Url::parse("http:///index.html"), Err(UrlError::MissingHost));
    }

    #[test]
    fn invalid_port() {
        assert_eq!(
            Url::parse("http://example.com:abc"),
            Err(UrlError::InvalidPort("abc".to_string()))
        );
        assert_eq!(
            Url::parse("http://example.com:"),
            Err(UrlError::InvalidPort("".to_string()))
        );
        assert_eq!(
            Url::parse("http://example.com:65536"),
            Err(UrlError::InvalidPort("65536".to_string()))
        );
    }
}
