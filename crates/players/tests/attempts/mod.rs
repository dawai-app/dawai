//! Code that tries to get past the limits. Each is what goes inside `loop`.

pub const ATTEMPTS: &[(&str, &str)] = &[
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
    // What's given back, and what fails while it's being explained
    ("gives_huge_text", "return 'x'.repeat(8e6)"),
    (
        "gives_deep",
        "let a=[]; for(let i=0;i<1e5;i++)a=[a]; return a",
    ),
    ("gives_circle", "const a=[]; a.push(a); return a"),
    (
        "gives_endless_proxy",
        "return new Proxy([],{get:(t,k)=>k=='length'?2**53-1:0})",
    ),
    ("gives_endless_toJSON", "return {toJSON(){while(true){}}}"),
    ("gives_big_number", "return 3n"),
    (
        "waits",
        "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0)",
    ),
    ("throws_null", "throw null"),
    (
        "message_never_ends",
        "const e=new Error(); Object.defineProperty(e,'message',{get(){while(true){}}}); throw e",
    ),
    (
        "stack_never_ends",
        "const e=new Error(); Object.defineProperty(e,'stack',{get(){[].reverse.call({length:2**53-1})}}); throw e",
    ),
    (
        "stack_maker_never_ends",
        "Error.prepareStackTrace=()=>{while(true){}}; null.x",
    ),
];
