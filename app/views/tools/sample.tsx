// Makes a sample from what's heard. It does nothing until the instruments epic builds it.
import { notYet } from "../model.ts";
import { tools } from "../slot.ts";

export default tools({ order: 20, name: "Turn into a sample", buttons: ({ act }) => [{ id: "sample", name: "Turn into a sample", cannot: notYet(act, "sample") }] });
