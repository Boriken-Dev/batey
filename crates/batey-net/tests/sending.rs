//! Requests sent to a server on 127.0.0.1 through a direct `Network`.
#![cfg(feature = "client")]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use batey_net::client;
use batey_net::exchange;
use batey_net::http::{Header, HttpReply, HttpRequest, ReachExchange, failure, word};
use batey_net::network::Network;
use batey_net::route::Reach;
use guatiao::Bytes;
use guatiao::library::ProviderError;

/// Each request's head and body.
type Seen = Mutex<Vec<(String, Vec<u8>)>>;

/// Answers by path and keeps each request's head and body.
struct Server {
    at: String,
    seen: Arc<Seen>,
}

impl Server {
    fn start(elsewhere: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = format!("http://{}", listener.local_addr().expect("its address"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (kept, elsewhere) = (Arc::clone(&seen), elsewhere.to_owned());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (kept, elsewhere) = (Arc::clone(&kept), elsewhere.clone());
                std::thread::spawn(move || answer(stream, &kept, &elsewhere));
            }
        });
        Self { at, seen }
    }

    fn seen(&self) -> Vec<(String, Vec<u8>)> {
        self.seen.lock().expect("kept").clone()
    }
}

fn answer(stream: TcpStream, seen: &Seen, elsewhere: &str) {
    let mut reader = BufReader::new(stream);
    let mut head = String::new();
    while reader.read_line(&mut head).is_ok_and(|read| read > 2) {}
    let lower = head.to_ascii_lowercase();
    let mut body = Vec::new();
    if let Some(length) = lower.split("content-length: ").nth(1) {
        let length = length.split_whitespace().next().unwrap_or("0");
        body = vec![0; length.parse().expect("a length")];
        reader.read_exact(&mut body).expect("the body");
    }
    let path = head.split(' ').nth(1).unwrap_or("/").to_owned();
    seen.lock().expect("kept").push((head, body));
    let mut stream = reader.into_inner();
    let answer = match path.split('?').next().unwrap_or_default() {
        "/moved" => {
            "302 Found\r\nLocation: /here\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
                .to_owned()
        }
        "/away" => format!(
            "302 Found\r\nLocation: {elsewhere}/here\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        ),
        "/slow" => {
            std::thread::sleep(Duration::from_secs(5));
            return;
        }
        _ => "200 OK\r\nConnection: close\r\nContent-Length: 5\r\n\r\nhello".to_owned(),
    };
    let _ = write!(stream, "HTTP/1.1 {answer}");
}

fn direct() -> Network {
    Network::from_reach(&Reach::direct()).expect("a direct network")
}

fn get(url: String) -> HttpRequest {
    let mut request = HttpRequest::new("GET", url);
    request
        .headers
        .push(Header::new("Authorization", "planted"));
    request
}

fn fetch(request: HttpRequest) -> Result<HttpReply, ProviderError> {
    client::fetch(&direct(), request, 1024, None)
}

#[test]
fn a_request_goes_as_it_was_written_and_its_reply_comes_whole() {
    let server = Server::start("");
    let mut request = HttpRequest::new("POST", format!("{}/x?y=1", server.at));
    request.headers.push(Header::new("X-One", "1"));
    request.body = Some(Bytes(b"body".to_vec()));
    let reply = fetch(request).expect("a reply");
    assert_eq!((reply.head.status, &*reply.body.0), (200, &b"hello"[..]));
    let (head, body) = server.seen().remove(0);
    let head = head.to_ascii_lowercase();
    assert!(head.starts_with("post /x?y=1 http/1.1"), "{head}");
    assert!(head.contains("x-one: 1"), "{head}");
    assert!(!head.contains("user-agent"), "{head}");
    assert_eq!(body, b"body");
}

#[test]
fn a_redirect_is_followed_when_asked_and_takes_no_credential_to_another_origin() {
    let other = Server::start("");
    let server = Server::start(&other.at);
    let stays = fetch(get(format!("{}/moved", server.at))).expect("a reply");
    assert_eq!(stays.head.status, 302, "none is followed unasked");

    let mut near = get(format!("{}/moved", server.at));
    near.max_redirects = 1;
    assert_eq!(fetch(near).expect("a reply").head.status, 200);
    assert!(server.seen().last().expect("asked").0.contains("planted"));

    let mut far = get(format!("{}/away", server.at));
    far.max_redirects = 1;
    assert_eq!(fetch(far).expect("a reply").head.status, 200);
    let (head, _) = other.seen().remove(0);
    assert!(!head.contains("planted"), "{head}");
}

#[test]
fn a_gate_is_asked_for_each_address_before_it_is_reached() {
    let other = Server::start("");
    let server = Server::start(&other.at);
    let mut request = get(format!("{}/away", server.at));
    request.max_redirects = 1;
    let home = server.at.clone();
    let gate = move |url: &url::Url| {
        if url.as_str().starts_with(&home) {
            Ok(())
        } else {
            Err(failure("denied", "not this one"))
        }
    };
    let why = client::fetch(&direct(), request, 1024, Some(&gate)).expect_err("refused");
    assert_eq!(why.message(), "denied: not this one");
    assert!(other.seen().is_empty());
}

#[test]
fn a_failure_starts_with_its_word_and_quotes_nothing() {
    let server = Server::start("");
    let mut slow = get(format!("{}/slow?planted", server.at));
    slow.deadline_ms = Some(150);
    let nowhere = {
        let closed = TcpListener::bind("127.0.0.1:0").expect("a port");
        format!(
            "http://{}/planted",
            closed.local_addr().expect("its address")
        )
    };
    let long = client::fetch(&direct(), get(format!("{}/long", server.at)), 4, None);
    for (result, starts) in [
        (fetch(slow), word::TIMEOUT),
        (fetch(get(nowhere)), word::CONNECT),
        (fetch(get("ftp://planted".to_owned())), word::INVALID),
        (long, word::TOO_LARGE),
    ] {
        let why = result.map(|_| ()).expect_err(starts);
        assert!(why.message().starts_with(starts), "{}", why.message());
        assert!(!why.message().contains("planted"), "{}", why.message());
    }
}

#[test]
fn an_exchange_is_written_and_read_in_pieces() {
    let server = Server::start("");
    let mut request = HttpRequest::new("POST", format!("{}/x", server.at));
    request.body_length = Some(6);
    let exchange = exchange::begin(Arc::new(direct()), request, None).expect("begun");
    for piece in [&b"abc"[..], b"def"] {
        assert_eq!(exchange.write(piece).expect("written"), 3);
    }
    assert_eq!(exchange.finish().expect("a head").status, 200);
    let (mut all, mut some) = (Vec::new(), [0; 2]);
    loop {
        match exchange.read(&mut some, 2000).expect("read") {
            -1 => break,
            read => all.extend_from_slice(&some[..usize::try_from(read).expect("a count")]),
        }
    }
    assert_eq!(all, b"hello");
    assert!(exchange.is_over());
    assert_eq!(server.seen().remove(0).1, b"abcdef");
}

#[test]
fn a_cancelled_exchange_answers_no_more() {
    let server = Server::start("");
    let request = HttpRequest::new("GET", format!("{}/slow", server.at));
    let exchange = exchange::begin(Arc::new(direct()), request, None).expect("begun");
    exchange.cancel().expect("cancelled");
    assert!(exchange.is_over());
    assert!(exchange.finish().is_err());
}
