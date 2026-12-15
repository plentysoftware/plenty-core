//! The parity tool (Plenty Plants' model check in GitHub Actions): runs a classifier on prepared inputs and photos
//! and prints each one's top five as JSON, to compare with what TensorFlow Lite answers for the same inputs.
//!
//! `cargo run --release --example classify -- <model.onnx> <labels.txt> <input>...`
//!
//! An input ending `.f32` is a framed tensor already (320 × 320 × 3 little-endian floats, as the check's Python
//! wrote it); anything else is a photo (PNG or JPEG), framed here with Iris 9's framing.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use plenty_ml::{sha256_hex, top, Classifier, Framing, Rgb};
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, labels, inputs @ ..] = &args[..] else {
        eprintln!("classify <model.onnx> <labels.txt> <input>...");
        std::process::exit(2);
    };
    let labels: Vec<String> = std::fs::read_to_string(labels)
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    let started = std::time::Instant::now();
    let c = Classifier::unchecked(std::fs::read(model).unwrap(), Framing::IRIS9, labels.len())
        .expect("the model loads");
    let load_ms = started.elapsed().as_millis();
    let mut out = Vec::new();
    for input in inputs {
        let (tensor, framed) = if input.ends_with(".f32") {
            let b = std::fs::read(input).unwrap();
            let t: Vec<f32> = b
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect();
            (t, String::new())
        } else {
            let img = image::open(input).unwrap().to_rgb8();
            let rgb = Rgb {
                width: img.width(),
                height: img.height(),
                data: img.into_raw(),
            };
            let f = Framing::IRIS9.frame(&rgb);
            (Framing::IRIS9.tensor(&rgb), sha256_hex(&f.data))
        };
        let t0 = std::time::Instant::now();
        let scores = c.run(&tensor).expect("the model runs");
        let ms = t0.elapsed().as_millis();
        let best: Vec<_> = top(&scores, 5, 0.0)
            .into_iter()
            .map(|(i, s)| json!([labels[i], s]))
            .collect();
        out.push(json!({ "input": input, "framed_sha256": framed, "ms": ms, "top5": best }));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({ "load_ms": load_ms, "results": out })).unwrap()
    );
}
