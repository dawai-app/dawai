// Makes a sample from what's heard. It does nothing until the instruments epic builds it.
import { tools } from "../slot.ts";

export default tools({ order: 20, name: "Turn into a sample", buttons: () => [{ id: "sample", name: "Turn into a sample" }] });
