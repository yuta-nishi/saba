use crate::error::Error;
use crate::url::Url;
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// The HTTP version of a response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Http10,
    Http11,
}

impl Version {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http10 => "HTTP/1.0",
            Self::Http11 => "HTTP/1.1",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "HTTP/1.0" => Some(Self::Http10),
            "HTTP/1.1" => Some(Self::Http11),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    name: String,
    value: String,
}

impl Header {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn value(&self) -> &str {
        &self.value
    }
}

/// The status line of a response, e.g. `HTTP/1.1 200 OK`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLine {
    version: Version,
    status_code: u16,
    reason: String,
}

impl StatusLine {
    fn parse(line: &str) -> Result<Self, Error> {
        let mut parts = line.splitn(3, ' ');
        let version = parts
            .next()
            .and_then(Version::parse)
            .ok_or_else(|| Error::UnexpectedInput(format!("unsupported status line: {line}")))?;

        let status_code = parts
            .next()
            .ok_or_else(|| Error::UnexpectedInput(format!("missing status code: {line}")))?
            .parse::<u16>()
            .map_err(|_| Error::UnexpectedInput(format!("invalid status code: {line}")))?;

        // The reason phrase is optional (RFC 9112 allows an empty one).
        let reason = parts.next().unwrap_or_default().to_string();

        Ok(Self {
            version,
            status_code,
            reason,
        })
    }
}

/// A parsed HTTP response.
/// Fetches a resource over HTTP.
///
/// The implementation lives outside `saba_core` so that the core stays free of
/// OS I/O.
pub trait HttpClient {
    fn get(&self, url: &Url) -> Result<HttpResponse, Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    status: StatusLine,
    headers: Vec<Header>,
    body: String,
}

impl HttpResponse {
    /// Parses a complete response. The head and body must be separated by an
    /// empty line, so a partially received response is an error rather than an
    /// empty response.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        let normalized = raw.replace("\r\n", "\n");
        let (head, body) = normalized.split_once("\n\n").ok_or_else(|| {
            Error::UnexpectedInput("the response has no empty line after the headers".to_string())
        })?;

        let mut lines = head.split('\n');
        let status_line = lines
            .next()
            .ok_or_else(|| Error::UnexpectedInput("the response is empty".to_string()))?;
        let status = StatusLine::parse(status_line)?;

        let mut headers = Vec::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (name, value) = line
                .split_once(':')
                .ok_or_else(|| Error::UnexpectedInput(format!("invalid header line: {line}")))?;
            headers.push(Header {
                name: name.trim().to_string(),
                value: value.trim().to_string(),
            });
        }

        Ok(Self {
            status,
            headers,
            body: body.to_string(),
        })
    }

    pub fn status(&self) -> &StatusLine {
        &self.status
    }

    pub fn version(&self) -> Version {
        self.status.version
    }

    pub fn status_code(&self) -> u16 {
        self.status.status_code
    }

    pub fn reason(&self) -> &str {
        &self.status.reason
    }

    pub fn headers(&self) -> &[Header] {
        &self.headers
    }

    /// Field names are case-insensitive (RFC 9110).
    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(Header::value)
    }

    pub fn body(&self) -> &str {
        &self.body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_line_only() {
        let res = HttpResponse::parse("HTTP/1.1 200 OK\n\n").expect("failed to parse");
        assert_eq!(res.version(), Version::Http11);
        assert_eq!(res.status_code(), 200);
        assert_eq!(res.reason(), "OK");
        assert_eq!(res.headers(), &[]);
        assert_eq!(res.body(), "");
    }

    #[test]
    fn one_header() {
        let res =
            HttpResponse::parse("HTTP/1.1 200 OK\nDate: xx xx xx\n\n").expect("failed to parse");
        assert_eq!(res.header_value("Date"), Some("xx xx xx"));
    }

    #[test]
    fn headers_with_white_space() {
        let res = HttpResponse::parse("HTTP/1.1 200 OK\nDate:  xx xx xx \nContent-Length: 42\n\n")
            .expect("failed to parse");
        assert_eq!(res.header_value("Date"), Some("xx xx xx"));
        assert_eq!(res.header_value("Content-Length"), Some("42"));
    }

    #[test]
    fn header_lookup_is_case_insensitive() {
        let res = HttpResponse::parse("HTTP/1.1 200 OK\nContent-Type: text/html\n\n")
            .expect("failed to parse");
        assert_eq!(res.header_value("content-type"), Some("text/html"));
        assert_eq!(res.header_value("Accept"), None);
    }

    #[test]
    fn body() {
        let res = HttpResponse::parse("HTTP/1.1 200 OK\nDate: xx xx xx\n\nbody message")
            .expect("failed to parse");
        assert_eq!(res.header_value("Date"), Some("xx xx xx"));
        assert_eq!(res.body(), "body message");
    }

    #[test]
    fn body_with_empty_lines() {
        let res =
            HttpResponse::parse("HTTP/1.1 200 OK\n\nline1\n\nline2").expect("failed to parse");
        assert_eq!(res.body(), "line1\n\nline2");
    }

    #[test]
    fn crlf_line_endings() {
        let res = HttpResponse::parse("HTTP/1.1 200 OK\r\nDate: xx\r\n\r\nbody")
            .expect("failed to parse");
        assert_eq!(res.reason(), "OK");
        assert_eq!(res.header_value("Date"), Some("xx"));
        assert_eq!(res.body(), "body");
    }

    #[test]
    fn empty_reason_phrase() {
        let res = HttpResponse::parse("HTTP/1.1 204\n\n").expect("failed to parse");
        assert_eq!(res.status_code(), 204);
        assert_eq!(res.reason(), "");
    }

    #[test]
    fn missing_header_terminator() {
        assert!(HttpResponse::parse("HTTP/1.1 200 OK").is_err());
    }

    #[test]
    fn unsupported_version() {
        assert!(HttpResponse::parse("HTTP/2 200 OK\n\n").is_err());
    }

    #[test]
    fn invalid_status_code() {
        assert!(HttpResponse::parse("HTTP/1.1 abc OK\n\n").is_err());
    }

    #[test]
    fn header_without_colon() {
        assert!(HttpResponse::parse("HTTP/1.1 200 OK\nBroken header\n\n").is_err());
    }
}
