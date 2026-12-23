const b=require('./base.js');const n=(at,p,len,vel)=>({at,p,len,vel});
const echoN=[...Array(5).keys()].flatMap(k=>[55,58,62,65].map(p=>n(k==0?12.75:12.75+.75*k,p,k==4?.25:.35,Math.round(95*Math.sqrt(Math.pow(.75,k))))));
const duck=(id,more)=>({id,name:'Duck',is:'compressor',set:{threshold:-12,ratio:8,attack:1,release:90,...more}});
const wide=(id,cut,res,w)=>({id,name:'Voices',is:'notes',set:{release:90,voices:8},inside:[{id:id+'e',name:'Pluck',is:'envelope',set:{attack:1,decay:220}},
 {id:id+'0',name:'Saw left',is:'saw',set:{tune:-.07,level:-12}},{id:id+'1',name:'Saw right',is:'saw',set:{tune:.07,level:-12}},
 {id:id+'p0',name:'Left',is:'level',set:{pan:-w}},{id:id+'p1',name:'Right',is:'level',set:{pan:w}},{id:id+'f',name:'Filter',is:'filter',set:{cutoff:cut,resonance:res}}]});
const wc=(id,o)=>[[id+'0',id+'p0','sound'],[id+'1',id+'p1','sound'],[id+'p0',id+'f','sound'],[id+'p1',id+'f','sound'],[id+'e',id+'f','cutoff',o],[id+'f',id,'out']];
const hat=(id,note,dec,lv)=>({id,is:'notes',set:{lowest:note,highest:note,velocity:60,attack:.1,decay:dec,sustain:0,release:20},inside:[{id:id+'n',is:'noise',set:{level:lv}},{id:id+'f',is:'filter',set:{kind:'High',cutoff:7000}}]});
const bar=(id,note,r)=>({id,is:'notes',set:{lowest:note,highest:note,until:'The end',velocity:60},inside:[[523,1100,-27],[1187,650,-28],[1733,450,-29]].map(([hz,tail,lv],i)=>({id:id+i,is:'kick',set:{tune:Math.round(hz*r),punch:0,tail,level:lv}}))});
const hands=[['A',.1,53],['B',11,55],['C',22,57]];
module.exports={bpm:126,beats:64,
macros:[{id:'energy',is:'macro',set:{value:40}},{id:'air',is:'macro',set:{value:50}},{id:'pump',is:'macro',set:{value:60}}],
tracks:[
{name:'Kick',level:-1,nodes:[{id:'kick',is:'notes',set:{lowest:36,highest:36,until:'The end',velocity:60},inside:[{id:'kicks',is:'kick',set:{tune:47,punch:38,tail:370,level:-4}},{id:'kick3',is:'kick',set:{tune:141,punch:38,tail:370,level:-21.6}}]}]},
{name:'Drums',level:0,nodes:[hat('hat',42,33,-21.5),hat('open',46,180,-27.5),
 {id:'clap',is:'notes',set:{lowest:39,highest:39,velocity:60,attack:.1,decay:125,sustain:0,release:60},inside:[
  ...hands.map(([k,a])=>({id:'he'+k,is:'envelope',set:{attack:a,decay:60,sustain:0}})),...hands.map(([k])=>({id:'hn'+k,is:'noise',set:{level:-60}})),
  {id:'room',is:'noise',set:{level:-16}},{id:'cf',is:'filter',set:{kind:'Band',cutoff:1600,resonance:20}}]}]},
{name:'Bass',level:0,nodes:[{id:'bass',is:'notes',set:{play:'Mono',release:40},inside:[{id:'basse',is:'envelope',set:{attack:1,decay:220}},{id:'bass0',is:'saw',set:{level:-9}},{id:'bassf',is:'filter',set:{cutoff:140,resonance:35}}]},duck('bduck')]},
{name:'Chord',level:-3,nodes:[wide('ch',320,35,60),duck('cduck')]},
{name:'Echo',level:-4.5,nodes:[wide('ec',320,35,90),duck('educk')]},
{name:'Metal',level:0,pan:35,nodes:[bar('metal',60,1),bar('up',63,1.189207)]}],
cables:[['kicks','kick','out'],['kick3','kick','out'],['kick','Kick mute','sound'],
...['hat','open'].flatMap(h=>[[h+'n',h+'f','sound'],[h+'f',h,'out'],[h,'Drums mute','sound']]),
...hands.flatMap(([k,,a])=>[['he'+k,'hn'+k,'level',a],['hn'+k,'cf','sound']]),['room','cf','sound'],['cf','clap','out'],['clap','Drums mute','sound'],
['bass0','bassf','sound'],['basse','bassf','cutoff',26],['bassf','bass','out'],['bass','bduck','sound'],['Kick raw','bduck','trigger'],['bduck','Bass mute','sound'],
...wc('ch',30),['ch','cduck','sound'],['Kick raw','cduck','trigger'],['cduck','Chord mute','sound'],
...wc('ec',30),['ec','educk','sound'],['Kick raw','educk','trigger'],['educk','Echo mute','sound'],
...[0,1,2].flatMap(i=>[['metal'+i,'metal','out'],['up'+i,'up','out']]),['metal','Metal mute','sound'],['up','Metal mute','sound'],
['energy','bassf','cutoff',18],['energy','chf','cutoff',30],['energy','ecf','cutoff',30],
['air','hatn','level',11],['air','openn','level',11],['air','hat','decay',2.5],['air','open','decay',2],['air','room','level',8],['air','clap','decay',2],['pump','bduck','threshold',-26],['pump','cduck','threshold',-26],['pump','educk','threshold',-26]],
curves:[],clips:b.clips(echoN)};
