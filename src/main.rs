use std::process::ExitCode;

use saba_core::browser::Browser;
use saba_core::http::HttpClient;
use saba_core::url::Url;

mod http_client;
use http_client::StdHttpClient;

fn main() -> ExitCode {
    let Some(arg) = std::env::args().nth(1) else {
        println!("usage: saba <url>");
        return ExitCode::from(2);
    };
    let url = match arg.parse::<Url>() {
        Ok(url) => url,
        Err(e) => {
            eprintln!("invalid url: {e}");
            return ExitCode::from(2);
        }
    };

    let response = match StdHttpClient::new().get(&url) {
        Ok(response) => response,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };

    let browser = Browser::new();
    let page = browser.borrow().current_page();
    page.borrow_mut().receive_response(&response);
    if let Some(dom) = page.borrow().dom_string() {
        println!("{dom}");
    }

    ExitCode::SUCCESS
}
