use maritim_physik::{schiff::*, wasser::*, seegang::Wellenfeld};
fn main(){ for id in ["gms_110","raddampfer_59","europaschiff_85"] {
 let mut s=Schiff::aus_plan(&std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap(),&Umgebung::default()).unwrap();
 println!("{id}: L {:.0} B {:.1} D {:.2} T {:.2} kg {:.2} gm {:.2} masse {:.0} t, Freibord {:.2}", s.l,s.b,s.d,s.t0,s.kg,s.gm,s.masse/1e3, s.d-s.t0);
 let hs=(0.06*s.l).min(4.); let wf=Wellenfeld::jonswap(hs,4.5*hs.sqrt(),3.3,0.0,2.0,f64::INFINITY,16,5,7);
 let w=Umwelt{wellen:Some(wf),..Default::default()};
 for i in 0..3600 { s.schritt(0.05,&Steuer::default(),&w); if i%100==0 { let z=&s.zustand; print!("{:.0}:{:.0}/{:.1} ", z.t, z.phi.to_degrees(), s.wasser_innen); } } println!();
}}
