use choreo::backend::web_backend::WebBackend;
use choreo::parser::ast::{Action, Condition, ReportFormat, Statement, TestSuiteSettings};
use choreo::parser::parser::parse;
use choreo::runner::TestRunner;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

struct TestServer {
    url: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl TestServer {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                let (mut stream, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(error) => panic!("accept failed: {error}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.ends_with(b"\r\n\r\n")
                    && !request.windows(4).any(|w| w == b"\r\n\r\n")
                {
                    let count = stream.read(&mut buffer).unwrap();
                    if count == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..count]);
                }
                let request = String::from_utf8(request).unwrap();
                let mut request_line = request.lines().next().unwrap().split_whitespace();
                let method = request_line.next().unwrap();
                let path = request_line.next().unwrap();
                let cookie = request
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .filter(|(name, _)| name.eq_ignore_ascii_case("cookie"))
                    .map(|(_, value)| value.trim())
                    .collect::<Vec<_>>()
                    .join("; ");
                let (status, headers, body) = match path {
                    "/login" => (
                        "302 Found",
                        "Location: /home\r\nSet-Cookie: session=abc; Path=/; HttpOnly\r\nSet-Cookie: narrow=yes; Path=/private\r\nSet-Cookie: secure=hidden; Path=/; Secure\r\nSet-Cookie: expired=gone; Path=/; Max-Age=0\r\n",
                        "",
                    ),
                    "/home" | "/private" | "/other" => (
                        "200 OK",
                        "X-Result: first\r\nX-Result: second\r\n",
                        cookie.as_str(),
                    ),
                    _ => ("404 Not Found", "", ""),
                };
                write!(stream, "HTTP/1.1 {status}\r\n{headers}X-Method: {method}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        Self {
            url,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let result = self.thread.take().unwrap().join();
        if !thread::panicking() {
            result.unwrap();
        }
    }
}

fn action(web: &mut WebBackend, action: Action) {
    assert!(web.execute_action(&action, &mut HashMap::new(), false));
}

fn get(web: &mut WebBackend, url: String) {
    action(web, Action::HttpGet { url });
}

#[test]
fn cookie_jar_redirects_and_repeated_headers() {
    let server = TestServer::new();
    let mut web = WebBackend::new();
    action(&mut web, Action::HttpFollowRedirects { enabled: false });
    get(&mut web, format!("{}/login", server.url));
    assert_eq!(web.last_response.as_ref().unwrap().status.as_u16(), 302);
    for (name, value) in [("LOCATION", "/home"), ("set-cookie", "narrow=yes")] {
        assert!(web.check_condition(
            &Condition::ResponseHeaderContains {
                name: name.into(),
                value: value.into(),
            },
            &mut HashMap::new(),
            false
        ));
    }
    assert!(!web.check_condition(
        &Condition::ResponseHeaderEquals {
            name: "location".into(),
            value: "/missing".into(),
        },
        &mut HashMap::new(),
        false
    ));
    for name in ["missing-header", "invalid header"] {
        assert!(!web.check_condition(
            &Condition::ResponseHeaderContains {
                name: name.into(),
                value: "".into(),
            },
            &mut HashMap::new(),
            false
        ));
    }

    get(&mut web, format!("{}/private", server.url));
    let body = &web.last_response.as_ref().unwrap().body;
    assert!(
        body.contains("session=abc") && body.contains("narrow=yes"),
        "{body}"
    );
    assert!(!body.contains("expired=gone"), "{body}");
    assert!(!body.contains("Path="), "{body}");
    assert!(web.check_condition(
        &Condition::ResponseHeaderEquals {
            name: "x-result".into(),
            value: "second".into(),
        },
        &mut HashMap::new(),
        false
    ));
    get(&mut web, format!("{}/other", server.url));
    let body = &web.last_response.as_ref().unwrap().body;
    assert!(
        body.contains("session=abc") && !body.contains("narrow=yes"),
        "{body}"
    );
    action(
        &mut web,
        Action::HttpSetCookie {
            key: "manual".into(),
            value: "value".into(),
        },
    );
    get(&mut web, format!("{}/other", server.url));
    let body = &web.last_response.as_ref().unwrap().body;
    assert!(
        !body.contains("session=abc") && body.contains("manual=value"),
        "{body}"
    );
    action(
        &mut web,
        Action::HttpClearCookie {
            key: "manual".into(),
        },
    );
    action(&mut web, Action::HttpClearHeaders);
    get(&mut web, format!("{}/other", server.url));
    let body = &web.last_response.as_ref().unwrap().body;
    assert!(
        body.contains("session=abc") && !body.contains("manual=value"),
        "{body}"
    );

    let mut other = WebBackend::new();
    get(&mut other, format!("{}/other", server.url));
    assert!(other.last_response.as_ref().unwrap().body.is_empty());

    action(&mut web, Action::HttpClearCookies);
    get(&mut web, format!("{}/other", server.url));
    assert!(web.last_response.as_ref().unwrap().body.is_empty());
    action(&mut web, Action::HttpFollowRedirects { enabled: true });
    get(&mut web, format!("{}/login", server.url));
    assert_eq!(web.last_response.as_ref().unwrap().status.as_u16(), 200);
    assert!(
        web.last_response
            .as_ref()
            .unwrap()
            .body
            .contains("session=abc")
    );
}

#[test]
fn web_session_works_through_parser_and_runner() {
    let server = TestServer::new();
    let source = r#"
        actors: Web
        scenario "login" {
            test login "inspect the redirect" {
                given: Test can_start
                when:
                    Web follow_redirects false
                    Web http_post "${BASE}/login" with_body "user=alice"
                then:
                    Web response_status_is 302
                    Web response_header_equals "${HEADER}" "/home"
                    Web response_header_contains "Set-Cookie" "${COOKIE}"
            }
            test session "reuse login cookies" {
                given: Test has_succeeded login
                when: Web http_get "${BASE}/private"
                then:
                    Web response_status_is 200
                    Web response_body_contains "session=abc"
                    Web response_body_contains "narrow=yes"
            }
            test headers "inspect HEAD response headers" {
                given: Test has_succeeded session
                when: Web http_head "${BASE}/other"
                then:
                    Web response_header_equals "x-result" "second"
                    Web response_header_equals "x-method" "HEAD"
            }
        }
    "#;
    let mut suite = parse(source).unwrap();
    let scenarios = suite
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::Scenario(scenario) => Some(scenario.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    suite
        .statements
        .push(Statement::SettingsDef(TestSuiteSettings {
            timeout_seconds: 3,
            report_format: ReportFormat::None,
            ..Default::default()
        }));
    let variables = HashMap::from([
        ("BASE".into(), server.url.clone()),
        ("HEADER".into(), "LoCaTiOn".into()),
        ("COOKIE".into(), "session=abc".into()),
    ]);
    TestRunner::new(suite, ".".into(), variables, HashMap::new(), false)
        .run("web-session", &scenarios)
        .unwrap();
}
