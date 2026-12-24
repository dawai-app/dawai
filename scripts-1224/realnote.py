import re
s=open('/work/realhear.py').read().replace("/work/hear/target/debug/dawai","/work/dawai-note")
a=s.index("    all_=tool("); b=s.index("finally:")
s=s[:a]+'''    tool('hear',me=me,what=['Bass'],note='G1 1 v100')
    tool('hear',me=me,what=['Kick'],note='C2 .25')
    tool('hear',me=me,what=['Kick'],note='E5 1')
    tool('hear',me=me,what=['Pad'],note='C4 4')
    tool('hear',me=me,note='C4 4')
    tool('hear',me=me,what=['Bass'],note='C2 100000')
'''+s[b:]
open('/work/realnote2.py','w').write(s)
