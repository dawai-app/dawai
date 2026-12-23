// The song, and nothing else. Times are quarter notes from the start of what they're in. at/for of clips from the song's start.
const n=(at,p,len,vel)=>({at,p,len,vel});
const chord=(at,ps,len,vel)=>ps.map((p,i)=>n(at,p,len,vel-(i?4:0)));
const every=(from,to,step,f)=>{const r=[];for(let b=from;b<to-1e-9;b+=step)r.push(...f(b));return r};
const Dm9=[53,57,60,64],Bb=[53,57,60,62],F=[52,55,57,60],C=[52,55,60,62];
const bars4=[Dm9,Bb,F,C].flatMap((c,i)=>[...chord(i*4,c,2.4,88),...chord(i*4+2.5,c,1.4,76)]);
const K=36,R=37,T=45,H=42;
const four=every(0,8,1,b=>[n(b,K,.25,112)]);
const hats=every(0,8,1,b=>[n(b+.5,H,.12,96)]);
const soft=[.25,1.75,3.25,4.25,5.75,6.75,7.25].map(b=>n(b,H,.12,58));
const rims=[n(1.75,R,.12,84),n(3,R,.12,100),n(5.75,R,.12,84),n(7,R,.12,100),n(7.75,R,.12,70)];
const toms=[n(6.5,T,.25,80)];
const bass4=[[38,38,50,36],[34,34,46,38],[41,41,48,38],[36,36,43,40]].flatMap(([a,b,c,d],i)=>[
 n(i*4+.5,a,.4,104),n(i*4+1.5,a,.35,100),n(i*4+1.75,b,.2,78),n(i*4+2.5,c,.4,96),n(i*4+3.5,d,.4,92)]);
const tuneA=[n(0,69,1.4,92),n(1.5,72,.5,84),n(2,74,1.4,100),n(3.5,72,.5,82),
 n(4,69,1.4,92),n(5.5,65,.5,80),n(6,67,1.9,88),
 n(8,69,1.4,92),n(9.5,72,.5,84),n(10,74,.75,98),n(10.75,76,.7,100),n(11.5,72,.5,84),
 n(12,74,1.4,96),n(13.5,72,.5,82),n(14,67,1.9,86)];
const tuneB=[n(16,69,1.4,94),n(17.5,72,.5,86),n(18,74,1.4,102),n(19.5,76,.5,92),
 n(20,77,1.4,106),n(21.5,74,.5,88),n(22,72,1.9,94),
 n(24,69,.9,92),n(25,72,.9,90),n(26,74,.75,98),n(26.75,76,.7,102),n(27.5,72,.5,88),
 n(28,74,3,100)];
module.exports={
 name:'First light',bpm:112,key:'D minor',beats:64,
 macros:[{id:'energy',name:'Energy',is:'macro',set:{value:40}}],
 tracks:[
 {name:'Drums',colour:2,level:-3,pan:0,nodes:[
  {id:'kickbox',name:'Kick',is:'notes',set:{lowest:K,highest:K,until:'The end'},rows:[['Kick',K,0]],inside:[
    {id:'kick',is:'kick',set:{tune:49,punch:28,tail:380,level:-4}}]},
  {id:'rimbox',name:'Rim',is:'notes',set:{lowest:R,highest:R,until:'The end'},rows:[['Rim',R,0]],inside:[
    {id:'rim',is:'kick',name:'Rim',set:{tune:780,punch:10,tail:35,level:-15}},
    {id:'rimpan',is:'level',name:'Rim place',set:{pan:-25}}]},
  {id:'tombox',name:'Tom',is:'notes',set:{lowest:T,highest:T,until:'The end'},rows:[['Tom',T,0]],inside:[
    {id:'tom',is:'kick',name:'Tom',set:{tune:110,punch:10,tail:260,level:-11}}]},
  {id:'hatbox',name:'Hat',is:'notes',set:{lowest:H,highest:H,attack:.5,decay:55,sustain:0,release:20},rows:[['Hat',H,0]],inside:[
    {id:'h1',is:'saw',name:'Metal 1',set:{tune:31,level:-12}},{id:'h2',is:'saw',name:'Metal 2',set:{tune:36.7,level:-12}},
    {id:'h3',is:'saw',name:'Metal 3',set:{tune:42.3,level:-12}},
    {id:'hf',is:'filter',name:'Only highs',set:{kind:'High',cutoff:7000}},
    {id:'hatpan',is:'level',name:'Hat place',set:{pan:20}}]},
  {id:'stut',name:'Stutter',is:'stutter',set:{slice:.5}}]},
 {name:'Bass',colour:5,level:-6,pan:0,nodes:[
  {id:'bassbox',name:'Voice',is:'notes',set:{play:'Mono',attack:3,decay:350,sustain:55,release:60},inside:[
    {id:'benv',is:'envelope',name:'Pluck',set:{attack:2,decay:240,sustain:0,release:120}},
    {id:'bsaw',is:'saw',set:{}},
    {id:'bfilt',is:'filter',set:{cutoff:170,resonance:15}}]},
  {id:'bduck',name:'Duck',is:'compressor',set:{threshold:-30,ratio:3,attack:3,release:110}}]},
 {name:'Chords',colour:8,level:-8,pan:0,nodes:[
  {id:'lfo',is:'lfo',name:'Slow sway',set:{cycle:16,depth:40}},
  {id:'chbox',name:'Voices',is:'notes',set:{attack:25,decay:1200,sustain:75,release:350},inside:[
    {id:'ca',is:'saw',name:'Saw left',set:{tune:-.06,level:-12}},{id:'cb',is:'saw',name:'Saw right',set:{tune:.06,level:-12}},
    {id:'cap',is:'level',name:'Left',set:{pan:-60}},{id:'cbp',is:'level',name:'Right',set:{pan:60}}]},
  {id:'cfilt',is:'filter',set:{cutoff:450,resonance:15}},
  {id:'cduck',name:'Duck',is:'compressor',set:{threshold:-26,ratio:2,attack:5,release:140}}]},
 {name:'Lead',colour:11,level:-9,pan:0,nodes:[
  {id:'lbox',name:'Voice',is:'notes',set:{voices:6,attack:6,decay:900,sustain:45,release:320},inside:[
    {id:'lenv',is:'envelope',name:'Pluck',set:{attack:4,decay:500,sustain:20,release:300}},
    {id:'lsaw',is:'saw',set:{level:-9}},{id:'lsaw2',is:'saw',name:'Saw, an octave down',set:{tune:-11.95,level:-15}},
    {id:'lfilt',is:'filter',set:{cutoff:600,resonance:15}}]}]},
 ],
 cables:[
  ['kick','kickbox','out'],['kickbox','stut','sound'],
  ['rim','rimpan','sound'],['rimpan','rimbox','out'],['rimbox','stut','sound'],
  ['tom','tombox','out'],['tombox','stut','sound'],
  ['h1','hf','sound'],['h2','hf','sound'],['h3','hf','sound'],['hf','hatpan','sound'],['hatpan','hatbox','out'],['hatbox','stut','sound'],
  ['stut','Drums mute','sound'],
  ['bsaw','bfilt','sound'],['bfilt','bassbox','out'],['benv','bfilt','cutoff',24],['bassbox','bduck','sound'],['kickbox','bduck','trigger'],['bduck','Bass mute','sound'],
  ['ca','cap','sound'],['cap','chbox','out'],['cb','cbp','sound'],['cbp','chbox','out'],['chbox','cfilt','sound'],['lfo','cfilt','cutoff',9],
  ['cfilt','cduck','sound'],['kickbox','cduck','trigger'],['cduck','Chords mute','sound'],
  ['lsaw','lfilt','sound'],['lsaw2','lfilt','sound'],['lenv','lfilt','cutoff',20],['lfilt','lbox','out'],['lbox','Lead mute','sound'],
  ['energy','cfilt','cutoff',24],['energy','bfilt','cutoff',12],['energy','lfilt','cutoff',18],['energy','lfo','depth',40],
 ],
 curves:[
  {node:'cfilt',setting:'cutoff',points:[[0,260,'line'],[32,650,'hold']]},
  {node:'stut',setting:'hold',points:[[0,false,'hold'],[30,true,'hold'],[32,false,'hold']]},
  {node:'stut',setting:'slice',points:[[0,.5,'hold'],[31,.25,'hold'],[32,.5,'hold']]},
 ],
 rows:['Start','Groove','Tune'],
 sections:[[0,'Start'],[16,'Groove'],[32,'Tune']],
 clips:[
  {track:'Drums',name:'Just the kick',at:0,for:16,loop:8,row:'Start',notes:[...four,...soft.filter(x=>x.at>3)]},
  {track:'Drums',name:'Groove',at:16,for:12,loop:8,row:'Groove',notes:[...four,...hats,...soft,...rims,...toms]},
  {track:'Drums',name:'Fill',at:28,for:4,loop:4,notes:[n(0,K,.25,112),n(1,K,.25,112),n(2,K,.25,112),n(.5,H,.12,96),n(1.5,H,.12,96),n(1.75,R,.12,84),n(2.25,T,.25,92)]},
  {track:'Drums',name:'Groove',at:32,for:28,loop:8,row:'Tune',same:1},
  {track:'Drums',name:'End',at:60,for:4,loop:4,notes:[n(0,K,.25,112),n(0,R,.12,84)]},
  {track:'Bass',name:'Walk',at:16,for:14,loop:16,row:'Groove',notes:bass4},
  {track:'Bass',name:'Walk',at:32,for:24,loop:16,row:'Tune',same:5},
  {track:'Bass',name:'End',at:56,for:8,loop:8,notes:[n(.5,41,.4,104),n(1.5,41,.35,100),n(2.5,36,.4,96),n(3.5,36,.4,92),n(4,38,3,96)]},
  {track:'Chords',name:'Four chords',at:0,for:56,loop:16,row:'Start',notes:bars4},
  {track:'Chords',name:'End',at:56,for:8,loop:8,notes:[...chord(0,F,1.9,88),...chord(2,C,1.9,84),...chord(4,[50,...Dm9],3.5,88)]},
  {track:'Lead',name:'Tune',at:32,for:32,loop:32,row:'Tune',notes:[...tuneA,...tuneB]},
 ],
};
