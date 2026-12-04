import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";

/**
 * Çalışan sürümü verir. `v` önekiyle gösterilir; ayar ekranı ile kenar çubuğu
 * aynı kaynaktan okur ki iki yerde farklı sürüm yazmasın.
 */
export function useAppVersion() {
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion).catch(() => setVersion(""));
  }, []);
  return version;
}
