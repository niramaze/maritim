// Auflaufen auf einen Sandstrand: Tiefe 2,7 m, ab n = 300 m Anstieg 1:N (Arg 2, Standard 40) bis ueber Wasser. Kurs Nord, Vollgas.
use maritim_physik::{schiff::*, wasser::*, konst::*};
struct Strand(f64);
impl Tiefenfeld for Strand { fn tiefe(&self, n: f64, _o: f64) -> f64 { (2.7 - (n - 300.0).max(0.0) / self.0).min(2.7) } }
fn main(){ let id=std::env::args().nth(1).unwrap_or("motorboot_65".into()); let k: f64 = std::env::args().nth(2).map(|a| a.parse().unwrap()).unwrap_or(40.0);
 let p=std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap();
 let mut s=Schiff::aus_plan(&p,&Umgebung::default()).unwrap(); let st = Steuer{hebel:1.0,..Default::default()};
 let w=Umwelt::default(); let feld = Strand(k); let mut hmax=f64::MIN; let mut tmax=0f64;
 for i in 0..6000 { let t=i as f64*0.01; s.schritt_felder(0.01,&st,&w,&Felder{tiefe:Some(&feld),..Default::default()});
  let ([gn,_,gh],[_,nick,_])=s.lage_g(); let z=&s.zustand; if t>5.0 { hmax=hmax.max(gh - (s.kg - s.t0)); tmax=tmax.max(nick.abs()); }
  if i%100==0 && t<60.0 { println!("t {:5.1} n {:6.1} tiefe {:5.2} u {:5.1} kn G-Hub {:5.2} m Nicken(Bug hoch+) {:5.1} nass {:.2}", t, gn, feld.tiefe(gn,0.0), z.u/KNOTEN, gh-(s.kg-s.t0), nick.to_degrees(), s.nass); } }
 println!("max Hub G {hmax:.2} m, max |Nicken| {:.1} Grad, stoerungen {}", tmax.to_degrees(), s.stoerungen);
}
