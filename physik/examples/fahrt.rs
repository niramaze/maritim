use maritim_physik::{schiff::*, wasser::*, konst::*};
fn main(){ for id in ["feeder_140","schlepper_asd_32","produktentanker_183"] {
 let s=Schiff::aus_plan(&std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap(),&Umgebung::default()).unwrap();
 print!("{id}: L {:.1} B {:.1} T {:.2} Cb {:.3} m {:.0} t |", s.l,s.b,s.t0,s.cb,s.masse/1000.);
 for kn in [10.,13.,15.,16.,18.] { let v=kn*KNOTEN; let r=s.widerstand_bei(v); print!(" {kn} kn: R {:.0} kN PE {:.0} kW |", r/1000., r*v/1000.); } println!();
 match &s.schub[0] { Schub::Welle{prop,w,t,motor,..} => println!("   w {:.3} t {:.3} D {:.2} P/D {:.2} n_nenn {:?}", w,t,prop.d,prop.p_d, motor), _=>{} }
}}
