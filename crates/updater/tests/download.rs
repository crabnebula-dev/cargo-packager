// SPDX-License-Identifier: Apache-2.0 OR MIT

use cargo_packager_updater::{Config, DownloadOptions, Error, Update, UpdateFormat};
use std::{
    io::{Cursor, Read},
    ops::ControlFlow,
    time::Duration,
};
use tiny_http::{Header, Response, Server};

fn serve<R: Read + Send + 'static>(response: Response<R>) -> Update {
    let server = Server::http("127.0.0.1:0").unwrap();
    // Construct the update without a prior endpoint check so client initialization
    // is exercised independently of Updater::check.
    let update = Update {
        config: Config {
            dangerous_insecure_transport_protocol: true,
            ..Default::default()
        },
        body: None,
        current_version: "1.0.0".into(),
        version: "1.2.3".into(),
        date: None,
        target: "linux-x86_64".into(),
        extract_path: Default::default(),
        download_url: format!("http://{}", server.server_addr()).parse().unwrap(),
        signature: String::new(),
        timeout: Some(Duration::from_secs(5)),
        headers: Default::default(),
        format: UpdateFormat::AppImage,
    };
    std::thread::spawn(move || {
        if let Ok(Some(request)) = server.recv_timeout(Duration::from_secs(5)) {
            let _ = request.respond(response);
        }
    });
    update
}

#[test]
fn rejects_excessive_declared_and_chunked_bodies() {
    let body = b"12345";
    for response in [
        Response::from_data(body.to_vec()),
        Response::new(200.into(), vec![], Cursor::new(body.to_vec()), None, None),
    ] {
        let mut received = 0;
        let result = serve(response).download_with_options(
            DownloadOptions::default().max_bytes(4),
            |n, _| {
                received += n;
                ControlFlow::Continue(())
            },
        );
        assert!(matches!(result, Err(Error::DownloadTooLarge { limit: 4 })));
        assert!(received <= 4);
    }
}

#[test]
fn exact_limit_still_requires_a_valid_signature() {
    let update = serve(Response::from_string("1234"));
    let mut received = 0;
    let result = update.download_with_options(DownloadOptions::default().max_bytes(4), |n, len| {
        assert!(n > 0, "progress must describe a nonempty chunk");
        assert_eq!(len, Some(4));
        received += n;
        ControlFlow::Continue(())
    });
    assert_eq!(received, 4);
    assert!(matches!(result, Err(Error::Minisign(_))));
}

#[test]
fn download_extended_preserves_the_terminal_notification_before_finish() {
    let update = serve(Response::from_string("1234"));
    let events = std::cell::RefCell::new(Vec::new());
    let result = update.download_extended(
        |n, _| events.borrow_mut().push(Some(n)),
        || events.borrow_mut().push(None),
    );
    assert!(events.borrow().ends_with(&[Some(0), None]));
    assert!(matches!(result, Err(Error::Minisign(_))));
}

#[test]
fn cancellation_stops_before_verification() {
    let update = serve(Response::from_string("1234"));
    let result = update.download_with_options(DownloadOptions::default(), |n, _| {
        assert!(n > 0);
        ControlFlow::Break(())
    });
    assert!(matches!(result, Err(Error::DownloadCancelled)));
}

#[test]
fn disabling_redirects_rejects_the_first_response() {
    let response = Response::empty(302)
        .with_header(Header::from_bytes("Location", "http://127.0.0.1:1/other").unwrap());
    let result = serve(response).download_with_options(
        DownloadOptions::default().follow_redirects(false),
        |_, _| ControlFlow::Continue(()),
    );
    assert!(matches!(result, Err(Error::Network(message)) if message.contains("302")));
}
