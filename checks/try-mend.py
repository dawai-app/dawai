p='crates/stage/src/asking.rs'; s=open(p).read()
a='''            Act::StartPlayer { player } | Act::EndPlayer { player } => (
                is_there(player, Kind::Player),'''
assert s.count(a)==1
s=s.replace(a,'''            Act::StartPlayer { player } | Act::EndPlayer { player } => (
                is_there(player, Kind::Player)
                    || matches!(act, Act::EndPlayer { .. }) && self.players.has(*player),''')
open(p,'w').write(s)
