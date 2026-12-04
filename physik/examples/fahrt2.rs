use maritim_physik::{schiff::*, wasser::*, konst::*};
fn main(){ for id in ["feeder_140","produktentanker_183","kuemo_90","gms_110"] {
 let mut s=Schiff::aus_plan(&std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap(),&Umgebung::default()).unwrap();
 let w=Umwelt::default(); for _ in 0..18000 { s.schritt(0.1,&Steuer{hebel:1.0,..Default::default()},&w); }
 if let Schub::Welle{prop,motor,w:ww,..} = &s.schub[0] { let va=s.zustand.u*(1.-ww); let (th,q)=prop.kraefte(1025.,motor.n,va);
  println!("{id}: {:.2} kn  n {:.3}/{:.3} rps  P {:.0}/{:.0} kW  T {:.0} kN fuellung {:.2}", s.zustand.u/KNOTEN, motor.n, motor.n_nenn, q*2.*std::f64::consts::PI*motor.n/1000., motor.p_nenn/1000., th/1000., motor.fuellung); } }
}
