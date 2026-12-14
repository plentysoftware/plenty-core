//! Reads pictures with plenty-ocr and writes what it read beside each, as `<picture>.ocrs.txt` (the OCR comparison
//! in CI; nothing is printed but counts). Usage: `read <models folder> <picture>...`

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let models = args.next().ok_or("the models folder")?;
    let reader = plenty_ocr::TextReader::from_folder(std::path::Path::new(&models))?;
    let mut n = 0;
    for path in args {
        let img = image::open(&path)?.to_rgba8();
        let started = std::time::Instant::now();
        let text = reader.read_rgba(
            img.as_raw(),
            img.width(),
            img.height(),
            plenty_ocr::Layout::Rows,
        )?;
        std::fs::write(format!("{path}.ocrs.txt"), text)?;
        eprintln!("{path}: {} ms", started.elapsed().as_millis());
        n += 1;
    }
    eprintln!("{n} read");
    Ok(())
}
