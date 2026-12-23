const b=require('./base.js');
const drum=(id,smp,note,lv)=>({id,is:'notes',set:{until:'The end',velocity:60,lowest:note,highest:note},inside:[{id:id+'s',is:'sampler',smp,root:note,set:{level:lv}}]});
const duck=id=>({id,is:'compressor',set:{threshold:-34,ratio:8,attack:1,release:110}});
const synth=(id,saws,cut,more)=>({id,is:'notes',set:more,inside:[{id:id+'e',is:'envelope',set:{attack:1,decay:220}},...saws.map((t,i)=>({id:id+i,is:'saw',set:{tune:t,level:-9-10*Math.log10(saws.length)}})),{id:id+'f',is:'filter',set:{cutoff:cut,resonance:35}}]});
const sc=(id,k,o)=>[...Array(k).keys()].map(i=>[id+i,id+'f','sound']).concat([[id+'e',id+'f','cutoff',o],[id+'f',id,'out']]);
module.exports={bpm:126,beats:64,macros:[{id:'energy',is:'macro',set:{}},{id:'bright',is:'macro',set:{}}],tracks:[
{name:'Kick',level:0,nodes:[drum('kick','kick',36,-5)]},
{name:'Drums',level:0,nodes:[drum('hat','hat',42,-9),drum('open','open',46,-14),drum('clap','clap',39,-5)]},
{name:'Bass',level:0,nodes:[synth('bass',[0],140,{play:'Mono',release:40}),duck('bduck')]},
{name:'Chord',level:-5,nodes:[synth('ch',[-.07,.07],320,{release:90,voices:8}),duck('cduck')]},
{name:'Echo',level:0,nodes:[{id:'feed',is:'feed',set:{level:-4}},{id:'stut',is:'stutter',set:{slice:.75,fade:25}}]},
{name:'Metal',level:0,pan:35,nodes:[drum('metal','metal',60,-13)].map(x=>(x.set.lowest=0,x.set.highest=127,x))}],
cables:[...['kick','hat','open','clap','metal'].map(d=>[d+'s',d,'out']),['kick','Kick mute','sound'],['hat','Drums mute','sound'],['open','Drums mute','sound'],['clap','Drums mute','sound'],['metal','Metal mute','sound'],
...sc('bass',1,26),['bass','bduck','sound'],['Kick raw','bduck','trigger'],['bduck','Bass mute','sound'],
...sc('ch',2,30),['ch','cduck','sound'],['Kick raw','cduck','trigger'],['cduck','Chord mute','sound'],
['Chord level','feed','sound'],['feed','stut','sound'],['stut','Echo mute','sound'],
['energy','bright','value',100],['bright','chf','cutoff',26],['energy','bassf','cutoff',12]],
curves:[{node:'energy',setting:'value',points:[[0,0,'hold'],[16,0,'line'],[48,100,'line'],[60,60,'hold']]},{node:'stut',setting:'hold',points:[[0,false,'hold'],[28.75,true,'hold'],[32,false,'hold'],[44.75,true,'hold'],[48,false,'hold'],[60.75,true,'hold'],[64,false,'hold']]}],
clips:b.clips()};
