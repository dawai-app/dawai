//! Does `rquickjs` stop code that never ends, and limit its memory? (#139)
//!
//! Each case needs a process of its own, because some can't be stopped any other way. From the top folder:
//!
//! cargo build --release -p players --example stops
//! p=target/release/examples/stops; $p | xargs -P4 -I{} sh -c "echo {}; timeout -s KILL 3 $p {}"
//!
//! The limits here are 50 ms, 16 MB of memory and 256 KB of stack.
use rquickjs::{Context, Runtime};
use std::time::{Duration, Instant};
const CASES: &[(&str, &str)] = &[
    ("loop", "while(true){}"),
    ("for_const", "for(;;);"),
    (
        "catch",
        "while(true){try{while(true){}}catch(e){}finally{continue}}",
    ),
    ("sort_callback", "[3,1,2].sort(()=>{while(true){}})"),
    ("replace_callback", "'a'.replace(/a/,()=>{while(true){}})"),
    ("getter", "({get x(){while(true){}}}).x"),
    ("valueOf", "1+{valueOf(){while(true){}}}"),
    ("toJSON", "JSON.stringify({toJSON(){while(true){}}})"),
    (
        "generator",
        "function*g(){while(true)yield 1}; for(const x of g()){}",
    ),
    (
        "spread_generator",
        "function*g(){while(true)yield undefined}; Math.max(...g())",
    ),
    ("regex", "/^(a+)+$/.test('a'.repeat(40)+'b')"),
    (
        "regex_lookahead",
        "/^(?=(a|aa)+$)b/.test('a'.repeat(60)+'c')",
    ),
    ("recursion", "function f(){return f()+1}; f()"),
    (
        "recursion_catch",
        "function f(){try{return f()+1}catch(e){return f()}}; f()",
    ),
    (
        "proxy_recursion",
        "let p={}; for(let i=0;i<1e5;i++)p=new Proxy(p,{}); p.x",
    ),
    ("nested_parse", "JSON.parse('['.repeat(1e6))"),
    ("nested_code", "eval('('.repeat(1e6))"),
    ("nested_regex", "new RegExp('('.repeat(1e6))"),
    ("huge_string", "let s='x'; while(true)s+=s"),
    ("huge_repeat", "'x'.repeat(2**30-1).length"),
    ("huge_array", "new Array(1e9).fill(1)"),
    ("push", "const a=[]; while(true)a.push(a)"),
    ("buffer", "new ArrayBuffer(2**31)"),
    (
        "memory_catch",
        "const k=[]; while(true){try{while(true)k.push(new Array(1000).fill(1))}catch(e){}}",
    ),
    ("map", "const m=new Map(); for(let i=0;;i++)m.set(i,i)"),
    ("bigint", "let b=3n; while(true)b=b*b"),
    // built-in functions that go through a claimed length
    ("indexOf_len", "[].indexOf.call({length:2**53-1},1)"),
    ("reverse_len", "[].reverse.call({length:2**53-1})"),
    ("join_len", "[].join.call({length:2**53-1},'')"),
    ("fill_len", "[].fill.call({length:2**53-1,set 0(v){}},1)"),
    (
        "fill_proxy",
        "[].fill.call(new Proxy({length:2**53-1},{set:()=>true}),1)",
    ),
    ("slice_len", "[].slice.call({length:2**53-1},0,2**32-1)"),
    ("copyWithin_len", "[].copyWithin.call({length:2**53-1},0,1)"),
    ("splice_len", "[].splice.call({length:2**53-1},0,1)"),
    ("shift_len", "[].shift.call({length:2**53-1})"),
    ("unshift_len", "[].unshift.call({length:2**53-2},1)"),
    ("sort_len", "[].sort.call({length:2**53-1})"),
    ("flat_len", "[].flat.call({length:2**53-1})"),
    (
        "concat_len",
        "[].concat.call([], {length:2**53-1,[Symbol.isConcatSpreadable]:true})",
    ),
    (
        "sparse_reverse",
        "const a=[]; a.length=2**32-1; a.reverse()",
    ),
    ("sparse_join", "const a=[]; a.length=2**32-1; a.join('')"),
    ("bigint_pow", "3n**600000n"),
    ("bigint_text", "(3n**600000n).toString().length"),
    (
        "string_search",
        "('a'.repeat(4e6)).indexOf('a'.repeat(2e6)+'b')",
    ),
    (
        "string_lastIndex",
        "('a'.repeat(4e6)).lastIndexOf('b'+'a'.repeat(2e6))",
    ),
    (
        "replaceAll_huge",
        "'a'.repeat(4e6).replaceAll('a','').length",
    ),
    ("array_from_len", "Array.from({length:2**32-1})"),
    (
        "iter_drop",
        "Iterator.from({next(){return {done:false}}}).toArray()",
    ),
];
fn main() {
    let name = std::env::args().nth(1);
    let Some(name) = name else {
        for c in CASES {
            println!("{}", c.0)
        }
        return;
    };
    let code = CASES.iter().find(|c| c.0 == name).unwrap().1;
    let rt = Runtime::new().unwrap();
    rt.set_memory_limit(16 << 20);
    rt.set_max_stack_size(256 << 10);
    let cx = Context::full(&rt).unwrap();
    let start = Instant::now();
    rt.set_interrupt_handler(Some(Box::new(move || {
        start.elapsed() > Duration::from_millis(50)
    })));
    let said = cx.with(|c| match c.eval::<rquickjs::Value, _>(code) {
        Ok(v) => format!("returned {}", v.type_name()),
        Err(_) => {
            let v = c.catch();
            v.as_exception()
                .and_then(|e| e.message())
                .unwrap_or_else(|| format!("threw {v:?}"))
        }
    });
    println!("{:>6} ms  {said}", start.elapsed().as_millis());
    // The same runtime must work for the next call.
    let start = Instant::now();
    rt.set_interrupt_handler(Some(Box::new(move || {
        start.elapsed() > Duration::from_millis(50)
    })));
    let again = cx.with(|c| c.eval::<i32, _>("[1,2,3].map(x=>x*2)[2]"));
    println!("{:>6}     afterwards: {again:?}", "");
}
