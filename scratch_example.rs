use measure::*;
fn main(){let d=std::fs::read(std::env::args().nth(1).unwrap()).unwrap();let s:Vec<[f32;2]>=d[44..].chunks_exact(6).map(|c|[0,3].map(|o|(i32::from_le_bytes([0,c[o],c[o+1],c[o+2]])>>8) as f32/8388608.0)).collect();
let g=48000.0*60.0/126.0;let at=|b:f64|(b*g).round() as usize;let mut least=999;let mut all=vec![];
for k in 0..24{let from=at(8.0)+k*10;let h=hits(48000,&s[from..at(64.0)],CLEAR).unwrap();let mut n=0;for h in &h{let b=(h.frame+from) as f64/g*4.0;if ((b-b.round())/4.0*g/48.0).abs()<1.0{n+=1}else{all.push(format!("{:.2}",b/4.0))}}least=least.min(n)}
let h=hits(48000,&s[..at(8.0)],CLEAR).unwrap();println!("song, 24 starts: at least {least} drums within 1 ms, extra {all:?}; beats 0-8: {} hits",h.len());}
