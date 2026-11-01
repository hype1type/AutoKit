//! 临时：把一页 PDF 渲成 PNG，用来肉眼确认渲染效果（不长期保留）。
use carre_core::pdf::PdfDoc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = &args[0];
    let index: usize = args.get(1).map(|s| s.parse().unwrap()).unwrap_or(0);
    let out = &args[2];
    let doc = PdfDoc::open(path).expect("open");
    println!("pages = {}", doc.pages());
    let started = std::time::Instant::now();
    let rendered = doc.render(index, 2.6).expect("render");
    println!(
        "page {} = {}x{} (scale {:.2}) in {:?}",
        index,
        rendered.image.width(),
        rendered.image.height(),
        rendered.scale,
        started.elapsed()
    );
    rendered.image.save(out).expect("save");
}
