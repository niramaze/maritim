use maritim_physik::{schiff::*, wasser::*, konst::*};
fn main(){ let id=std::env::args().nth(1).unwrap();
 let p=std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap();
 let mut s=Schiff::aus_plan(&p,&Umgebung::default()).unwrap();
 println!("m {:.0} kg {:.2} gm {:.2} t0 {:.2} B {:.2} L {:.1} flosse {:?} ruder {} schub {}", s.masse,s.kg,s.gm,s.t0,s.b,s.l,s.flosse,s.ruder.len(),s.schub.len());
 let w=Umwelt{wind_u10:4.5,wind_aus:240f64.to_radians(),..Default::default()};
 for i in 0..9000 { let t=i as f64*0.01; let st=Steuer{hebel:((t-2.)*0.25).clamp(0.,1.),ruder:if t>=20. {35f64.to_radians()} else {0.},..Default::default()};
  s.schritt(0.01,&st,&w); let z=&s.zustand; if i%25==0 && t>=20. && t<std::env::args().nth(2).map(|a| a.parse().unwrap()).unwrap_or(32.) { println!("t {:5.1} u {:5.1} kn v {:5.2} r {:6.1} phi {:6.1} theta {:5.1} zeta {:5.2} delta {:5.1} nass {:.2}", t, z.u/KNOTEN, z.v, z.r.to_degrees(), z.phi.to_degrees(), z.theta.to_degrees(), z.zeta, z.delta.get(0).copied().unwrap_or(0.).to_degrees(), s.nass);} }
}
