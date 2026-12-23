// The examples in crates/link/messages/, for tests that run without a browser.
import { readFileSync } from "node:fs";
import type { FromDawai } from "./messages.ts";

export const example = <T extends FromDawai>(name: string) => JSON.parse(readFileSync(new URL(`../../crates/link/messages/${name}.json`, import.meta.url), "utf8")) as T;
