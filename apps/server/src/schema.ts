/**
 * Brings the tables of a home or a mascot up to date. `shapes` are the steps from nothing to now, and what is in one of them never
 * changes: there is data that was made with it. `first` is what someone has who is from before the steps were counted.
 */
export function upgrade(storage: DurableObjectStorage, shapes: string[], first: number) {
  const known = storage.kv.get<number>('schema') ?? first
  if (known >= shapes.length) return
  storage.transactionSync(() => {
    for (const shape of shapes.slice(known)) storage.sql.exec(shape)
    storage.kv.put('schema', shapes.length)
  })
}
