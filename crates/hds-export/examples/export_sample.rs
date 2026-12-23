//! Export every drawing and report of a project file, for manual checks:
//! `cargo run -p hds-export --example export_sample -- house.hds out-dir`
use hds_building::Engine;
use hds_export::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (src, out) = (
        std::path::Path::new(&args[1]),
        std::path::Path::new(&args[2]),
    );
    let loaded = hds_project::load(src).expect("load");
    let e = Engine::with_assets(loaded.doc, None, loaded.assets);
    let s = e.snapshot();
    let levels: Vec<_> = s.document.levels.iter().map(|l| l.id).collect();
    for format in [DrawingFormat::Pdf, DrawingFormat::Svg, DrawingFormat::Dxf] {
        let o = PlanExportOptions {
            levels: levels.clone(),
            format,
            plan: PlanOptions::default(),
            sheet: SheetOptions::default(),
        };
        let r = export_plans(&s, &o, "23 Dec 2026", "plans").expect("export");
        for f in r.files {
            std::fs::write(out.join(f.name), f.bytes).unwrap();
        }
        println!("{format:?}: {:?}", r.warnings);
    }
    std::fs::write(
        out.join("report.pdf"),
        report_pdf(
            &s,
            &SheetOptions {
                paper: Paper::A4,
                landscape: false,
                ..Default::default()
            },
            "23 Dec 2026",
        ),
    )
    .unwrap();
    let r = report(&s);
    std::fs::write(
        out.join("quantities.csv"),
        report::report_csv(&r, ReportTable::Quantities),
    )
    .unwrap();
    std::fs::write(
        out.join("materials.csv"),
        report::report_csv(&r, ReportTable::Materials),
    )
    .unwrap();
}
