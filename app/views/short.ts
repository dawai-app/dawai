// One or two letters in a search. dawai finds a part of a word only from three, so these the window looks for itself, at
// the beginnings of names.

/** Too few letters to ask dawai about. */
export const isShort = (typed: string) => typed.trim().length < 3;
/** A word of the name begins with what's typed. */
export const begins = (name: string, typed: string) => ` ${name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ")}`.includes(` ${typed.trim().toLowerCase()}`);
