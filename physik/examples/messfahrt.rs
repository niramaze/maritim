use maritim_physik::{schiff::*, wasser::*, konst::*};
fn main(){
 for e in std::fs::read_dir("../Bootsplaene/daten").unwrap(){ let p=e.unwrap().path(); let f=p.file_stem().unwrap().to_string_lossy().to_string();
  if f.ends_with("_teile")||f.ends_with("_material")||f=="materialbibliothek"{continue;}
  let t=std::fs::read_to_string(&p).unwrap();
  match Schiff::aus_plan(&t,&Umgebung::default()){ Err(e)=>println!("{f:24} FEHLER {e}"), Ok(s0)=>{
   let w=Umwelt{ufer:f64::INFINITY,..Default::default()};
   let mut s=s0.clone(); for _ in 0..3000{s.schritt(0.2,&Steuer{hebel:1.0,..Default::default()},&w);} let vv=s.zustand.u; let dr=s.zustand.psi;
   let n=s.anzeige.drehzahl;
   let x0=(s.zustand.n,s.zustand.o); let mut ts=0.0; while s.zustand.u>0.0 && ts<3000.0 {s.schritt(0.1,&Steuer{hebel:-1.0,..Default::default()},&w); ts+=0.1;}
   let stop=((s.zustand.n-x0.0).powi(2)+(s.zustand.o-x0.1).powi(2)).sqrt()/s.l;
   for _ in 0..1500{s.schritt(0.2,&Steuer{hebel:-1.0,..Default::default()},&w);} 
   println!("{f:24} L{:6.1} v {:6.2}/{:5.2} kn n {:6.2} r/s psi {:5.2} Stopp {:5.1} L {:5.0}s zurueck {:6.2} kn GM {:.2} Schub {}",s.l,vv/KNOTEN,s.v_entwurf/KNOTEN,n,dr,stop,ts,s.zustand.u/KNOTEN,s.gm,s.schub.len());
  }}}
}