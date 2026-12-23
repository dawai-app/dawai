// A button that opens a form, and one that can't be used now.
import { useState } from "react";
import { Button, Field } from "../../../look/index.ts";
import { tools } from "../../../views/slot.ts";

export default tools({
  order: 50,
  name: "Example buttons",
  buttons: ({ track }) => [
    { id: "form", name: "Example form", off: track.muted ? "The track is muted" : undefined, Form: ({ clip, close }) => {
      const [to, set] = useState("1");
      return <><p>For {clip?.name ?? "no clip"}</p><Field label="How much" value={to} onChange={set} /><Button small onPress={close}>Done</Button></>;
    } },
    ...(new URLSearchParams(location.search).get("examples") === "broken" ? [{ id: "broken", name: "Broken tool", Form: () => { throw new Error("this form always fails"); } }] : []),
    { id: "off", name: "Example switched off", off: "The grid is off" },
  ],
});
