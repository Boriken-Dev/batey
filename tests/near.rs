//! Announcing and hearing, on the loopback interface and a port nobody else uses. On Linux alone: listening for announcements on
//! Windows makes its firewall ask the person at the screen.
#![cfg(all(feature = "near", target_os = "linux"))]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use batey::near::{Announce, Change, Look, Network};

const LIMIT: Duration = Duration::from_secs(30);

fn network(port: u16) -> Network {
    let mut network = Network::default();
    network.interface = Some("lo".to_owned());
    network.port = port;
    network
}

fn announce(service: &str) -> Announce {
    Announce {
        service: service.to_owned(),
        name: "Ana's attic".to_owned(),
        host: "attic".to_owned(),
        at: "127.0.0.1:7000".parse().unwrap(),
        words: BTreeMap::from([("v".to_owned(), "1".to_owned())]),
    }
}

fn next(look: &mut Look) -> Change {
    let started = Instant::now();
    loop {
        if let Some(change) = look.next(Duration::from_secs(1)).unwrap() {
            return change;
        }
        assert!(started.elapsed() < LIMIT, "nothing was heard");
    }
}

#[test]
fn what_is_announced_is_heard_until_it_ends() {
    let network = network(45_411);
    let mut look = Look::start("_books._tcp", &network).unwrap();
    let other = announce("_films._tcp").start(&network).unwrap();
    let announced = announce("_books._tcp").start(&network).unwrap();
    let Change::Here(near) = next(&mut look) else {
        panic!("it is there");
    };
    assert_eq!(near.name, "Ana's attic");
    assert_eq!(near.at(), Some("127.0.0.1:7000".parse().unwrap()));
    assert_eq!(near.words.get("v").map(String::as_str), Some("1"));
    drop(announced);
    assert_eq!(next(&mut look), Change::Gone(near.id));
    drop(other);
    assert_eq!(look.next(Duration::from_millis(500)).unwrap(), None);
}
