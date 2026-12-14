use std::process::ExitCode;

use saba_core::http::HttpClient;
use saba_core::http::HttpResponse;
use saba_core::url::Url;

mod http_client;
use http_client::StdHttpClient;

fn main() -> ExitCode {
    let Some(arg) = std::env::args().nth(1) else {
        eprintln!("usage: saba <url>");
        return ExitCode::from(2);
    };
    let url = match arg.parse::<Url>() {
        Ok(url) => url,
        Err(e) => {
            eprintln!("invalid url: {e}");
            return ExitCode::from(2);
        }
    };

    match StdHttpClient::new().get(&url) {
        Ok(res) => {
            print_response(&res);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

fn print_response(res: &HttpResponse) {
    println!(
        "{} {} {}",
        res.version().as_str(),
        res.status_code(),
        res.reason()
    );
    for header in res.headers() {
        println!("{}: {}", header.name(), header.value());
    }
    println!();
    print!("{}", res.body());
}
