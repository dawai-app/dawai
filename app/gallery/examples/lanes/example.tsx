// Two lanes from one file. One of them opens the example tab.
import { Button, Drawing, colours, drawGrid, drawPlayhead } from "../../../look/index.ts";
import { LaneRow } from "../../../views/row.tsx";
import { lanes } from "../../../views/slot.ts";

export default lanes({
  order: 80,
  name: "Example lanes",
  Show: ({ track, line, now, open }) => ["Example lane", "Another lane"].map((name, i) => (
    <LaneRow key={name} name={name} head={i ? undefined : <><h3>{name}</h3><Button small onPress={() => open({ tab: "example", track: track.id, at: "a lane" })}>Open the example</Button></>}>
      <div className="lane"><Drawing label={name} moves={() => [now.beat(), ...line.moves()]} draw={(c, w, h) => {
        drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
        c.fillStyle = colours.ink;
        c.fillRect(line.x(8), 20, line.x(16) - line.x(8), 20);
        drawPlayhead(c, line.x(now.beat()), 0, h);
      }} /></div>
    </LaneRow>)),
});
