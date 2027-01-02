#!/usr/bin/env python3
"""Launch gate for the Android APK — the 16 KB page-size invariants.

The v0.1.18 release APK did not start on phones with a 16 KB page size
(Android 15 QPR+ / Android 16 — every current device). The APK ships
`lib/arm64-v8a/libsb_shell_phone_lib.so` with `extractNativeLibs=false`, so
bionic mmaps the library straight out of the APK and refuses an ELF whose
program headers are only 4 KB aligned:

    dlopen failed: ".../libsb_shell_phone_lib.so" has bad ELF magic:
      program alignment (4096) cannot be smaller than system page size (16384)

The process dies before the first frame. NDK r27d did not default to 16 KB
alignment (NDK r28+ does; the jobs pin NDK r30), but the build keeps passing
`-Wl,-z,max-page-size=16384` plus `-Wl,-z,common-page-size=16384`
(`.cargo/config.toml` — lld pads the GNU_RELRO end to the common page size, not
to the max page size) so the alignment never depends on the toolchain default
again — and a gate has to prove the packaged APK really carries it.

This script is that gate. It reads only the APK bytes and the committed Kotlin
sources: no Android SDK, no NDK, no device, no network — it runs in the dev
container and in CI alike.

    python3 scripts/apk_launch_test.py <apk>
    python3 scripts/apk_launch_test.py --self-test

Checks (one PASS/FAIL line each):

  T1 every `lib/<abi>/*.so` is STORED (`compress_type == 0`) and its data
     offset in the APK is 16 KB aligned — bionic maps the file directly, a
     deflated entry or a misaligned start cannot be mmapped;
  T2 every `PT_LOAD` of a 64-bit `.so` has `p_align >= 0x4000`;
  T3 the `GNU_RELRO` end (`p_vaddr + p_memsz`) is 16 KB aligned (the segment
     boundary is where a 4 KB build leaves a half page);
  T4 JNI bindings: every Kotlin `external fun` under
     `apps/phone/src-tauri/gen/android/app/src/main/java/**/*.kt` has its
     `Java_<package>_<Class>_<method>` symbol exported by the `.so`
     (`UnsatisfiedLinkError` otherwise — the call site is in the activity's
     `onCreate` path);
  T5 when the APK carries `assets/tauri.conf.json`, the `.so` carries the
     embedded frontend (`<!doctype html>` / `index.html` marker) — an APK
     without the bundle starts into a blank webview;
  T6 the APK carries an APK Signing Block (`APK Sig Block 42`);
  T7 the earliest user code is packaged (PLT-25, DSN-09 Error reports): the
     APK's dex carries `Lde/xy8000/statsbiker/SbApplication;` and the binary
     `AndroidManifest.xml`'s `<application android:name>` names that class —
     `.SbApplication` as written in the source manifest, or the qualified
     `de.xy8000.statsbiker.SbApplication` aapt2 resolves it to in the APK
     — the Application subclass whose `onCreate` writes the launch breadcrumb
     and installs the uncaught-exception handler, so a death before the first
     frame leaves a report behind;
  T8 every Tauri plugin the shared shell registers at runtime
     (`.plugin(tauri_plugin_X::init())` in `crates/sb-shell-core/src/lib.rs`)
     has its Android Kotlin class in the dex (`Lapp/tauri/dialog/DialogPlugin;`)
     and the phone app root (`apps/phone/src-tauri/Cargo.toml`) depends on the
     plugin crate directly (enabled by its `shell` feature) — tauri-build's
     `mobile::generate_gradle_files` writes `tauri.settings.gradle` and
     `app/tauri.build.gradle.kts` from the `DEP_<links>_ANDROID_LIBRARY_PATH`
     metadata of the app root's own build script, and Cargo passes none of a
     transitive dependency's metadata: declared only in `sb-shell-core`, the
     plugin's gradle project never reached the APK and the app died before the
     first frame with
     `Caused by: java.lang.ClassNotFoundException: app.tauri.dialog.DialogPlugin`
     in `WryActivity.getAppClass`.
  T9 every Kotlin class and method the Rust probe calls over JNI by name
     (`crates/sb-adapter-android/src/jni_bridge.rs`: `apiLevel`, `openSettings`,
     `applyState`, … — nineteen methods plus the `Probe` and
     `RideRecordingService` classes) is a string in the APK's `classes*.dex`
     (#434): the release build is R8-minified, R8's default rule keeps only
     `native <methods>`, and the v0.1.20 release APK lost every one of those
     names — the click never reached Kotlin while every debug build worked.

Exit code 1 and `BLOCKER` lines on any FAIL.
"""
from __future__ import annotations

import argparse
import re
import struct
import sys
import tempfile
import zipfile
from pathlib import Path
from typing import Any

PAGE_SIZE_16K = 0x4000
APK_SIG_BLOCK_MAGIC = b"APK Sig Block 42"
FRONTEND_MARKERS = (b"<!doctype html>", b"<!DOCTYPE html>", b"index.html")
ELF_MAGIC = b"\x7fELF"
PT_LOAD = 1
PT_GNU_RELRO = 0x6474E552
SHT_DYNSYM = 11
TAURI_CONF_ASSET = "assets/tauri.conf.json"

ROOT = Path(__file__).resolve().parent.parent
KOTLIN_ROOT_REL = "apps/phone/src-tauri/gen/android/app/src/main/java"

CHECK_IDS = ("T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8", "T9")

# T9 (#434): the Kotlin classes and methods the Rust probe calls over JNI by
# name (`call_static_method` in the adapter's JNI bridge). R8's default rule
# keeps only `native <methods>`, so the R8-minified release APK of v0.1.20
# carried none of these names — the whole Android probe was dead on the device
# while every debug build worked. The list is read from the bridge source, so
# a new JNI method is covered the moment it is added.
JNI_BRIDGE_REL = "crates/sb-adapter-android/src/jni_bridge.rs"
JNI_METHOD_CALL_RE = re.compile(
    r"call_static_method\(\s*class,\s*jni_str!\(\"([A-Za-z_][A-Za-z0-9_]*)\"\)"
)
JNI_LOAD_CLASS_RE = re.compile(r"load_class\(\s*env,\s*jni_str!\(\"([A-Za-z0-9_.]+)\"\)")

# T7 (PLT-25): the Application subclass declared in the manifest and packaged
# in the dex. The class descriptor is a dex string-pool entry; its MUTF-8 bytes
# appear verbatim in any dex that holds the class.
APPLICATION_CLASS_NAME = "de.xy8000.statsbiker.SbApplication"
APPLICATION_CLASS_DESCRIPTOR = "Lde/xy8000/statsbiker/SbApplication;"
# The source manifest writes `.SbApplication`; aapt2 resolves the relative
# name in the packaged binary manifest to the fully qualified class name.
APPLICATION_MANIFEST_NAME = ".SbApplication"
APPLICATION_MANIFEST_NAMES = (APPLICATION_MANIFEST_NAME, APPLICATION_CLASS_NAME)

# T8: the Tauri plugins the shared shell registers at runtime each bring an
# Android Kotlin class (`app.tauri.<word>.<Word>Plugin`). The plugin's gradle
# project enters the APK only when the phone app root names the plugin crate
# as a *direct* dependency: tauri-build::mobile::generate_gradle_files reads
# the `DEP_<links>_ANDROID_LIBRARY_PATH` metadata of the build script's own
# dependencies only (Cargo passes no transitive metadata), so a plugin declared
# only in `sb-shell-core` is linked into the Rust shell while its Kotlin class
# is missing from the dex — the app dies before the first frame:
#   Caused by: java.lang.ClassNotFoundException: app.tauri.dialog.DialogPlugin
#       at de.xy8000.statsbiker.WryActivity.getAppClass(...)
PLUGIN_REGISTRATION_RE = re.compile(r"\.plugin\(\s*tauri_plugin_([a-z0-9_]+)::init\(\)")
TAURI_PLUGIN_ANDROID_CLASSES: dict[str, tuple[str, ...]] = {
    "dialog": ("Lapp/tauri/dialog/DialogPlugin;",),
}
SHELL_LIB_REL = "crates/sb-shell-core/src/lib.rs"
PHONE_CARGO_REL = "apps/phone/src-tauri/Cargo.toml"

# `external fun name(...)` — the Kotlin declaration of a JNI entry.
EXTERNAL_FUN_RE = re.compile(r"\bexternal\s+fun\s+([A-Za-z_][A-Za-z0-9_]*)")
PACKAGE_RE = re.compile(r"^\s*package\s+([A-Za-z_][A-Za-z0-9_.]*)", re.M)
# The nearest enclosing `object X` / `class X` / `companion object X` before the
# declaration. An anonymous `object : Foo()` has no name and does not match.
DECL_RE = re.compile(
    r"^[ \t]*(?:(?:public|private|internal|protected|open|abstract|sealed|data|inner|"
    r"enum|annotation|value|inline|expect|actual)\s+)*"
    r"(?:companion\s+)?(?:object|class|interface)\s+([A-Za-z_][A-Za-z0-9_]*)",
    re.M,
)


class ApkError(Exception):
    """The APK (or one of its libraries) cannot be read as what it claims to be."""


# --------------------------------------------------------------------------- zip


def _local_data_offset(apk: bytes, info: zipfile.ZipInfo) -> int:
    """Offset of an entry's payload: local file header + name + extra."""
    off = info.header_offset
    if off < 0 or apk[off : off + 4] != b"PK\x03\x04":
        raise ApkError(f"{info.filename}: no local file header at {off:#x}")
    fn_len, extra_len = struct.unpack("<HH", apk[off + 26 : off + 30])
    return off + 30 + fn_len + extra_len


# --------------------------------------------------------------------------- ELF


class Elf:
    """The little bits of a (64-bit little-endian) ELF this gate needs."""

    def __init__(self, name: str, data: bytes) -> None:
        self.name = name
        self.data = data
        if len(data) < 64 or data[:4] != ELF_MAGIC:
            raise ApkError(f"{name}: not an ELF file")
        if data[4] not in (1, 2):
            raise ApkError(f"{name}: unknown ELF class {data[4]}")
        self.bits = 64 if data[4] == 2 else 32
        self.little = data[5] == 1
        self.phdrs: list[dict[str, int]] = []
        self.sections: list[dict[str, int]] = []
        if self.bits == 64:
            self._parse64()

    def _parse64(self) -> None:
        endian = "<" if self.little else ">"
        data = self.data
        (e_phoff, e_shoff) = struct.unpack(endian + "QQ", data[32:48])
        (e_phentsize, e_phnum, e_shentsize, e_shnum, _e_shstrndx) = struct.unpack(
            endian + "HHHHH", data[54:64]
        )
        for index in range(e_phnum):
            off = e_phoff + index * e_phentsize
            if off + 56 > len(data):
                raise ApkError(f"{self.name}: program header {index} is truncated")
            (
                p_type,
                p_flags,
                p_offset,
                p_vaddr,
                p_paddr,
                p_filesz,
                p_memsz,
                p_align,
            ) = struct.unpack(endian + "IIQQQQQQ", data[off : off + 56])
            self.phdrs.append(
                {
                    "type": p_type,
                    "flags": p_flags,
                    "offset": p_offset,
                    "vaddr": p_vaddr,
                    "paddr": p_paddr,
                    "filesz": p_filesz,
                    "memsz": p_memsz,
                    "align": p_align,
                }
            )
        for index in range(e_shnum):
            off = e_shoff + index * e_shentsize
            if off + 64 > len(data):
                raise ApkError(f"{self.name}: section header {index} is truncated")
            (
                sh_name,
                sh_type,
                _sh_flags,
                _sh_addr,
                sh_offset,
                sh_size,
                sh_link,
                _sh_info,
                _sh_addralign,
                sh_entsize,
            ) = struct.unpack(endian + "IIQQQQIIQQ", data[off : off + 64])
            self.sections.append(
                {
                    "name": sh_name,
                    "type": sh_type,
                    "offset": sh_offset,
                    "size": sh_size,
                    "link": sh_link,
                    "entsize": sh_entsize,
                }
            )

    def loads(self) -> list[dict[str, int]]:
        return [ph for ph in self.phdrs if ph["type"] == PT_LOAD]

    def relro(self) -> list[dict[str, int]]:
        return [ph for ph in self.phdrs if ph["type"] == PT_GNU_RELRO]

    def exported_symbols(self) -> set[str]:
        """Names of the defined GLOBAL/WEAK symbols in `.dynsym`."""
        names: set[str] = set()
        endian = "<" if self.little else ">"
        for section in self.sections:
            if section["type"] != SHT_DYNSYM:
                continue
            link = section["link"]
            if link < 0 or link >= len(self.sections):
                continue
            strtab = self.sections[link]
            table = self.data[section["offset"] : section["offset"] + section["size"]]
            entsize = section["entsize"] or 24
            for pos in range(0, len(table) - 23, entsize):
                st_name, st_info, _st_other, st_shndx, _value, _size = struct.unpack(
                    endian + "IBBHQQ", table[pos : pos + 24]
                )
                if st_name == 0 or st_shndx == 0:
                    continue
                if (st_info >> 4) not in (1, 2):  # GLOBAL, WEAK only
                    continue
                start = strtab["offset"] + st_name
                stop = self.data.find(b"\0", start)
                if stop == -1:
                    continue
                names.add(self.data[start:stop].decode("utf-8", "replace"))
        return names

    def has_frontend(self) -> bytes | None:
        for marker in FRONTEND_MARKERS:
            if marker in self.data:
                return marker
        return None


# --------------------------------------------------------------------------- JNI


def _jni_escape(part: str) -> str:
    """JNI name mangling of one identifier: `_` → `_1`."""
    return part.replace("_", "_1")


def kotlin_jni_symbols(sources: dict[str, str]) -> tuple[list[tuple[str, str]], list[str]]:
    """Every Kotlin `external fun` → (symbol, location) plus parse problems."""
    symbols: list[tuple[str, str]] = []
    problems: list[str] = []
    for path in sorted(sources):
        text = sources[path]
        package_match = PACKAGE_RE.search(text)
        if package_match is None:
            if EXTERNAL_FUN_RE.search(text):
                problems.append(f"{path}: no `package` declaration — the JNI name is unknown")
            continue
        package = package_match.group(1)
        declarations = [(m.start(), m.group(1)) for m in DECL_RE.finditer(text)]
        for fun in EXTERNAL_FUN_RE.finditer(text):
            enclosing = [name for pos, name in declarations if pos < fun.start()]
            if not enclosing:
                problems.append(
                    f"{path}: `external fun {fun.group(1)}` has no enclosing class/object"
                )
                continue
            klass = enclosing[-1]
            symbol = "Java_" + "_".join(
                _jni_escape(part)
                for part in [*package.split("."), klass, fun.group(1)]
            )
            symbols.append((symbol, f"{path.rsplit('/', 1)[-1]}:{klass}.{fun.group(1)}"))
    return symbols, problems


def repo_kotlin_sources(root: Path = ROOT) -> dict[str, str]:
    base = root / KOTLIN_ROOT_REL
    sources: dict[str, str] = {}
    if not base.is_dir():
        return sources
    for path in sorted(base.rglob("*.kt")):
        rel = path.relative_to(root).as_posix()
        sources[rel] = path.read_text(encoding="utf-8", errors="replace")
    return sources


# --------------------------------------------------------------------------- AXML/DEX (T7)


def _axml_string_pool(data: bytes, start: int) -> list[str]:
    """Decode one `ResStringPool` chunk (UTF-8 or UTF-16) of a binary AXML."""
    if start + 28 > len(data):
        raise ApkError("string pool chunk is truncated")
    chunk_type, header_size, _size, string_count, _style_count, flags, strings_start, _styles = (
        struct.unpack_from("<HHIIIIII", data, start)
    )
    if chunk_type != 0x0001:
        raise ApkError("expected a string pool chunk (0x0001)")
    base = start + strings_start
    utf8 = (flags & 0x100) != 0
    out: list[str] = []
    for index in range(string_count):
        offset = struct.unpack_from("<I", data, start + header_size + 4 * index)[0]
        pos = base + offset
        if utf8:
            value = data[pos]
            pos += 1
            if value & 0x80:
                value = ((value & 0x7F) << 8) | data[pos]
                pos += 1
            byte_len = data[pos]
            pos += 1
            if byte_len & 0x80:
                byte_len = ((byte_len & 0x7F) << 8) | data[pos]
                pos += 1
            out.append(data[pos : pos + byte_len].decode("utf-8", "replace"))
        else:
            length = struct.unpack_from("<H", data, pos)[0]
            pos += 2
            if length & 0x8000:
                low = struct.unpack_from("<H", data, pos)[0]
                pos += 2
                length = ((length & 0x7FFF) << 16) | low
            out.append(data[pos : pos + 2 * length].decode("utf-16-le", "replace"))
    return out


def axml_application_name(manifest: bytes) -> str | None:
    """The `android:name` of the `<application>` element of a binary AXML.

    A minimal decoder: the string pool and the start-element attribute list of
    the first `<application>` element. `None` when the element carries no
    `name` attribute (or the file is not binary AXML — `ApkError`).
    """
    if len(manifest) < 8:
        raise ApkError("AndroidManifest.xml is too short")
    chunk_type, header_size, chunk_size = struct.unpack_from("<HHI", manifest, 0)
    if chunk_type != 0x0003:
        raise ApkError("AndroidManifest.xml is not a binary AXML document (0x0003)")
    end = min(chunk_size if chunk_size > 0 else len(manifest), len(manifest))
    strings: list[str] = []
    pos = header_size
    while pos + 8 <= end:
        ctype, hdr, size = struct.unpack_from("<HHI", manifest, pos)
        if size < 8 or pos + size > len(manifest):
            raise ApkError("truncated AXML chunk")
        if ctype == 0x0001:
            strings = _axml_string_pool(manifest, pos)
        elif ctype == 0x0102:
            # ResXMLTree_node (lineNumber, comment) + ResXMLTree_attrExt:
            # ns(4), name(4), attributeStart(2), attributeSize(2), attributeCount(2) …
            name_idx = struct.unpack_from("<i", manifest, pos + hdr + 4)[0]
            element = strings[name_idx] if 0 <= name_idx < len(strings) else ""
            if element == "application":
                attr_start, attr_size, attr_count = struct.unpack_from(
                    "<HHH", manifest, pos + hdr + 8
                )
                attrs_base = pos + hdr + attr_start
                for index in range(attr_count):
                    attr = attrs_base + index * attr_size
                    _ns, a_name, a_raw = struct.unpack_from("<iii", manifest, attr)
                    attr_name = strings[a_name] if 0 <= a_name < len(strings) else ""
                    if attr_name != "name":
                        continue
                    if 0 <= a_raw < len(strings):
                        return strings[a_raw]
                    data_type = manifest[attr + 15]
                    data_value = struct.unpack_from("<i", manifest, attr + 16)[0]
                    if data_type == 0x03 and 0 <= data_value < len(strings):
                        return strings[data_value]
                    return None
        pos += size
    return None


def dex_declares_application(archive: zipfile.ZipFile) -> tuple[bool, list[str]]:
    """Whether any root `classes*.dex` carries the Application class descriptor.

    The descriptor is a dex string-pool entry, so its MUTF-8 bytes occur
    verbatim in the dex; no dex parser is needed for the presence check.
    """
    names = sorted(
        name for name in archive.namelist() if name.endswith(".dex") and "/" not in name
    )
    needle = APPLICATION_CLASS_DESCRIPTOR.encode("utf-8")
    found = any(needle in archive.read(name) for name in names)
    return found, names


def registered_tauri_plugins(shell_source: str) -> list[str]:
    """The `tauri_plugin_<word>` crates the shared shell registers at runtime."""
    seen: list[str] = []
    for word in PLUGIN_REGISTRATION_RE.findall(shell_source):
        if word not in seen:
            seen.append(word)
    return seen


def dex_carries(archive: zipfile.ZipFile, descriptor: str) -> bool:
    """Whether any root `classes*.dex` carries a class descriptor string."""
    needle = descriptor.encode("utf-8")
    names = [
        name for name in archive.namelist() if name.endswith(".dex") and "/" not in name
    ]
    return any(needle in archive.read(name) for name in names)


def dex_string_present(archive: zipfile.ZipFile, value: str) -> bool:
    """Whether any root `classes*.dex` holds `value` as its own string-pool entry.

    A dex string_data_item is the uleb128 UTF-16 length, the MUTF-8 bytes and a
    terminating NUL byte, so the length prefix keeps a substring of another
    string from counting (`openSettings` inside `openSettingsDialog`). All JNI
    names here are ASCII and shorter than 128 characters, so the length is one
    byte.
    """
    encoded = value.encode("utf-8")
    if len(encoded) >= 0x80:
        raise ValueError(f"dex string too long for the one-byte length fixture: {value!r}")
    needle = bytes([len(encoded)]) + encoded + b"\x00"
    names = [
        name for name in archive.namelist() if name.endswith(".dex") and "/" not in name
    ]
    return any(needle in archive.read(name) for name in names)


def jni_looked_up_methods(bridge_source: str) -> list[str]:
    """Every static method name the Rust JNI bridge calls by string (#434)."""
    seen: list[str] = []
    for name in JNI_METHOD_CALL_RE.findall(bridge_source):
        if name not in seen:
            seen.append(name)
    return seen


def jni_looked_up_classes(bridge_source: str) -> list[str]:
    """The class descriptors the Rust JNI bridge loads by name (#434)."""
    seen: list[str] = []
    for dotted in JNI_LOAD_CLASS_RE.findall(bridge_source):
        descriptor = "L" + dotted.replace(".", "/") + ";"
        if descriptor not in seen:
            seen.append(descriptor)
    return seen


def repo_jni_bridge_source(root: Path = ROOT) -> str:
    """The adapter's JNI bridge source: the JNI names the Rust side looks up."""
    return (root / JNI_BRIDGE_REL).read_text(encoding="utf-8")


def repo_shell_plugin_source(root: Path = ROOT) -> str:
    """The shared shell builder source that names the registered Tauri plugins."""
    with (root / SHELL_LIB_REL).open(encoding="utf-8") as handle:
        return handle.read()


def repo_phone_cargo(root: Path = ROOT) -> str:
    """The phone app root's Cargo manifest (the direct plugin dependency, T8)."""
    return (root / PHONE_CARGO_REL).read_text(encoding="utf-8")


# --------------------------------------------------------------------------- checks


def evaluate(
    apk_path: Path,
    kotlin_sources: dict[str, str],
    *,
    shell_source: str | None = None,
    phone_cargo: str | None = None,
    bridge_source: str | None = None,
) -> list[dict[str, Any]]:
    """Run T1..T9 against one APK. Returns one result dict per (check, target)."""
    apk = apk_path.read_bytes()
    results: list[dict[str, Any]] = []

    def emit(tid: str, ok: bool, line: str, blockers: list[str] | None = None) -> None:
        results.append(
            {"id": tid, "ok": ok, "line": line, "blockers": blockers or []}
        )

    try:
        with zipfile.ZipFile(apk_path) as archive:
            infos = archive.infolist()
            libraries = [
                info
                for info in infos
                if info.filename.startswith("lib/") and info.filename.endswith(".so")
            ]
            has_tauri_conf = any(info.filename == TAURI_CONF_ASSET for info in infos)
            elf_sources = [(info.filename, archive.read(info.filename)) for info in libraries]
    except zipfile.BadZipFile as exc:
        emit("T1", False, f"{apk_path.name}: not a ZIP/APK file ({exc})", [str(exc)])
        return results
    except ApkError as exc:
        emit("T1", False, f"{apk_path.name}: unreadable APK ({exc})", [str(exc)])
        return results

    if not libraries:
        emit(
            "T1",
            False,
            f"{apk_path.name}: no lib/<abi>/*.so in the APK",
            ["the APK carries no native library — the phone shell needs lib/<abi>/libsb_shell_phone_lib.so"],
        )
        return results

    # T1: stored + 16 KB aligned data offset.
    for info in libraries:
        try:
            offset = _local_data_offset(apk, info)
        except ApkError as exc:
            emit("T1", False, f"{info.filename}: {exc}", [str(exc)])
            continue
        stored = info.compress_type == zipfile.ZIP_STORED
        aligned = offset % PAGE_SIZE_16K == 0
        ok = stored and aligned
        blockers: list[str] = []
        if not stored:
            blockers.append(
                f"{info.filename} is deflated (compress_type={info.compress_type}) — "
                "bionic mmaps the .so out of the APK (extractNativeLibs=false); it must be STORED"
            )
        if not aligned:
            blockers.append(
                f"{info.filename} data offset {offset:#x} %16K={offset % PAGE_SIZE_16K} — "
                "must be 16 KB (0x4000) aligned"
            )
        emit(
            "T1",
            ok,
            f"{info.filename}: compress_type={info.compress_type} "
            f"data offset {offset:#x} %16K={offset % PAGE_SIZE_16K}",
            blockers,
        )

    # T2/T3/T5: the ELF program headers and the embedded frontend.
    for name, data in elf_sources:
        try:
            elf = Elf(name, data)
        except ApkError as exc:
            emit("T2", False, f"{name}: {exc}", [str(exc)])
            continue
        if elf.bits != 64:
            emit("T2", True, f"{name}: {elf.bits}-bit ELF — the 16 KB page-size rule is 64-bit only")
            emit("T3", True, f"{name}: {elf.bits}-bit ELF — the 16 KB page-size rule is 64-bit only")
        else:
            loads = elf.loads()
            aligns = [ph["align"] for ph in loads]
            if not loads:
                emit(
                    "T2",
                    False,
                    f"{name}: no PT_LOAD segment",
                    [f"{name} has no PT_LOAD program header — not a loadable library"],
                )
            else:
                smallest = min(aligns)
                ok = smallest >= PAGE_SIZE_16K
                shown = ", ".join(f"{a:#x}" for a in aligns)
                blockers = []
                if not ok:
                    blockers.append(
                        f"{name}: PT_LOAD p_align={smallest:#x} < {PAGE_SIZE_16K:#x} — bionic refuses "
                        "a 4 KB-aligned library on a 16 KB page-size device "
                        "(missing `-Wl,-z,max-page-size=16384`)"
                    )
                emit(
                    "T2",
                    ok,
                    f"{name}: {len(loads)} PT_LOAD segment(s), p_align=[{shown}], "
                    f"min p_align={smallest:#x} ({'>=' if ok else '<'} {PAGE_SIZE_16K:#x})",
                    blockers,
                )
            relros = elf.relro()
            if not relros:
                emit("T3", True, f"{name}: no GNU_RELRO segment — nothing to align")
            for ph in relros:
                end = ph["vaddr"] + ph["memsz"]
                mod = end % PAGE_SIZE_16K
                ok = mod == 0
                blockers = []
                if not ok:
                    blockers.append(
                        f"{name}: GNU_RELRO ends at {end:#x} %16K={mod} — must be 16 KB aligned "
                        "(lld pads RELRO to `-Wl,-z,common-page-size=`; a 4 KB common "
                        "page leaves a half page at the RELRO boundary)"
                    )
                emit(
                    "T3",
                    ok,
                    f"{name}: GNU_RELRO end {end:#x} %16K={mod}",
                    blockers,
                )

        if not has_tauri_conf:
            emit(
                "T5",
                True,
                f"{name}: no {TAURI_CONF_ASSET} in the APK — the embedded-frontend check does not apply",
            )
        else:
            marker = elf.has_frontend()
            detail = (
                f"{name}: embedded frontend marker {marker.decode()!r} present"
                if marker is not None
                else f"{name}: no embedded frontend marker"
            )
            emit(
                "T5",
                marker is not None,
                detail,
                []
                if marker is not None
                else [
                    f"{name}: the APK carries {TAURI_CONF_ASSET} but the library holds no "
                    "`<!doctype html>` / `index.html` — the frontend is not embedded, "
                    "the webview would start blank"
                ],
            )

    # T4: every Kotlin external fun has its JNI symbol exported.
    exports: set[str] = set()
    export_error: str | None = None
    for name, data in elf_sources:
        try:
            exports |= Elf(name, data).exported_symbols()
        except ApkError as exc:
            export_error = str(exc)
    expected, problems = kotlin_jni_symbols(kotlin_sources)
    if export_error is not None:
        emit("T4", False, f"cannot read the exported symbols: {export_error}", [export_error])
    elif problems:
        emit(
            "T4",
            False,
            f"{len(problems)} Kotlin external fun(s) could not be resolved to a JNI name",
            problems,
        )
    elif not expected:
        emit(
            "T4",
            False,
            "no Kotlin `external fun` found in the app sources",
            [
                f"no `external fun` under {KOTLIN_ROOT_REL} — the JNI scan would be vacuous; "
                "the phone's Kotlin bridge (Ble/Secrets/Probe/Radio) must be there"
            ],
        )
    else:
        missing = [(symbol, where) for symbol, where in expected if symbol not in exports]
        ok = not missing
        names = ", ".join(symbol for symbol, _ in expected)
        emit(
            "T4",
            ok,
            f"{len(expected)} Kotlin external fun(s) exported: {names}",
            [
                f"{name} is called from {where} but the .so exports no `{name}` — "
                "the call raises UnsatisfiedLinkError at startup"
                for name, where in missing
            ],
        )

    # T6: the APK Signing Block.
    offset = apk.find(APK_SIG_BLOCK_MAGIC)
    emit(
        "T6",
        offset != -1,
        f"APK Signing Block {'found at ' + hex(offset) if offset != -1 else 'missing'} "
        f"(`{APK_SIG_BLOCK_MAGIC.decode()}`)",
        [] if offset != -1 else [
            "no APK Signing Block (`APK Sig Block 42`) — the APK is unsigned; "
            "Android refuses to install a release APK without a signature"
        ],
    )

    # T7: the earliest user code is packaged — the Application subclass in the
    # dex and declared as `android:name` in the binary manifest (PLT-25).
    try:
        with zipfile.ZipFile(apk_path) as archive:
            dex_found, dex_names = dex_declares_application(archive)
            emit(
                "T7",
                dex_found,
                f"dex [{', '.join(dex_names) or 'none'}] "
                f"{'carries' if dex_found else 'does not carry'} `{APPLICATION_CLASS_DESCRIPTOR}`",
                [] if dex_found else [
                    f"no classes*.dex carries `{APPLICATION_CLASS_DESCRIPTOR}` — the Application "
                    "subclass (launch breadcrumb + uncaught-exception handler) is not packaged"
                ],
            )
            try:
                manifest_bytes = archive.read("AndroidManifest.xml")
            except KeyError:
                manifest_bytes = b""
            if not manifest_bytes:
                emit(
                    "T7",
                    False,
                    "AndroidManifest.xml is missing from the APK",
                    ["AndroidManifest.xml is missing — <application android:name> cannot be checked"],
                )
            else:
                try:
                    declared = axml_application_name(manifest_bytes)
                    problem = ""
                except ApkError as exc:
                    declared = None
                    problem = str(exc)
                manifest_ok = declared in APPLICATION_MANIFEST_NAMES
                emit(
                    "T7",
                    manifest_ok,
                    f"AndroidManifest.xml <application android:name> = "
                    f"{declared!r} (expected {APPLICATION_MANIFEST_NAME!r} or "
                    f"{APPLICATION_CLASS_NAME!r})",
                    [] if manifest_ok else [
                        problem
                        or (
                            f"<application android:name> is {declared!r}, expected "
                            f"{APPLICATION_MANIFEST_NAME!r} or {APPLICATION_CLASS_NAME!r} — "
                            "without it the Application subclass never runs and a launch "
                            "death leaves no breadcrumb"
                        )
                    ],
                )
    except zipfile.BadZipFile as exc:
        emit("T7", False, f"{apk_path.name}: unreadable APK ({exc})", [str(exc)])

    # T8: every Tauri plugin the shared shell registers has its Android Kotlin
    # class in the dex, and the phone app root depends on the plugin crate
    # directly so tauri-build's generated gradle project includes it.
    if shell_source is None:
        shell_source = repo_shell_plugin_source()
    if phone_cargo is None:
        phone_cargo = repo_phone_cargo()
    plugins = registered_tauri_plugins(shell_source)
    try:
        with zipfile.ZipFile(apk_path) as archive:
            if not plugins:
                emit(
                    "T8",
                    False,
                    f"{SHELL_LIB_REL}: no `.plugin(tauri_plugin_*::init())` registration found",
                    [
                        "the shared shell builder registers no Tauri plugin — the T8 scan "
                        "would be vacuous; the dialog plugin's registration is what needs the "
                        "Android class in the APK"
                    ],
                )
            for word in plugins:
                crate = f"tauri-plugin-{word}"
                descriptors = TAURI_PLUGIN_ANDROID_CLASSES.get(word)
                if descriptors is None:
                    emit(
                        "T8",
                        False,
                        f"tauri_plugin_{word}: no Android class descriptor is known",
                        [
                            f"`tauri_plugin_{word}::init()` is registered in {SHELL_LIB_REL} but "
                            f"TAURI_PLUGIN_ANDROID_CLASSES names no dex descriptor for it — add "
                            f"the plugin's `app.tauri.<word>.*Plugin` descriptor so T8 can check "
                            f"that its Android class is packaged"
                        ],
                    )
                    continue
                for descriptor in descriptors:
                    found = dex_carries(archive, descriptor)
                    emit(
                        "T8",
                        found,
                        f"dex {'carries' if found else 'does not carry'} `{descriptor}` "
                        f"(plugin tauri_plugin_{word})",
                        []
                        if found
                        else [
                            f"no classes*.dex carries `{descriptor}` — the shared shell "
                            f"registers tauri_plugin_{word}::init() at runtime but its Android "
                            f"Kotlin class is not in the APK; WryActivity.getAppClass dies with "
                            f"ClassNotFoundException before the first frame"
                        ],
                    )
                declared = (
                    re.search(rf"^\s*{re.escape(crate)}\s*=", phone_cargo, re.M) is not None
                )
                shell_feature = re.search(r"^shell\s*=\s*\[([^\]]*)\]", phone_cargo, re.M)
                enabled = shell_feature is not None and f"dep:{crate}" in shell_feature.group(1)
                ok = declared and enabled
                emit(
                    "T8",
                    ok,
                    f"{PHONE_CARGO_REL} {'declares' if ok else 'does not declare'} `{crate}` "
                    f"as a direct dependency under `shell`"
                    + (
                        ""
                        if ok
                        else f" (dependency line: {'yes' if declared else 'no'}, "
                        f"`shell` feature: {'yes' if enabled else 'no'})"
                    ),
                    []
                    if ok
                    else [
                        f"{PHONE_CARGO_REL} must name `{crate}` directly (optional, enabled "
                        f"by the `shell` feature): tauri-build::mobile::generate_gradle_files "
                        f"reads the DEP_<links>_ANDROID_LIBRARY_PATH metadata of the app root's "
                        f"own dependencies only, so the plugin's gradle project (`:{crate}`) "
                        f"is missing from the APK otherwise"
                    ],
                )
    except zipfile.BadZipFile as exc:
        emit("T8", False, f"{apk_path.name}: unreadable APK ({exc})", [str(exc)])

    # T9 (#434): every Kotlin class and method the Rust probe calls over JNI by
    # name is a dex string — R8's default rule keeps only `native <methods>`, so
    # the R8-minified release APK of v0.1.20 carried none of them and the whole
    # Android probe was dead on the device while every debug build worked.
    if bridge_source is None:
        bridge_source = repo_jni_bridge_source()
    methods = jni_looked_up_methods(bridge_source)
    classes = jni_looked_up_classes(bridge_source)
    try:
        with zipfile.ZipFile(apk_path) as archive:
            if not methods or not classes:
                emit(
                    "T9",
                    False,
                    f"{JNI_BRIDGE_REL}: no JNI method/class lookup found",
                    [
                        f"{JNI_BRIDGE_REL} names no `call_static_method(class, "
                        "jni_str!(\"…\"))` / `load_class(env, jni_str!(\"…\"))` — "
                        "the T9 scan would be vacuous; the probe, recording and "
                        "screen-awake bridges look their Kotlin names up there"
                    ],
                )
            if methods:
                missing_methods = [
                    name for name in methods if not dex_string_present(archive, name)
                ]
                emit(
                    "T9",
                    not missing_methods,
                    f"{len(methods) - len(missing_methods)}/{len(methods)} JNI method "
                    f"name(s) in the dex: {', '.join(methods)}",
                    [
                        f"the APK's classes*.dex carries no `{name}` — R8 renamed the "
                        f"Kotlin method `{name}` that `{JNI_BRIDGE_REL}` calls over JNI; "
                        "keep the class in `gen/android/app/proguard-rules.pro` (#434)"
                        for name in missing_methods
                    ],
                )
            for descriptor in classes:
                found = dex_string_present(archive, descriptor)
                emit(
                    "T9",
                    found,
                    f"dex {'carries' if found else 'does not carry'} `{descriptor}`",
                    []
                    if found
                    else [
                        f"the APK's classes*.dex carries no `{descriptor}` — the Kotlin "
                        "class the Rust probe loads over JNI was renamed or removed by "
                        "R8; keep it in `gen/android/app/proguard-rules.pro` (#434)"
                    ],
                )
    except zipfile.BadZipFile as exc:
        emit("T9", False, f"{apk_path.name}: unreadable APK ({exc})", [str(exc)])

    order = {tid: index for index, tid in enumerate(CHECK_IDS)}
    results.sort(key=lambda item: order.get(item["id"], 99))
    return results


def report(apk_path: Path, results: list[dict[str, Any]]) -> int:
    failed = [item for item in results if not item["ok"]]
    for item in results:
        status = "PASS" if item["ok"] else "FAIL"
        print(f"{status} {item['id']} {item['line']}")
        for blocker in item["blockers"]:
            print(f"BLOCKER {item['id']} {blocker}")
    if failed:
        ids = ", ".join(sorted({item["id"] for item in failed}))
        print(f"RESULT: {apk_path} — {len(failed)} check(s) FAILED ({ids})")
        return 1
    print(f"RESULT: {apk_path} — ALL CHECKS PASS")
    return 0


# --------------------------------------------------------------------------- self-test


def build_elf64(
    *,
    p_align: int = 0x4000,
    relro_end_mod: int = 0,
    symbols: tuple[str, ...] = (),
    frontend: bytes | None = b"<!doctype html><html><body>fixture</body></html>",
    two_loads: bool = True,
) -> bytes:
    """A minimal 64-bit little-endian shared object with real program and
    section headers (`PT_LOAD`, `PT_GNU_RELRO`, `.dynsym`/`.dynstr`)."""
    phnum = 3 if two_loads else 2  # (PT_LOAD, (PT_LOAD), PT_GNU_RELRO)
    phoff = 64
    align8 = lambda n: (n + 7) & ~7
    payload_offset = align8(phoff + phnum * 56)

    # .dynstr / .dynsym
    dynstr = bytearray(b"\0")
    entries = bytearray(struct.pack("<IBBHQQ", 0, 0, 0, 0, 0, 0))
    for name in symbols:
        name_off = len(dynstr)
        dynstr += name.encode() + b"\0"
        entries += struct.pack(
            "<IBBHQQ", name_off, (1 << 4) | 2, 0, 1, 0, 4
        )  # GLOBAL FUNC, defined
    dynstr_bytes = bytes(dynstr)
    dynsym_bytes = bytes(entries)

    shstrtab = b"\0.text\0.dynstr\0.dynsym\0.shstrtab\0"
    section_names = {
        ".text": 1,
        ".dynstr": 7,
        ".dynsym": 15,
        ".shstrtab": 23,
    }

    body = bytearray(b"\0" * (payload_offset - 64 - phnum * 56))
    header_end = payload_offset
    if frontend is not None:
        body += frontend
    body += b"\0" * (align8(len(body)) - len(body))
    dynstr_off = header_end + len(body)
    body += dynstr_bytes
    body += b"\0" * (align8(len(body)) - len(body))
    dynsym_off = header_end + len(body)
    body += dynsym_bytes
    shstrtab_off = header_end + len(body)
    body += shstrtab
    body += b"\0" * (align8(len(body)) - len(body))
    shoff = header_end + len(body)

    total = shoff + 5 * 64  # null + .text + .dynstr + .dynsym + .shstrtab
    text_off = payload_offset
    text_size = max(1, (dynstr_off - 8) - payload_offset)

    # Section headers: null, .text (1), .dynstr (3), .dynsym (11), .shstrtab (3)
    sections = bytearray(64)  # SHT_NULL
    sections += struct.pack(
        "<IIQQQQIIQQ", section_names[".text"], 1, 0, 0, text_off, text_size, 0, 0, 16, 0
    )
    sections += struct.pack(
        "<IIQQQQIIQQ", section_names[".dynstr"], 3, 0, 0, dynstr_off, len(dynstr_bytes), 0, 0, 1, 0
    )
    sections += struct.pack(
        "<IIQQQQIIQQ",
        section_names[".dynsym"],
        SHT_DYNSYM,
        0,
        0,
        dynsym_off,
        len(dynsym_bytes),
        2,  # sh_link → section index 2 (.dynstr)
        0,
        8,
        24,
    )
    sections += struct.pack(
        "<IIQQQQIIQQ",
        section_names[".shstrtab"],
        3,
        0,
        0,
        shstrtab_off,
        len(shstrtab),
        0,
        0,
        1,
        0,
    )

    # Program headers. The RELRO end is `relro_vaddr + relro_memsz`; choose it
    # so that its remainder modulo 16 KB is exactly `relro_end_mod`.
    last_page = ((total + PAGE_SIZE_16K - 1) // PAGE_SIZE_16K) * PAGE_SIZE_16K
    relro_end = last_page + relro_end_mod
    relro_memsz = 0x1000
    relro_vaddr = relro_end - relro_memsz
    if relro_vaddr < 0:
        relro_vaddr = 0
        relro_memsz = relro_end

    phdrs = bytearray()
    # PT_LOAD (RX)
    phdrs += struct.pack(
        "<IIQQQQQQ", PT_LOAD, 0x5, 0, 0, 0, total, total, p_align
    )
    if two_loads:
        phdrs += struct.pack(
            "<IIQQQQQQ", PT_LOAD, 0x6, 0, 0, 0, total, total + 0x1000, p_align
        )
    phdrs += struct.pack(
        "<IIQQQQQQ", PT_GNU_RELRO, 0x4, 0, relro_vaddr, relro_vaddr, relro_memsz,
        relro_memsz, 1,
    )

    ehdr = bytearray(64)
    ehdr[0:4] = ELF_MAGIC
    ehdr[4] = 2  # ELFCLASS64
    ehdr[5] = 1  # little endian
    ehdr[6] = 1  # EV_CURRENT
    struct.pack_into("<HHI", ehdr, 16, 3, 183, 1)  # ET_DYN, EM_AARCH64, EV_CURRENT
    struct.pack_into("<QQI", ehdr, 24, 0, phoff, shoff)
    struct.pack_into("<HHHHHH", ehdr, 52, 64, 56, phnum, 64, 5, 4)

    out = bytearray()
    out += ehdr
    out += phdrs
    out += body
    out += sections
    return bytes(out)


def build_axml(application_name: str | None) -> bytes:
    """A minimal binary AndroidManifest.xml (AXML) for the T7 self-test.

    One UTF-16 string pool, a `<manifest>` element and an `<application>`
    element carrying `android:name` when `application_name` is given. The
    chunk layout is the one `axml_application_name` reads.
    """
    strings = [
        "",
        "android",
        "http://schemas.android.com/apk/res/android",
        "manifest",
        "application",
        "name",
    ]
    if application_name is not None:
        strings.append(application_name)

    def index_of(value: str) -> int:
        return strings.index(value)

    offsets: list[int] = []
    blob = bytearray()
    for text in strings:
        offsets.append(len(blob))
        encoded = text.encode("utf-16-le")
        blob += struct.pack("<H", len(text)) + encoded + b"\x00\x00"
        while len(blob) % 4:
            blob += b"\x00"
    pool_header = 28
    strings_start = pool_header + 4 * len(strings)
    pool_size = strings_start + len(blob)
    pool = struct.pack(
        "<HHIIIIII",
        0x0001,
        pool_header,
        pool_size,
        len(strings),
        0,
        0,
        strings_start,
        0,
    )
    pool += b"".join(struct.pack("<I", offset) for offset in offsets)
    pool += bytes(blob)

    def start_element(
        element_name: str, attributes: list[tuple[int, str, str]]
    ) -> bytes:
        attr_start = 20
        attr_size = 20
        size = 16 + attr_start + len(attributes) * attr_size
        chunk = struct.pack("<HHIII", 0x0102, 16, size, 1, 0xFFFFFFFF)
        chunk += struct.pack(
            "<iiHHHHHH",
            -1,
            index_of(element_name),
            attr_start,
            attr_size,
            len(attributes),
            0,
            0,
            0,
        )
        for ns_index, attr_name, value in attributes:
            chunk += struct.pack("<iii", ns_index, index_of(attr_name), index_of(value))
            chunk += struct.pack("<HBBI", 8, 0, 0x03, index_of(value))
        return chunk

    def end_element(element_name: str) -> bytes:
        return struct.pack(
            "<HHIIiii", 0x0103, 16, 24, 1, -1, -1, index_of(element_name)
        )

    body = bytearray(pool)
    body += start_element("manifest", [])
    if application_name is None:
        body += start_element("application", [])
    else:
        body += start_element(
            "application",
            [(index_of("http://schemas.android.com/apk/res/android"), "name", application_name)],
        )
    body += end_element("application")
    body += end_element("manifest")
    return struct.pack("<HHI", 0x0003, 8, 8 + len(body)) + bytes(body)


# T9: the JNI names the Rust probe looks up (`jni_looked_up_methods` reads the
# same list from `crates/sb-adapter-android/src/jni_bridge.rs`; the self-test
# asserts they stay a subset of the repository list). The Cluster-Sync-MVP
# Android NSD bridge (`ClusterDiscovery.kt`, CLU-01, PLT-20) adds its class and
# six methods: startService, stopService, refresh, peers, transportWord,
# deviceName. Issue 780 Card A adds refresh (re-resolve the discovered
# services on the adapter's 2 s TTL).
# Issue 671 adds the SAF export destination (`Documents.kt`): the Documents
# class and writeDocument. Issue 756 adds the report/diagnostics context reads:
# osRelease and deviceModel.
VALID_JNI_METHODS = (
    "apiLevel",
    "osRelease",
    "deviceModel",
    "permissionState",
    "batteryExemption",
    "backgroundActivity",
    "notificationsEnabled",
    "requestPermissions",
    "openSettings",
    "setScreenAwake",
    "leaveApp",
    "applyState",
    "configureChannel",
    "showLive",
    "clearLive",
    "startService",
    "stopService",
    "refresh",
    "peers",
    "transportWord",
    "deviceName",
    "writeDocument",
)
VALID_JNI_CLASS_DESCRIPTORS = (
    "Lde/xy8000/statsbiker/Probe;",
    "Lde/xy8000/statsbiker/RideRecordingService;",
    "Lde/xy8000/statsbiker/ClusterDiscovery;",
    "Lde/xy8000/statsbiker/Documents;",
)
VALID_JNI_DEX_STRINGS = VALID_JNI_CLASS_DESCRIPTORS + VALID_JNI_METHODS


def build_dex(
    include_application: bool = True,
    plugin_descriptors: tuple[str, ...] = TAURI_PLUGIN_ANDROID_CLASSES["dialog"],
    dex_strings: tuple[str, ...] = (),
) -> bytes:
    """A dex-shaped fixture: the header and the class descriptor strings only.

    Every value is written the way a dex string-pool entry looks — uleb128
    UTF-16 length, MUTF-8 bytes, NUL — so both the plain substring scan (T7/T8)
    and the exact string-pool entry check (T9) see the same fixture.
    """
    descriptor = (
        APPLICATION_CLASS_DESCRIPTOR if include_application else "Lde/xy8000/statsbiker/MainActivity;"
    )
    values = [descriptor, *plugin_descriptors, *dex_strings]
    body = b"".join(bytes([len(v)]) + v.encode("utf-8") + b"\x00" for v in values)
    return b"dex\n035\x00" + b"\x00" * 24 + body


def build_apk(
    path: Path,
    so_bytes: bytes,
    *,
    so_compressed: bool = False,
    misaligned: bool = False,
    signing_block: bool = True,
    tauri_conf: bool = True,
    so_name: str = "lib/arm64-v8a/libsb_shell_phone_lib.so",
    manifest_present: bool = True,
    manifest_application: str | None = APPLICATION_MANIFEST_NAME,
    dex_application: bool = True,
    dex_plugins: tuple[str, ...] = TAURI_PLUGIN_ANDROID_CLASSES["dialog"],
    dex_strings: tuple[str, ...] = VALID_JNI_DEX_STRINGS,
) -> None:
    """Write a synthetic APK; the .so's data offset is 16 KB aligned unless
    `misaligned` (then off by 0x800)."""
    target_mod = 0x800 if misaligned else 0

    def write(pad: int) -> None:
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
            if tauri_conf:
                archive.writestr("assets/tauri.conf.json", '{"productName": "StatsBiker"}')
            if manifest_present:
                archive.writestr("AndroidManifest.xml", build_axml(manifest_application))
            archive.writestr("classes.dex", build_dex(dex_application, dex_plugins, dex_strings))
            if pad > 0:
                padding = zipfile.ZipInfo("assets/pad.bin")
                padding.compress_type = zipfile.ZIP_STORED
                archive.writestr(padding, b"\0" * pad)
            info = zipfile.ZipInfo(so_name)
            info.compress_type = zipfile.ZIP_DEFLATED if so_compressed else zipfile.ZIP_STORED
            archive.writestr(info, so_bytes)
            if signing_block:
                archive.comment = APK_SIG_BLOCK_MAGIC

    pad = 0
    offset = -1
    for _attempt in range(6):
        if path.exists():
            path.unlink()
        write(pad)
        with zipfile.ZipFile(path) as archive:
            info = next(i for i in archive.infolist() if i.filename == so_name)
        offset = _local_data_offset(path.read_bytes(), info)
        if offset % PAGE_SIZE_16K == target_mod:
            return
        pad += (target_mod - offset % PAGE_SIZE_16K) % PAGE_SIZE_16K
    raise ApkError(f"self-test fixture: could not align the .so data offset (last {offset:#x})")


VALID_SYMBOLS = (
    "Java_de_xy8000_statsbiker_Ble_nativeInit",
    "Java_de_xy8000_statsbiker_Secrets_nativeInit",
    "Java_de_xy8000_statsbiker_Probe_nativeAttach",
    "Java_de_xy8000_statsbiker_Radio_nativeSignal",
)

VALID_KOTLIN = {
    "Ble.kt": (
        "package de.xy8000.statsbiker\n\nobject Ble {\n"
        "    @JvmStatic fun init(): Boolean = nativeInit()\n"
        "    private external fun nativeInit(): Boolean\n}\n"
    ),
    "Secrets.kt": (
        "package de.xy8000.statsbiker\n\nobject Secrets {\n"
        "    @JvmStatic fun init(context: Context) { nativeInit(context.applicationContext) }\n"
        "    private external fun nativeInit(context: Context)\n}\n"
    ),
    "Probe.kt": (
        "package de.xy8000.statsbiker\n\nobject Probe {\n"
        "    private external fun nativeAttach(activity: Activity)\n}\n"
    ),
    "Radio.kt": (
        "package de.xy8000.statsbiker\n\nobject Radio {\n"
        "    private external fun nativeSignal(signal: Int, awayMs: Long)\n}\n"
    ),
}


def self_test() -> int:
    failures: list[str] = []

    def check(label: str, results: list[dict[str, Any]], expect: dict[str, bool], needles: dict[str, str] | None = None) -> None:
        seen: dict[str, list[dict[str, Any]]] = {}
        for item in results:
            seen.setdefault(item["id"], []).append(item)
        for tid in CHECK_IDS:
            items = seen.get(tid, [])
            if not items:
                failures.append(f"{label}: {tid} produced no result line")
                continue
            ok = all(item["ok"] for item in items)
            if ok != expect[tid]:
                failures.append(
                    f"{label}: {tid} was {'PASS' if ok else 'FAIL'}, expected "
                    f"{'PASS' if expect[tid] else 'FAIL'} ({[item['line'] for item in items]})"
                )
            if not ok and not any(item["blockers"] for item in items):
                failures.append(f"{label}: {tid} FAILED without a BLOCKER line")
            for needle in (needles or {}).get(tid, ()):  # type: ignore[union-attr]
                if not any(needle in item["line"] or any(needle in b for b in item["blockers"]) for item in items):
                    failures.append(f"{label}: {tid} does not mention {needle!r}")

    def run(label: str, expect: dict[str, bool], needles: dict[str, Any] | None = None, **kwargs: Any) -> None:
        so_kwargs = {}
        apk_kwargs = {}
        evaluate_kwargs = {}
        for key in ("p_align", "relro_end_mod", "symbols", "frontend"):
            if key in kwargs:
                so_kwargs[key] = kwargs.pop(key)
        for key in ("shell_source", "phone_cargo", "bridge_source"):
            if key in kwargs:
                evaluate_kwargs[key] = kwargs.pop(key)
        kotlin = kwargs.pop("kotlin", VALID_KOTLIN)
        apk_kwargs.update(kwargs)
        so = build_elf64(**so_kwargs)
        with tempfile.TemporaryDirectory() as tmp:
            apk = Path(tmp) / "fixture.apk"
            build_apk(apk, so, **apk_kwargs)
            results = evaluate(apk, kotlin, **evaluate_kwargs)
            check(label, results, expect, needles)

    all_pass = {tid: True for tid in CHECK_IDS}

    # The clean fixture passes every check.
    run("clean fixture", all_pass, symbols=VALID_SYMBOLS)

    # T2: a 4 KB-aligned ELF (the v0.1.18 shape) fails and names 0x1000.
    run(
        "4 KB PT_LOAD alignment",
        {**all_pass, "T2": False},
        {"T2": "0x1000"},
        p_align=0x1000,
        symbols=VALID_SYMBOLS,
    )

    # T3: GNU_RELRO ending half a page past the 16 KB boundary fails with %16K=4096.
    run(
        "GNU_RELRO end off by 4096",
        {**all_pass, "T3": False},
        {"T3": "%16K=4096"},
        relro_end_mod=4096,
        symbols=VALID_SYMBOLS,
    )

    # T1: a deflated .so fails.
    run(
        "deflated .so",
        {**all_pass, "T1": False},
        {"T1": "compress_type=8"},
        so_compressed=True,
        symbols=VALID_SYMBOLS,
    )

    # T1: a stored .so whose data offset is not 16 KB aligned fails.
    run(
        "misaligned .so data offset",
        {**all_pass, "T1": False},
        {"T1": "%16K=2048"},
        misaligned=True,
        symbols=VALID_SYMBOLS,
    )

    # T4: a missing JNI symbol fails.
    run(
        "missing JNI symbol",
        {**all_pass, "T4": False},
        {"T4": "Java_de_xy8000_statsbiker_Ble_nativeInit"},
        symbols=tuple(s for s in VALID_SYMBOLS if not s.endswith("Ble_nativeInit")),
    )

    # T4: a renamed Kotlin external fun needs a symbol the .so does not export.
    renamed = dict(VALID_KOTLIN)
    renamed["Ble.kt"] = renamed["Ble.kt"].replace("nativeInit", "nativeStart")
    so = build_elf64(symbols=VALID_SYMBOLS)
    with tempfile.TemporaryDirectory() as tmp:
        apk = Path(tmp) / "fixture.apk"
        build_apk(apk, so)
        check(
            "Kotlin external fun renamed",
            evaluate(apk, renamed),
            {**all_pass, "T4": False},
            {"T4": "Java_de_xy8000_statsbiker_Ble_nativeStart"},
        )

    # T5: the embedded frontend must be in the .so when the APK carries tauri.conf.json.
    run(
        "no embedded frontend",
        {**all_pass, "T5": False},
        {"T5": "no embedded frontend"},
        frontend=None,
        symbols=VALID_SYMBOLS,
    )

    # T5: without assets/tauri.conf.json the check does not apply and passes.
    run(
        "no tauri.conf.json asset",
        all_pass,
        {"T5": "does not apply"},
        tauri_conf=False,
        frontend=None,
        symbols=VALID_SYMBOLS,
    )

    # T6: an unsigned APK fails.
    run(
        "no APK Signing Block",
        {**all_pass, "T6": False},
        {"T6": "APK Sig Block 42"},
        signing_block=False,
        symbols=VALID_SYMBOLS,
    )

    # T7: aapt2 resolves the relative `.SbApplication` to the qualified name
    # in the packaged manifest — both name the same class and pass.
    run(
        "manifest with the resolved qualified SbApplication name",
        all_pass,
        {"T7": APPLICATION_CLASS_NAME},
        manifest_application=APPLICATION_CLASS_NAME,
        symbols=VALID_SYMBOLS,
    )
    # T7: the Application subclass must be declared in the manifest …
    run(
        "manifest without the SbApplication name",
        {**all_pass, "T7": False},
        {"T7": "application android:name"},
        manifest_application=".OtherApplication",
        symbols=VALID_SYMBOLS,
    )
    # … with no name attribute at all …
    run(
        "manifest application without a name",
        {**all_pass, "T7": False},
        {"T7": "application android:name"},
        manifest_application=None,
        symbols=VALID_SYMBOLS,
    )
    # … and packaged in the dex.
    run(
        "dex without SbApplication",
        {**all_pass, "T7": False},
        {"T7": APPLICATION_CLASS_DESCRIPTOR},
        dex_application=False,
        symbols=VALID_SYMBOLS,
    )
    run(
        "manifest missing from the APK",
        {**all_pass, "T7": False},
        {"T7": "AndroidManifest.xml is missing"},
        manifest_present=False,
        symbols=VALID_SYMBOLS,
    )

    # T8: the dialog plugin's Android class must be packaged (the crash was
    # `ClassNotFoundException: app.tauri.dialog.DialogPlugin` in
    # WryActivity.getAppClass) …
    dialog_descriptor = TAURI_PLUGIN_ANDROID_CLASSES["dialog"][0]
    run(
        "dex without the dialog plugin class",
        {**all_pass, "T8": False},
        {"T8": dialog_descriptor},
        dex_plugins=(),
        symbols=VALID_SYMBOLS,
    )
    # … and the phone app root must depend on the plugin crate directly, under
    # `shell`: the transitive declaration in sb-shell-core gives the phone's
    # build script no DEP_<links>_ANDROID_LIBRARY_PATH metadata.
    repo_cargo = repo_phone_cargo()
    without_dialog = re.sub(r"dep:tauri-plugin-dialog", "dep:other", repo_cargo)
    without_dialog = re.sub(r"(?m)^\s*tauri-plugin-dialog\s*=.*$", "", without_dialog)
    if without_dialog == repo_cargo:
        failures.append(
            "T8 self-test: repository phone Cargo.toml names no direct tauri-plugin-dialog"
        )
    else:
        run(
            "phone Cargo.toml without the direct dialog dependency",
            {**all_pass, "T8": False},
            {"T8": "tauri-plugin-dialog"},
            phone_cargo=without_dialog,
            symbols=VALID_SYMBOLS,
        )
    run(
        "shell without any Tauri plugin registration",
        {**all_pass, "T8": False},
        {"T8": "tauri_plugin_"},
        shell_source="pub fn run() {}\n",
        symbols=VALID_SYMBOLS,
    )
    run(
        "shell registers an unknown plugin",
        {**all_pass, "T8": False},
        {"T8": "TAURI_PLUGIN_ANDROID_CLASSES"},
        shell_source="fn run() { Builder::default().plugin(tauri_plugin_notification::init()); }\n",
        symbols=VALID_SYMBOLS,
    )

    # T9 (#434): R8 renaming a JNI-reached Kotlin method — the v0.1.20 release
    # APK shape: the class descriptor survives, the method name does not.
    run(
        "dex without the openSettings method name",
        {**all_pass, "T9": False},
        {"T9": "openSettings"},
        dex_strings=tuple(s for s in VALID_JNI_DEX_STRINGS if s != "openSettings"),
        symbols=VALID_SYMBOLS,
    )
    # … a method name only as a substring of a longer string does not count …
    run(
        "openSettings only inside a longer string",
        {**all_pass, "T9": False},
        {"T9": "openSettings"},
        dex_strings=tuple(
            "openSettingsDialog" if s == "openSettings" else s for s in VALID_JNI_DEX_STRINGS
        ),
        symbols=VALID_SYMBOLS,
    )
    # … the background service's JNI entry too …
    run(
        "dex without the applyState method name",
        {**all_pass, "T9": False},
        {"T9": "applyState"},
        dex_strings=tuple(s for s in VALID_JNI_DEX_STRINGS if s != "applyState"),
        symbols=VALID_SYMBOLS,
    )
    # … the class the Rust side loads by name …
    run(
        "dex without the RideRecordingService class",
        {**all_pass, "T9": False},
        {"T9": "Lde/xy8000/statsbiker/RideRecordingService;"},
        dex_strings=tuple(
            s
            for s in VALID_JNI_DEX_STRINGS
            if s != "Lde/xy8000/statsbiker/RideRecordingService;"
        ),
        symbols=VALID_SYMBOLS,
    )
    # … and a bridge source with no JNI lookup is a vacuous scan, not a pass.
    run(
        "bridge source without any JNI lookup",
        {**all_pass, "T9": False},
        {"T9": "vacuous"},
        bridge_source="// no JNI bridge here\n",
        symbols=VALID_SYMBOLS,
    )

    # The real Kotlin bridge still maps to the four JNI entries.
    real_symbols, problems = kotlin_jni_symbols(repo_kotlin_sources())
    if problems:
        failures.append(f"repository Kotlin sources: {problems}")
    real_names = {symbol for symbol, _ in real_symbols}
    for symbol in VALID_SYMBOLS:
        if symbol not in real_names:
            failures.append(f"repository Kotlin sources no longer declare {symbol}")

    # The repository manifest and Kotlin sources agree with T7's expectation.
    repo_manifest = (
        ROOT
        / "apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml"
    )
    manifest_text = repo_manifest.read_text(encoding="utf-8", errors="replace")
    if 'android:name=".SbApplication"' not in manifest_text:
        failures.append(
            "repository AndroidManifest.xml no longer declares android:name=\".SbApplication\""
        )
    if not any("class SbApplication" in text for text in repo_kotlin_sources().values()):
        failures.append("repository Kotlin sources no longer declare `class SbApplication`")

    # The repository shell builder and phone manifest agree with T8's expectation.
    repo_plugins = registered_tauri_plugins(repo_shell_plugin_source())
    if not repo_plugins:
        failures.append(
            f"repository {SHELL_LIB_REL} registers no Tauri plugin — T8 would be vacuous"
        )
    for word in repo_plugins:
        if word not in TAURI_PLUGIN_ANDROID_CLASSES:
            failures.append(
                f"T8: tauri_plugin_{word} has no dex descriptor in "
                "TAURI_PLUGIN_ANDROID_CLASSES"
            )
        crate = f"tauri-plugin-{word}"
        if not re.search(rf"(?m)^\s*{re.escape(crate)}\s*=", repo_phone_cargo()):
            failures.append(
                f"repository {PHONE_CARGO_REL} names no direct dependency `{crate}` — "
                "tauri-build cannot generate its gradle project (WryActivity.getAppClass "
                "dies with ClassNotFoundException before the first frame)"
            )

    # The repository JNI bridge still names the methods and classes T9 requires
    # in the dex.
    bridge_text = repo_jni_bridge_source()
    repo_methods = jni_looked_up_methods(bridge_text)
    repo_classes = jni_looked_up_classes(bridge_text)
    if not repo_methods or not repo_classes:
        failures.append(
            f"T9: {JNI_BRIDGE_REL} names no JNI lookup — T9 would be vacuous"
        )
    for name in VALID_JNI_METHODS:
        if name not in repo_methods:
            failures.append(
                f"T9: {JNI_BRIDGE_REL} no longer calls `{name}` — VALID_JNI_METHODS is stale"
            )
    for descriptor in VALID_JNI_CLASS_DESCRIPTORS:
        if descriptor not in repo_classes:
            failures.append(
                f"T9: {JNI_BRIDGE_REL} no longer loads `{descriptor}`"
            )

    if failures:
        for failure in failures:
            print(f"FAIL  apk_launch_test --self-test: {failure}")
        return 1
    print(
        "PASS  apk_launch_test --self-test: synthetic ELF/zip fixtures accept the 16 KB-aligned "
        "APK and reject 4 KB PT_LOAD alignment (0x1000), misaligned GNU_RELRO (%16K=4096), "
        "deflated/misaligned .so (T1), missing JNI symbols (T4), a missing embedded frontend "
        "(T5), an unsigned APK (T6), a missing/unpackaged SbApplication (T7), a Tauri plugin "
        "whose Android class or direct phone dependency is missing (T8) and a JNI-reached "
        "Kotlin name R8 renamed away (T9); the four "
        "repository Kotlin external funs map to "
        + ", ".join(VALID_SYMBOLS)
    )
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description="APK launch gate — 16 KB page-size alignment, JNI bindings, embedded frontend, signature"
    )
    parser.add_argument("apk", nargs="?", help="path to the APK to test")
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="build synthetic ELF/zip fixtures in a temp dir and assert the PASS/FAIL decisions",
    )
    parser.add_argument(
        "--repo-root",
        default=str(ROOT),
        help="repository root (for the Kotlin external fun scan); default: this script's repo",
    )
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()
    if not args.apk:
        parser.error("an APK path is required (or --self-test)")
    apk_path = Path(args.apk)
    if not apk_path.is_file():
        print(f"FAIL T1 {apk_path}: no such file")
        print(f"BLOCKER T1 {apk_path} does not exist")
        return 1
    kotlin = repo_kotlin_sources(Path(args.repo_root))
    if not kotlin:
        print(
            f"FAIL T4 no Kotlin sources under {KOTLIN_ROOT_REL} "
            "(the JNI scan would be vacuous)"
        )
        return 1
    root = Path(args.repo_root)
    return report(
        apk_path,
        evaluate(
            apk_path,
            kotlin,
            shell_source=repo_shell_plugin_source(root),
            phone_cargo=repo_phone_cargo(root),
            bridge_source=repo_jni_bridge_source(root),
        ),
    )


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
