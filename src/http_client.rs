use std::io::Read;
use std::io::Write;
use std::net::IpAddr;
use std::net::SocketAddr;
use std::net::TcpStream;
use std::time::Duration;

use saba_core::error::Error;
use saba_core::http::HttpClient;
use saba_core::http::HttpResponse;
use saba_core::url::Url;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// An `HttpClient` built on `std::net`.
///
/// Hostnames are not resolved yet, so the URL must contain an IP literal.
pub struct StdHttpClient;

impl StdHttpClient {
    pub fn new() -> Self {
        Self
    }
}

impl Default for StdHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient for StdHttpClient {
    fn get(&self, url: &Url) -> Result<HttpResponse, Error> {
        let ip = url.host().parse::<IpAddr>().map_err(|_| {
            Error::Network(format!(
                "hostname resolution is not available; use an IP literal: {}",
                url.host()
            ))
        })?;
        let addr = SocketAddr::new(ip, url.port());
        let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)
            .map_err(|e| Error::Network(format!("failed to connect to {addr}: {e}")))?;
        stream
            .set_read_timeout(Some(READ_TIMEOUT))
            .map_err(|e| Error::Network(format!("failed to set the read timeout: {e}")))?;

        stream
            .write_all(request(url).as_bytes())
            .map_err(|e| Error::Network(format!("failed to send the request: {e}")))?;

        let mut raw = Vec::new();
        stream
            .read_to_end(&mut raw)
            .map_err(|e| Error::Network(format!("failed to read the response: {e}")))?;
        let raw = String::from_utf8(raw)
            .map_err(|e| Error::Network(format!("the response is not valid UTF-8: {e}")))?;

        HttpResponse::parse(&raw)
    }
}

fn request(url: &Url) -> String {
    let mut target = String::from(url.path());
    if !url.query().is_empty() {
        target.push('?');
        target.push_str(url.query());
    }

    let host = if url.port() == url.scheme().default_port() {
        String::from(url.host())
    } else {
        format!("{}:{}", url.host(), url.port())
    };

    format!(
        "GET {target} HTTP/1.1\r\nHost: {host}\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn serve_once(response: &'static str) -> (SocketAddr, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind");
        let addr = listener.local_addr().expect("failed to get the address");
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("failed to accept");
            let mut buf = [0u8; 4096];
            let read = stream.read(&mut buf).expect("failed to read the request");
            stream
                .write_all(response.as_bytes())
                .expect("failed to write the response");
            String::from_utf8_lossy(&buf[..read]).into_owned()
        });
        (addr, handle)
    }

    #[test]
    fn sends_a_request_and_parses_the_response() {
        let (addr, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\nhello");
        let url = Url::parse(&format!("http://{addr}/index.html?a=1")).expect("invalid url");

        let res = StdHttpClient::new().get(&url).expect("request failed");

        assert_eq!(res.status_code(), 200);
        assert_eq!(res.header_value("content-type"), Some("text/html"));
        assert_eq!(res.body(), "hello");

        let request = server.join().expect("server panicked");
        assert_eq!(
            request,
            format!(
                "GET /index.html?a=1 HTTP/1.1\r\nHost: {addr}\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
            )
        );
    }

    #[test]
    fn omits_the_port_from_the_host_header_when_it_is_the_default() {
        let url = Url::parse("http://example.com/a").expect("invalid url");
        assert_eq!(
            request(&url),
            "GET /a HTTP/1.1\r\nHost: example.com\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
        );
    }

    #[test]
    fn rejects_a_hostname() {
        let url = Url::parse("http://example.com/").expect("invalid url");
        let err = StdHttpClient::new().get(&url).expect_err("should fail");
        assert!(
            matches!(err, Error::Network(_)),
            "unexpected error: {err:?}"
        );
    }
}
