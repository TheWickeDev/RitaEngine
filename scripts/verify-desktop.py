"""M1-16：分開執行桌面依賴檢查、跨目標編譯檢查、函式庫建置、連結與原生測試。"""

import argparse
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
WIN = "x86_64-pc-windows-msvc"
WOW = "i686-pc-windows-msvc"
ARM_MAC = "aarch64-apple-darwin"
BACKENDS = {
    WIN: "vulkan|dx12",
    WOW: "vulkan|dx12",
    "x86_64-unknown-linux-gnu": "vulkan",
    ARM_MAC: "metal",
    "x86_64-apple-darwin": "metal",
}
PORTABLE = ("rita_platform", "rita_core", "rita_render", "rita_demo")
PACKAGES = (*PORTABLE, "rita_render_wgpu", "rita_player")


def run(*args, capture=False):
    """在專案根目錄執行單一命令。失敗直接終止，需解析時才擷取標準輸出。"""
    print("+", *args, flush=True)
    return subprocess.run(
        args, cwd=ROOT, check=True, encoding="utf-8",
        stdout=subprocess.PIPE if capture else None,
    ).stdout


def check_tree(target, package):
    """檢查目標的正常依賴，防止 UI 或 GPU 實作滲入，並核對 Player 的後端集合。"""
    tree = run("cargo", "tree", "--locked", "--target", target, "-p", package,
               "-e", "normal", "--prefix", "none", "-f", "{p} {f}", capture=True)
    names = {line.split()[0] for line in tree.splitlines() if line.strip()}
    forbidden = {"rita_editor", "rita-m0", "rita-env-check"}
    if package == "rita_player":
        forbidden.update(("rita-cook", "image"))
    if package in PORTABLE:
        forbidden.update(("wgpu", "wgpu-core", "wgpu-hal", "winit", "rita_render_wgpu", "rita_player"))
    bad = (names & forbidden) | {n for n in names if n == "gpui" or n.startswith(("gpui_", "gpui-"))}
    if bad or package not in names:
        raise SystemExit(f"{target} {package}: invalid dependency tree {sorted(bad)}")
    if package == "rita_player":
        rows = [line.split()[2] for line in tree.splitlines()
                if line.startswith("wgpu v") and not line.endswith("(*)")]
        expected = {"std", "parking_lot", "wgsl", *BACKENDS[target].split("|")}
        if len(rows) != 1 or set(rows[0].split(",")) != expected:
            raise SystemExit(f"{target}: unexpected wgpu features {rows}, expected {sorted(expected)}")
        print(f"{target} wgpu {rows[0]}", flush=True)


def main():
    """明確選擇驗收層級。只有本機或 Windows WOW64 可選 test，交叉檢查不宣告可執行。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=BACKENDS)
    parser.add_argument("mode", choices=("check", "lib", "build", "test"))
    args = parser.parse_args()
    target = args.target
    version = run("rustc", "-vV", capture=True)
    print(version, flush=True)
    host = next(line[6:] for line in version.splitlines() if line.startswith("host: "))
    if args.mode == "test" and target != host and (host, target) != (WIN, WOW):
        parser.error(f"cannot run {target} tests on {host}")
    for package in (*PORTABLE, "rita_player"):
        check_tree(target, package)
    flags = ["--locked"]
    if target != host:
        flags += ["--target", target]
    packages = [arg for name in PACKAGES for arg in ("-p", name)]
    if args.mode in ("check", "lib"):
        if target == ARM_MAC and host == WIN:
            flags += ["--features", "rita_core/portable-check"]
        if args.mode == "check":
            run("cargo", "check", *flags, "--all-targets", *packages)
        else:
            run("cargo", "build", *flags, "--lib", *packages)
    else:
        run("cargo", "build", *flags, "-p", "rita_player")
        if args.mode == "test":
            run("cargo", "test", *flags, *packages)
            help_text = run("cargo", "run", *flags, "-p", "rita_player", "--", "--help", capture=True)
            if f"[{BACKENDS[target]}]" not in help_text:
                raise SystemExit(f"unexpected Player CLI: {help_text}")
            print(help_text)
    print(f"PASS {target} {args.mode}", flush=True)


if __name__ == "__main__":
    main()
