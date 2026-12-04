// Rumpfnetz eines Plans als OBJ (Planrahmen: x ab Heck, y Bb, z ueber Basis). Aufruf: cargo run --example netz_obj -- motorboot_65 > m.obj
use maritim_physik::geometrie::Rumpf;
fn main() {
    let id = std::env::args().nth(1).unwrap_or("motorboot_65".into());
    let r = Rumpf::aus_plantext(&std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap()).unwrap();
    let n = r.netz(24);
    println!("# {id}: {} Punkte, {} Dreiecke, Volumen {:.2} m3", n.punkte.len(), n.dreiecke.len(), n.volumen());
    for p in &n.punkte { println!("v {:.4} {:.4} {:.4}", p[0], p[1], p[2]); }
    for d in &n.dreiecke { println!("f {} {} {}", d[0] + 1, d[1] + 1, d[2] + 1); }
}
