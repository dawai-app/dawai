const s=require('./new.js');const C=Object.fromEntries(s.clips.map(c=>[c.track,c]));
const at=(t,from,to)=>({...C[t],at:(from-1)*4,for:(to-from+1)*4});
const held=(from,to)=>({track:'Pad',at:(from-1)*4,for:(to-from+1)*4,loop:16,notes:[...[57,60,64,67].map(p=>({at:0,p,len:12,vel:80})),...[55,58,62,65].map(p=>({at:12,p,len:4,vel:80}))]});
const E=process.env,LV=+(E.PADL??-7),CUT=+(E.PADC??400),ECUT=+(E.PADE??30);
const pad={name:'Pad',level:LV,nodes:[{id:'pad',is:'notes',set:{attack:300,release:1200,voices:8},inside:[
 {id:'pa0',is:'saw',set:{tune:-.06,level:-12}},{id:'pa1',is:'saw',set:{tune:.06,level:-12}},{id:'pap0',is:'level',set:{pan:-80}},{id:'pap1',is:'level',set:{pan:80}},{id:'paf',is:'filter',set:{cutoff:CUT,resonance:10}}]},
 {id:'pduck',name:'Duck',is:'compressor',set:{threshold:-12,ratio:8,attack:1,release:90}}]};
module.exports={...s,beats:256,tracks:[...s.tracks,pad],cables:[...s.cables,['pa0','pap0','sound'],['pa1','pap1','sound'],['pap0','paf','sound'],['pap1','paf','sound'],['paf','pad','out'],['pad','pduck','sound'],['Kick raw','pduck','trigger'],['pduck','Pad mute','sound'],['energy','paf','cutoff',ECUT],['pump','pduck','threshold',-26]],
clips:[at('Kick',9,32),at('Kick',41,60),at('Drums',3,32),at('Drums',41,60),at('Bass',7,32),at('Bass',37,58),at('Chord',1,64),at('Echo',5,64),at('Metal',17,32),at('Metal',41,60),held(1,8),held(33,40),held(57,64)]};
