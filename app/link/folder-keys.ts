// Which folder in the browser's list is meant: a picked one by its number, and one inside it by the names of the folders it
// lies in too. The numbers of those are good only until dawai stops, so what stands open is remembered by name.
export const keyOf = (folder: number, names: readonly string[]) => JSON.stringify([folder, ...names]);
export function fromKey(key: string) {
  const [folder, ...names] = JSON.parse(key) as [number, ...string[]];
  return { folder, names };
}
