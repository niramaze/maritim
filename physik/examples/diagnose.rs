use maritim_physik::{schiff::*, wasser::*, konst::*, seegang::*};
fn l(id:&str,t:f64)->(Schiff,Umgebung){let mut u=Umgebung::default();u.tiefe=t;(Schiff::aus_plan(&std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap(),&u).unwrap(),u)}
fn main(){
 for (id,hm,st,wi,ti,dauer) in [("motorboot_65",1.0,0.001,0.0,f64::INFINITY,30.),("motorboot_65",1.0,0.0,0.5,f64::INFINITY,30.),("motorboot_65",1.0,0.001,0.0,13.6,30.),("motorboot_65",0.3,0.0,0.5,f64::INFINITY,30.),("fischkutter_20",1.0,0.0,0.5,13.6,120.)]{
  let (mut s,u)=l(id,ti); s.zustand.r=st; let w=Umwelt{umgebung:u,wind_u10:wi,wind_aus:240f64.to_radians(),..Default::default()}; let mut pm=0f64;
  for i in 0..(dauer*100.) as usize{ let t=i as f64*0.01; s.schritt(0.01,&Steuer{hebel:((t-2.)*0.25).clamp(0.,hm),..Default::default()},&w); pm=pm.max(s.zustand.phi.abs());}
  println!("{id} h{hm} st{st} w{wi} t{ti}: {:.1} kn Kurs {:.1} Rollen max {:.2} zeta {:.3} Stoer {}",s.zustand.u/KNOTEN,s.zustand.psi.to_degrees(),pm.to_degrees(),s.zustand.zeta,s.stoerungen);}
 let (mut s,u)=l("motorboot_65",f64::INFINITY); let wf=Wellenfeld::jonswap(1.9,6.5,3.3,1.0,2.0,f64::INFINITY,20,7,3); let w=Umwelt{umgebung:u,wellen:Some(wf.clone()),..Default::default()}; let (mut pm,mut frei)=(0f64,0f64);
 for _ in 0..18000{ s.schritt(0.01,&Steuer::default(),&w); pm=pm.max(s.zustand.phi.abs()); let z=&s.zustand; frei=frei.max(-z.zeta-wf.hoehe(z.n,z.o,z.t));}
 println!("motorboot Leerlauf Hs 1,9: Rollen max {:.1} Grad, hoechstens {:.2} m ueber oertlicher Wasserlinie (T {:.2})",pm.to_degrees(),frei,s.t0);
}
