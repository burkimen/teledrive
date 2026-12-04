/**
 * Uzak indeksteki düz yolları klasör ağacına çevirir.
 *
 * Girdi: `[{ name: "Project/Sekban/logo.png", size }]`
 * Çıktı: bir klasörün altındaki alt klasörler ve dosyalar.
 * Saf fonksiyon: arayüzden bağımsız, tekrar kullanılabilir.
 */

const SEP = "/";

/** "a/b/c.txt" → ["a", "b", "c.txt"] */
export function segments(path) {
  return String(path || "").split(SEP).filter(Boolean);
}

/** Bir yolun üst klasörü: "a/b/c.txt" → "a/b" */
export function parentOf(path) {
  const parts = segments(path);
  parts.pop();
  return parts.join(SEP);
}

/** Bir klasörün altındaki klasörler ve dosyalar. */
export function listDir(files, dir = "") {
  const prefix = dir ? dir + SEP : "";
  const folders = new Map();
  const leaf = [];

  for (const file of files || []) {
    const full = String(file.name || "");
    if (!full.startsWith(prefix)) continue;
    const rest = full.slice(prefix.length);
    if (!rest) continue;

    const at = rest.indexOf(SEP);
    if (at === -1) {
      leaf.push(file);
      continue;
    }
    const name = rest.slice(0, at);
    const entry = folders.get(name) || { name, path: prefix + name, count: 0, size: 0 };
    entry.count += 1;
    entry.size += file.size || 0;
    folders.set(name, entry);
  }

  const sort = (a, b) => a.name.localeCompare(b.name, "tr");
  return { folders: [...folders.values()].sort(sort), files: leaf.sort(sort) };
}

/** Gezinti çubuğu için: [{ name, path }] — ilk öğe kök. */
export function crumbs(dir) {
  const parts = segments(dir);
  const out = [{ name: "", path: "" }];
  parts.forEach((name, index) => out.push({ name, path: parts.slice(0, index + 1).join(SEP) }));
  return out;
}

/** Arama: ad ya da tam yol içinde geçsin. */
export function search(files, query) {
  const needle = String(query || "").toLocaleLowerCase("tr");
  if (!needle) return [];
  return (files || []).filter((file) => String(file.name || "").toLocaleLowerCase("tr").includes(needle));
}
