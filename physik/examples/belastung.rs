// Belastungsprobe aller Plaene: 1 Hartruder voll voraus, 2 Notstopp, 3 Sturm quer 20 m/s, 4 Seegang quer Hs = min(0,06 L, 4)
use maritim_physik::{schiff::*, wasser::*, konst::*, seegang::Wellenfeld};
fn main(){
 let mut ids: Vec<String> = std::fs::read_dir("../Bootsplaene/daten").unwrap().filter_map(|e| { let n = e.ok()?.file_name().into_string().ok()?; (n.ends_with(".txt") && !n.contains('_') || n.ends_with(".txt") && !n.ends_with("_material.txt") && !n.ends_with("_teile.txt") && n != "materialbibliothek.txt").then(|| n.trim_end_matches(".txt").to_string()) }).collect(); ids.sort();
 for id in ids { let Ok(s0)=Schiff::aus_plan(&std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap(),&Umgebung::default()) else { println!("{id}: kein Schiff"); continue };
  if s0.schub.is_empty() && s0.segel.is_none() { continue; }
  let lauf = |s: &mut Schiff, w: &Umwelt, f: &dyn Fn(f64)->Steuer, dauer: f64| -> (f64, f64) { let mut pm=0f64; let n=(dauer/0.05) as usize; for i in 0..n { s.schritt(0.05,&f(i as f64*0.05),w); pm=pm.max(s.zustand.phi.abs()); } (pm.to_degrees(), s.zustand.u/KNOTEN) };
  let ruhig = Umwelt::default(); let vor = (if s0.l>60. {600.} else {200.}) as f64;
  let mut a=s0.clone(); lauf(&mut a,&ruhig,&|_| Steuer{hebel:1.,..Default::default()},vor); let v0=a.zustand.u/KNOTEN;
  let mut h=a.clone(); let (p1,_)=lauf(&mut h,&ruhig,&|_| Steuer{hebel:1.,ruder:0.61,..Default::default()},120.);
  let mut st=a.clone(); let n0=st.zustand.n; let (p2,_)=lauf(&mut st,&ruhig,&|_| Steuer{hebel:-1.,..Default::default()},if s0.l>60. {600.} else {120.}); let weg=(st.zustand.n-n0)/s0.l;
  let mut w=s0.clone(); let sturm=Umwelt{wind_u10:20.,wind_aus:270f64.to_radians(),..Default::default()}; let (p3,_)=lauf(&mut w,&sturm,&|_| Steuer::default(),120.);
  let hs=(0.06*s0.l).min(4.); let wf=Wellenfeld::jonswap(hs,4.5*hs.sqrt(),3.3,0.0,2.0,f64::INFINITY,16,5,7);
  let mut g=s0.clone(); let see=Umwelt{wellen:Some(wf),..Default::default()}; let (p4,_)=lauf(&mut g,&see,&|_| Steuer::default(),180.);
  let st_=[&h,&st,&w,&g].iter().map(|x| x.stoerungen).sum::<u32>(); let was=[&h,&st,&w,&g].iter().map(|x| x.wasser_innen).fold(0f64,f64::max);
  let flag = if p1>60.||p3>60.||p4>60.||st_>0 {"  <<<"} else {""};
  println!("{id:24} L{:5.1} v0 {v0:5.1} kn | Hartruder Rollen {p1:5.1} | Stopp {weg:5.1} L Rollen {p2:4.1} | Sturm 20 m/s Rollen {p3:5.1} | Hs {hs:.1} quer Rollen {p4:5.1} | Wasser {was:.1} m3 Stoer {st_}{flag}", s0.l);
 }
}
