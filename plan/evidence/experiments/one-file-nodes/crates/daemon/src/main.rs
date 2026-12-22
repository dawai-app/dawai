// Throwaway: silent CoreAudio callback doing real engine work, timed on the real audio thread.
use cpal::traits::*; use engine::*; use doc::*; use serde_json::json; use std::sync::{Arc, atomic::*}; use std::time::Instant;
#[allow(dead_code)] async fn web() { let app: axum::Router = axum::Router::new().route("/ws", axum::routing::get(|w: axum::extract::WebSocketUpgrade| async { w.on_upgrade(|_s| async {}) })); let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); axum::serve(l, app).await.unwrap(); }
fn main() {
    let n: usize = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(40);
    if n == 0 { tokio::runtime::Runtime::new().unwrap().block_on(web()); }
    let mut d = Doc::default(); let mut e = Engine::new();
    let ops = (0..n).map(|i| Op::Put(format!("p{i}"), json!({"kind":"node","type": if i % 2 == 0 {"phaser"} else {"saw"},"order":i}).as_object().unwrap().clone())).collect();
    d.edit("a", ops, &Rules).unwrap(); e.swap(compile(&d));
    let dev = cpal::default_host().default_output_device().unwrap(); let ch = dev.default_output_config().unwrap().channels(); let sr = dev.default_output_config().unwrap().sample_rate();
    let ts = Arc::new((0..20000).map(|_| AtomicU32::new(0)).collect::<Vec<_>>()); let at = Arc::new(AtomicUsize::new(0)); let (t2, a2) = (ts.clone(), at.clone());
    let st = dev.build_output_stream(&cpal::StreamConfig { channels: ch, sample_rate: sr, buffer_size: cpal::BufferSize::Fixed(128) }, move |o: &mut [f32], _: &_| { let t = Instant::now(); let mut k = 0; while k < o.len() / ch as usize { std::hint::black_box(e.block()); k += 32; } o.fill(0.0); let i = a2.fetch_add(1, Ordering::Relaxed); if i < 20000 { t2[i].store(t.elapsed().as_nanos() as u32, Ordering::Relaxed); } }, |e| eprintln!("{e}"), None).unwrap();
    st.play().unwrap(); std::thread::sleep(std::time::Duration::from_secs(8)); drop(st);
    let c = at.load(Ordering::Relaxed).min(20000); let mut v: Vec<f32> = ts[20..c].iter().map(|x| x.load(Ordering::Relaxed) as f32 / 1000.0).collect(); v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{n} nodes, {} Hz, {} callbacks of 128: median {:.0} us, p99 {:.0}, max {:.0} (budget {:.0})", sr.0, v.len(), v[v.len() / 2], v[v.len() * 99 / 100], v[v.len() - 1], 128e6 / sr.0 as f32);
}
