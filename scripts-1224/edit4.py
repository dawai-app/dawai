import re
p='crates/mac/tests/settles.rs'; s=open(p).read()
a=s.index("        // By then it's at its full level. Before"); b=s.index("    }\n}\n",a)
s=s[:a]+'''        // By then it's at its full level. Before that, each sample still says which beat it's on.
        assert!(heard[300..] == song[300..heard.len()], "{samples} at a time");
        for i in 0..300 {
            let apart = beat(&heard[i]) - beat(&song[i]);
            // From one sample to the next it's 0.00004.
            assert!(apart.abs() < 0.00001, "{samples} at a time, sample {i}");
        }
'''+s[b:]
a="    // And the song never begins after that.\n"; assert s.count(a)==1
i=s.index("}\n",s.index(a))
s=s[:i]+"    assert_eq!(it.counts.numbers().song, 0.0);\n    assert_eq!(it.keeper.look(), State::Starting(A));\n"+s[i:]
open(p,'w').write(s)
