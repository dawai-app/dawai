const s=require('./new.js');const b=require('./base.js');const C=Object.fromEntries(s.clips.map(c=>[c.track,c]));
const at=(t,from,to)=>({...C[t],at:(from-1)*4,for:(to-from+1)*4});
module.exports={...s,beats:256,clips:[at('Kick',1,32),at('Kick',41,60),at('Drums',3,32),at('Drums',41,60),at('Bass',1,32),at('Bass',37,58),at('Chord',9,64),at('Echo',9,64),at('Metal',17,32),at('Metal',41,60)]};