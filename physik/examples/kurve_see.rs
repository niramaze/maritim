// Motorboot Vollgas, Ruder +35 Grad nach 11 s, Wind 4,5 m/s aus 240, optional Seegang Hs (Arg 2), Kurs 20 Grad
use maritim_physik::{schiff::*, wasser::*, konst::*, seegang};
fn main(){ let id=std::env::args().nth(1).unwrap_or("motorboot_65".into()); let hs: f64 = std::env::args().nth(2).map(|a| a.parse().unwrap()).unwrap_or(0.0);
 let p=std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap();
 let mut s=Schiff::aus_plan(&p,&Umgebung::default()).unwrap(); s.zustand.psi = 20f64.to_radians();
 let wellen = (hs > 0.0).then(|| seegang::Wellenfeld::jonswap(hs, 3.0, 3.3, 240f64.to_radians(), 10.0, f64::INFINITY, 40, 12, 7));
 let w=Umwelt{wind_u10:std::env::args().nth(4).map(|a| a.parse().unwrap()).unwrap_or(4.5),wind_aus:240f64.to_radians(),wellen,..Default::default()};
 let mut ruder=0.0;
 for i in 0..5000 { let t=i as f64*0.01; let t_r: f64 = std::env::args().nth(3).map(|a| a.parse().unwrap()).unwrap_or(11.0); let soll = if t>=t_r {35f64.to_radians()} else {0.}; ruder += ((soll-ruder) as f64).clamp(-1.5*35f64.to_radians()*0.01, 1.5*35f64.to_radians()*0.01);
  let st=Steuer{hebel:1.0,ruder,..Default::default()};
  s.schritt(0.01,&st,&w); let z=&s.zustand; if i%300==0 { println!("t {:5.1} u {:5.1} kn v {:5.2} r {:6.1} phi {:6.1} theta {:5.1} psi {:5.0} nass {:.2} gleit {}", t, z.u/KNOTEN, z.v, z.r.to_degrees(), z.phi.to_degrees(), z.theta.to_degrees(), z.psi.to_degrees().rem_euclid(360.), s.nass, s.gleit);} }
}
