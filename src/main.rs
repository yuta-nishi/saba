use std::process::ExitCode;

use saba_core::browser::Browser;
use saba_core::display_item::DisplayItem;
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
    for item in page.borrow().display_items() {
        match item {
            DisplayItem::Rect {
                layout_point,
                layout_size,
                ..
            } => println!(
                "Rect x={} y={} width={} height={}",
                layout_point.x(),
                layout_point.y(),
                layout_size.width(),
                layout_size.height()
            ),
            DisplayItem::Text {
                text, layout_point, ..
            } => println!(
                "Text x={} y={} {text:?}",
                layout_point.x(),
                layout_point.y()
            ),
        }
    }

    ExitCode::SUCCESS
}
