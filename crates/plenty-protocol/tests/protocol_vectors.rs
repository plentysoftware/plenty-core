//! The protocol vectors (`vectors/protocol/`): real calls a phone makes, recorded from the Node server's black-box
//! tests. Rust must understand every answer the server gives: each error as a problem in plain words (never a bare
//! code), each answer that worked as a JSON object (or a file).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use plenty_protocol::answer::ErrorAnswer;
use plenty_testkit::{load, Writer};

#[test]
fn every_answer_the_node_server_gave_is_understood() {
    let v = load("protocol", Writer::Node).unwrap().json;
    let (mut calls, mut errors) = (0, 0);
    let mut endpoints = std::collections::BTreeSet::new();
    for (file, list) in v["files"].as_object().unwrap() {
        for c in list.as_array().unwrap() {
            calls += 1;
            let status = c["status"].as_u64().unwrap() as u16;
            let path = c["path"].as_str().unwrap();
            assert!(path.starts_with("/api/v1/"), "{file}: {path}");
            endpoints.insert(format!(
                "{} {}",
                c["method"].as_str().unwrap(),
                path.split('?').next().unwrap()
            ));
            let answer = &c["answer"];
            if status >= 400 {
                errors += 1;
                let body = serde_json::to_vec(answer).unwrap();
                let e = ErrorAnswer::parse(status, &body).unwrap_or_else(|| {
                    panic!("{file}: {status} {path}: not an error answer: {answer}")
                });
                let words = e.words();
                assert!(
                    !words.trim().is_empty() && words != e.code,
                    "{file}: {status} {path}: no plain words for {}",
                    e.code
                );
            } else {
                // a file (a download) comes back as bytes, not JSON
                assert!(
                    answer.is_object() || answer.is_null(),
                    "{file}: {status} {path}: {answer}"
                );
            }
        }
    }
    assert!(
        calls >= 150 && errors >= 10 && endpoints.len() >= 15,
        "{calls} calls, {errors} errors, {} endpoints",
        endpoints.len()
    );
}
