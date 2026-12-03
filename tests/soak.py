"""TeleDrive dayanıklılık testleri.

Amaç: mevcut özelliklerin nerede kırıldığını ölçmek. Her adım anında diske
yazılır; süreç askıda kalsa bile elde ne olduğu görülür.

Çalıştırma:  python tests/soak.py
"""

import json
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.request

BASE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXE = os.path.join(BASE, "TeleDrive.exe")
OUT = os.path.join(BASE, "tests", "soak-report.txt")
DRIVE = "T:\\"


def log(line):
    stamp = time.strftime("%H:%M:%S")
    with open(OUT, "a", encoding="utf-8") as handle:
        handle.write(f"[{stamp}] {line}\n")


def call(path, body=None, timeout=60):
    config_path = os.path.join(os.environ["APPDATA"], "TeleDrive", "gateway.json")
    config = json.load(open(config_path, encoding="utf-8"))
    request = urllib.request.Request(
        f"http://127.0.0.1:{config['port']}{path}",
        data=json.dumps(body or {}).encode(),
        headers={"x-teledrive-token": config["token"], "content-type": "application/json"},
        method="POST" if body is not None else "GET",
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return json.loads(response.read())
    except Exception as error:  # noqa: BLE001 - rapora yazılır
        return {"error": str(error)}


def timed(name, fn, limit=30):
    """Adımı en fazla `limit` saniye bekler; askıda kalan adım raporlanır."""
    box = {}

    def target():
        started = time.perf_counter()
        try:
            fn()
            box["result"] = "OK"
        except Exception as error:  # noqa: BLE001
            box["result"] = f"HATA {type(error).__name__}: {error}"
        box["seconds"] = time.perf_counter() - started

    thread = threading.Thread(target=target, daemon=True)
    thread.start()
    thread.join(limit)
    if "result" not in box:
        log(f"ASKIDA   {name}  (>{limit} sn)")
        return "ASKIDA"
    log(f"{box['result']:<8} {name}  [{box['seconds']:.2f} sn]")
    return box["result"]


def start_gateway():
    subprocess.run(["taskkill", "/f", "/im", "teledrive.exe"], capture_output=True)
    time.sleep(2)
    environment = dict(os.environ)
    environment["TELEDRIVE_DEBUG"] = "1"
    process = subprocess.Popen(
        [EXE, "gateway", "run"], cwd=BASE, env=environment,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    time.sleep(6)
    return process


def main():
    open(OUT, "w", encoding="utf-8").close()
    log(f"=== TeleDrive dayanıklılık testi ===")
    gateway = start_gateway()
    mounted = call("/mount", {"letter": "T"}, 120)
    log(f"mount: {mounted}")
    if not mounted.get("ok"):
        log("mount başarısız, test durduruldu")
        return

    # --- doğru veri yazılıyor mu -------------------------------------------
    def fsync_test():
        with open(os.path.join(DRIVE, "_f.bin"), "wb") as handle:
            handle.write(b"x" * 4096)
            handle.flush()
            os.fsync(handle.fileno())
        os.remove(os.path.join(DRIVE, "_f.bin"))
    timed("fsync (FlushFileBuffers)", fsync_test)

    def names_test():
        names = ["ğüşiöç ĞÜŞİÖÇ.txt", "emoji_🙂_🚀.txt", "a" * 180 + ".txt",
                 "boşluk lu  ad.txt", ".gizli", "nokta.çok.parçalı.ad.txt"]
        for name in names:
            path = os.path.join(DRIVE, name)
            with open(path, "w", encoding="utf-8") as handle:
                handle.write(name)
            with open(path, encoding="utf-8") as handle:
                assert handle.read() == name, name
            os.remove(path)
    timed("Türkçe / emoji / 180 karakter / gizli", names_test)

    def empty_test():
        path = os.path.join(DRIVE, "_empty.txt")
        open(path, "wb").close()
        assert os.path.getsize(path) == 0
        os.remove(path)
    timed("sıfır baytlık dosya", empty_test)

    # --- hız ---------------------------------------------------------------
    def throughput(mb, label):
        def run():
            block = os.urandom(1024 * 1024)
            path = os.path.join(DRIVE, f"_bench_{mb}.bin")
            started = time.perf_counter()
            with open(path, "wb") as handle:
                for _ in range(mb):
                    handle.write(block)
            write_seconds = time.perf_counter() - started
            started = time.perf_counter()
            total = 0
            with open(path, "rb") as handle:
                while True:
                    chunk = handle.read(1024 * 1024)
                    if not chunk:
                        break
                    total += len(chunk)
            read_seconds = time.perf_counter() - started
            os.remove(path)
            assert total == mb * 1024 * 1024, total
            log(f"         {label}: yazma {mb / write_seconds:.0f} MB/s, "
                f"okuma {mb / read_seconds:.0f} MB/s")
        timed(f"aktarım hızı {mb} MB", run, 60)

    throughput(64, "64 MB")

    # --- derinlik: oluştur / listele / sil ayrı ayrı ------------------------
    for depth in (20, 40, 60):
        root = os.path.join(DRIVE, f"_depth{depth}")

        def build(root=root, depth=depth):
            path = root
            os.makedirs(path, exist_ok=True)
            for index in range(depth):
                path = os.path.join(path, f"d{index}")
            os.makedirs(path, exist_ok=True)
        timed(f"derinlik {depth}: oluştur", build, 40)

        def walk(root=root):
            count = 0
            for _root, dirs, _files in os.walk(root):
                count += len(dirs)
            assert count >= 1, count
        timed(f"derinlik {depth}: listele", walk, 40)

        def drop(root=root):
            shutil.rmtree(root)
        timed(f"derinlik {depth}: sil", drop, 60)

    # --- çok dosya ---------------------------------------------------------
    def many_files():
        folder = os.path.join(DRIVE, "_many")
        os.makedirs(folder, exist_ok=True)
        started = time.perf_counter()
        for index in range(500):
            with open(os.path.join(folder, f"f{index}.txt"), "w", encoding="utf-8") as handle:
                handle.write(f"dosya {index}")
        created = time.perf_counter() - started
        listed = len(os.listdir(folder))
        assert listed == 500, listed
        shutil.rmtree(folder)
        log(f"         500 dosya: {created:.2f} sn ({500 / created:.0f} dosya/sn)")
    timed("500 küçük dosya", many_files, 90)

    def concurrent():
        folder = os.path.join(DRIVE, "_conc")
        os.makedirs(folder, exist_ok=True)
        errors = []

        def worker(index):
            try:
                with open(os.path.join(folder, f"w{index}.bin"), "wb") as handle:
                    handle.write(os.urandom(512 * 1024))
            except Exception as error:  # noqa: BLE001
                errors.append(f"{index}: {error}")

        threads = [threading.Thread(target=worker, args=(index,)) for index in range(8)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join(60)
        assert not errors, errors
        sizes = [os.path.getsize(os.path.join(folder, f"w{index}.bin")) for index in range(8)]
        shutil.rmtree(folder)
        assert all(size == 512 * 1024 for size in sizes), sizes
    timed("8 eşzamanlı 512 KB yazma", concurrent, 90)

    # --- motor ölürse -------------------------------------------------------
    def kill_and_check():
        subprocess.run(["taskkill", "/f", "/im", "teledrive.exe"], capture_output=True)
        time.sleep(3)
        # WinFsp sürücüsü motora bağlıdır: motor ölünce harf düşer. Asıl önemli
        # olan askıda KALMAMASI — eskiden kilitlenip tüm sistemi donduruyordu.
        try:
            os.listdir(DRIVE)
            state = "sürücü hâlâ yanıt veriyor"
        except Exception:  # noqa: BLE001
            state = "sürücü düştü"
        log(f"         motor öldürüldü: {state}")
        assert "düştü" in state, state
    timed("motor ölünce sürücü düşüyor (askıda kalmıyor)", kill_and_check, 40)

    gateway = start_gateway()
    remaining = call("/drives")
    log(f"         yeniden başlatma sonrası bağlı sürücüler: {remaining}")
    log("=== bitti ===")


if __name__ == "__main__":
    main()
