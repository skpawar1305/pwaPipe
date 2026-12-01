/**
 * IndexedDB persistence. NewPipe keeps subscriptions, history and bookmarks on
 * the device and never sends them anywhere; a PWA keeps them in IndexedDB for
 * the same reason.
 */

const DB_NAME = "pwapipe";
const DB_VERSION = 1;

export type StoreName = "subs" | "history" | "bookmarks" | "positions" | "kv";
const STORES: { name: StoreName; keyPath: string }[] = [
  { name: "subs", keyPath: "url" },
  { name: "history", keyPath: "url" },
  { name: "bookmarks", keyPath: "url" },
  { name: "positions", keyPath: "id" },
  { name: "kv", keyPath: "k" },
];

let dbPromise: Promise<IDBDatabase> | null = null;

function open(): Promise<IDBDatabase> {
  if (dbPromise) return dbPromise;
  dbPromise = new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      for (const s of STORES) {
        if (!db.objectStoreNames.contains(s.name)) {
          db.createObjectStore(s.name, { keyPath: s.keyPath });
        }
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  return dbPromise;
}

export async function getAll<T>(store: StoreName): Promise<T[]> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(store, "readonly");
    const req = tx.objectStore(store).getAll();
    req.onsuccess = () => resolve(req.result as T[]);
    req.onerror = () => reject(req.error);
  });
}

export async function put(store: StoreName, value: unknown): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(store, "readwrite");
    tx.objectStore(store).put(value);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
}

export async function del(store: StoreName, key: IDBValidKey): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(store, "readwrite");
    tx.objectStore(store).delete(key);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
}

export async function clear(store: StoreName): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(store, "readwrite");
    tx.objectStore(store).clear();
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
}

export async function kvGet<T>(k: string): Promise<T | undefined> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction("kv", "readonly");
    const req = tx.objectStore("kv").get(k);
    req.onsuccess = () => resolve(req.result?.v as T | undefined);
    req.onerror = () => reject(req.error);
  });
}

export async function kvSet(k: string, v: unknown): Promise<void> {
  return put("kv", { k, v });
}

/** Resume position, in seconds, for a video. */
export async function getPosition(id: string): Promise<number | null> {
  const all = await getAll<{ id: string; pos: number }>("positions");
  return all.find((p) => p.id === id)?.pos ?? null;
}
