const n=(at,p,len,vel)=>({at,p,len,vel});
exports.kickN=[0,1,2,3].map(a=>n(a,36,.96,127));
exports.drumN=[...Array(16).keys()].filter(i=>i%4!=2).map(i=>n(i/4,42,.2,60+20*(i%3))).concat([.5,1.5,2.5,3.5].map(a=>n(a,46,.6,100)),[n(1,39,.65,110),n(3,39,.65,120)]);
exports.bassN=[[.5,33,100],[.75,33,80],[1.5,33,110],[2.75,36,90],[3.5,33,110],[4.5,33,100],[4.75,33,80],[5.5,33,110],[6.75,31,90],[7.5,40,110]].map(([a,p,v])=>n(a,p,.22,v));
exports.chordN=[[1.5,57],[4.75,57],[9.5,57],[12.75,55]].flatMap(([a,r])=>[0,3,7,10].map(u=>n(a,r+u,.35,95)));
exports.metalN=[n(2.25,60,2.5,100),n(6.75,63,.24,70),n(7,60,2.5,50)];
exports.clips=(echo)=>[{track:'Kick',at:0,for:64,loop:4,notes:exports.kickN},{track:'Drums',at:8,for:56,loop:4,notes:exports.drumN},{track:'Bass',at:0,for:64,loop:8,notes:exports.bassN},{track:'Chord',at:16,for:48,loop:16,notes:exports.chordN},{track:'Metal',at:32,for:32,loop:12,notes:exports.metalN},...(echo?[{track:'Echo',at:16,for:48,loop:16,notes:echo}]:[])];
