import re
src=open('/work/realnote2.py').read().replace('/work/dawai-note','/work/dawai-6')
a=src.index("    tool('hear',me=me,what=['Bass'],note='G1 1 v100')"); b=src.index('finally:')
new='''    tool('edit',me=me,steps=[{"add":"track","name":"Synth"},{"add":"node","is":"notes","name":"Voice","to":"synth","inside":[{"is":"saw"},{"is":"filter","set":{"cutoff":"300 Hz"}},{"is":"envelope","set":{"attack":"10 ms","decay":"300 ms","sustain":"20 %"}}]},{"connect":"synth/envelope","to":"synth/filter.cutoff","by":"+36 st"}])
    tool('hear',me=me,what=['Synth'],note='A2 4 v100')
    tool('edit',me=me,steps=[{"set":{"synth/envelope.attack":"600 ms"}}])
    tool('hear',me=me,what=['Synth'],note='A2 4 v100')
    tool('hear',me=me,what=['Kick'],note='C2 .25')
    tool('hear',me=me,what=['Bass'],note='G1 1 v100')
    tool('find',me=me,query='dark warm bass')
    tool('find',me=me,names=['echo'])
    tool('look',me=me)
'''
open('/work/realjoin_run.py','w').write(src[:a].rstrip(' ')+new+src[b:])
