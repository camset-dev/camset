# SPDX-License-Identifier: MIT
"""Inspect Sony FTP transfer setting files (FTPSET.DAT) offline or read-only from a connected camera.

Offline:
  python3 kit/tools/ftp_inspect.py path/to/FTP_A.DAT [path/to/FTP_B.DAT ...]

Live read-only inspection (downloads three temporary FTP setting snapshots with ephemeral passwords that are never
logged or stored, compares container structure, entropy, header layout, and byte differences):
  python3 kit/tools/ftp_inspect.py --live [--usb | --ip IP] [--run NAME] [--camera MODEL_FW]
"""
from __future__ import annotations

import argparse
import contextlib
import getpass
import hashlib
import math
import secrets
import struct
import sys
import time
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, ftpset, paths  # noqa: E402
from camkit.link import Link, LinkError  # noqa: E402
from camkit.runs import Run  # noqa: E402
from runner import write_json  # noqa: E402

RUN = "kit2_ftp_inspect"
_UPPER = "ABCDEFGHJKLMNPQRSTUVWXYZ"
_LOWER = "abcdefghijkmnopqrstuvwxyz"
_DIGITS = "23456789"
_ALPHABET = _UPPER + _LOWER + _DIGITS


def _ephemeral_password(length: int = 12) -> str:
    """Return a fresh ASCII alphanumeric password kept strictly in memory (never written or logged)."""
    chars = [secrets.choice(_UPPER), secrets.choice(_LOWER), secrets.choice(_DIGITS)]
    chars += [secrets.choice(_ALPHABET) for _ in range(max(0, length - len(chars)))]
    for i in range(len(chars) - 1, 0, -1):
        j = secrets.randbelow(i + 1)
        chars[i], chars[j] = chars[j], chars[i]
    return "".join(chars)


def _shannon_entropy(data: bytes) -> float:
    if not data:
        return 0.0
    n = len(data)
    counts = Counter(data)
    return round(-sum((c / n) * math.log2(c / n) for c in counts.values()), 4)


def _container_hint(data: bytes) -> str:
    try:
        camset.peek(data)
        return "camset"
    except ValueError:
        pass
    if data.startswith(b"Salted__"):
        return "openssl_salted"
    if data.startswith(b"PK\x03\x04"):
        return "zip"
    if data.lstrip().startswith((b"{", b"[")):
        return "json_text"
    if data.lstrip().startswith(b"<"):
        return "xml_text"
    if len(data) >= 2 and data[0] == 0x78 and data[1] in (0x01, 0x5E, 0x9C, 0xDA):
        return "zlib"
    return "unknown_binary"


def describe_ftpset(path: Path) -> dict:
    """Return structural metrics for one downloaded FTP transfer settings file."""
    data = Path(path).read_bytes()
    return {
        "file": Path(path).name,
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "container_hint": _container_hint(data),
        "entropy_bpb": _shannon_entropy(data),
        "head_hex": data[:64].hex(),
        "tail_hex": data[-32:].hex() if len(data) > 64 else "",
    }


def diff_bytes(path_a: Path, path_b: Path) -> dict:
    """Compare raw byte positions between two FTP transfer setting snapshots."""
    a = Path(path_a).read_bytes()
    b = Path(path_b).read_bytes()
    shared = min(len(a), len(b))
    prefix = 0
    while prefix < shared and a[prefix] == b[prefix]:
        prefix += 1
    suffix = 0
    while suffix < (shared - prefix) and a[len(a) - 1 - suffix] == b[len(b) - 1 - suffix]:
        suffix += 1
    diffs = [i for i in range(shared) if a[i] != b[i]]
    return {
        "a": Path(path_a).name,
        "b": Path(path_b).name,
        "len_a": len(a),
        "len_b": len(b),
        "equal": a == b,
        "diff_count": len(diffs) + abs(len(a) - len(b)),
        "common_prefix_len": prefix,
        "common_suffix_len": suffix,
        "first_diff_offsets": diffs[:32],
    }


def _scan_section_framing(payload: bytes) -> dict | None:
    """Detect section/record framing inside decrypted FTP payload without reading or storing value bytes."""
    n = len(payload)
    for start in range(0, min(n - 12, 256), 4):
        for trailer in (4, 0):
            end = n - trailer
            if end <= start + 12:
                continue
            off = start
            sections = []
            markers = set()
            valid = True
            while off < end:
                if end - off < 4:
                    valid = False
                    break
                cnt = struct.unpack_from("<I", payload, off)[0]
                if not (1 <= cnt <= 2000):
                    valid = False
                    break
                off += 4
                recs = []
                for _ in range(cnt):
                    if off + 8 > end:
                        valid = False
                        break
                    rid, marker, size, count_el = struct.unpack_from("<HHHH", payload, off)
                    if size == 0 or size > 2048 or count_el == 0 or count_el > 512:
                        valid = False
                        break
                    total = size * count_el
                    if off + 8 + total > end:
                        valid = False
                        break
                    markers.add(marker)
                    recs.append({
                        "id": f"0x{rid:04x}",
                        "marker": f"0x{marker:04x}",
                        "elem_size": size,
                        "elem_count": count_el,
                        "total_bytes": total,
                        "offset": f"0x{off:x}",
                    })
                    off += 8 + total
                if not valid or len(markers) > 2:
                    valid = False
                    break
                sections.append({"index": len(sections), "record_count": len(recs), "records": recs})
            if valid and off == end and sections and sum(s["record_count"] for s in sections) >= 5:
                return {
                    "header_len": start,
                    "trailer_bytes": trailer,
                    "section_count": len(sections),
                    "record_count": sum(s["record_count"] for s in sections),
                    "sections": sections,
                }
    return None


def summarize_inner_payload(payload: bytes) -> dict:
    """Summarize decrypted FTPSET inner payload structure only (no record values or strings stored)."""
    peek_info = None
    peek_error = None
    try:
        model, fw = camset.peek(payload)
        peek_info = {"model": model, "firmware": fw}
    except ValueError as e:
        peek_error = str(e)
    camset_parse = None
    camset_parse_error = None
    try:
        cs = camset.parse(payload, check=True, name="ftpset_payload")
        camset_parse = {
            "model": cs.model,
            "firmware": cs.firmware,
            "video_system": cs.video_system,
            "header_ok": cs.header_ok,
            "trailer_ok": cs.trailer_ok,
            "signature": cs.signature(),
            "section_counts": [len(sec) for sec in cs.sections],
            "record_count": sum(len(sec) for sec in cs.sections),
            "sections": [
                {
                    "index": si,
                    "record_count": len(sec),
                    "records": [
                        {
                            "id": f"0x{rec.id:04x}",
                            "elem_size": rec.size,
                            "elem_count": rec.count,
                            "total_bytes": len(rec.raw),
                            "offset": f"0x{rec.offset:x}",
                        }
                        for rec in sec.values()
                    ],
                }
                for si, sec in enumerate(cs.sections)
            ],
        }
    except ValueError as e:
        camset_parse_error = str(e)
    prefix = payload[:16].split(b"\x00", 1)[0]
    inner_magic = prefix.decode("ascii", "replace") if prefix and all(32 <= b < 127 for b in prefix) else None
    framing = _scan_section_framing(payload)
    return {
        "bytes": len(payload),
        "inner_magic": inner_magic,
        "head_hex": payload[:64].hex(),
        "tail_hex": payload[-16:].hex() if len(payload) > 64 else "",
        "camset_peek": peek_info,
        "peek_error": peek_error,
        "camset_parse": camset_parse,
        "camset_parse_error": camset_parse_error,
        "framing": framing,
    }


def inspect_ftpset(paths_list: list[Path], pairs: list[tuple[str, int, int]] | None = None) -> dict:
    """Inspect one or more FTP transfer setting files and optionally compute labeled pairwise byte diffs."""
    items = [describe_ftpset(Path(p)) for p in paths_list]
    diffs = {}
    if pairs is not None:
        for label, ia, ib in pairs:
            if 0 <= ia < len(paths_list) and 0 <= ib < len(paths_list):
                diffs[label] = diff_bytes(Path(paths_list[ia]), Path(paths_list[ib]))
    elif len(paths_list) >= 2:
        diffs["a_vs_b"] = diff_bytes(Path(paths_list[0]), Path(paths_list[1]))
    return {"files": items, "diffs": diffs}


def _ftp_props(link: Link) -> list[dict]:
    props = link.props()
    return [p for p in props if "ftp" in str(p.get("name", "")).lower()]


def _print_ftp_props(ftp_props: list[dict]) -> None:
    print(f"ftp_properties ({len(ftp_props)}):", flush=True)
    for prop in ftp_props:
        print(f"  {prop.get('name')}: current={prop.get('current')!r} text={prop.get('text')!r} "
              f"writable={prop.get('writable')!r}", flush=True)


def _live_inspect(args) -> dict:
    root = paths.run_root(args.camera)
    run = Run(args.run, root=root)
    out = run.dir / "ftp_inspect.json"
    pw1 = _ephemeral_password()
    pw2 = _ephemeral_password()
    while pw2 == pw1:
        pw2 = _ephemeral_password()
    ftp_props: list[dict] = []
    try:
        with Link(run, ip=args.ip, usb=args.usb) as link:
            ftp_props = _ftp_props(link)
            _print_ftp_props(ftp_props)
            write_json(out, {"files": [], "diffs": {}, "ftp_properties": ftp_props})
            p1 = link.download_ftp("ftp-pass1-a", pw1)
            p2 = link.download_ftp("ftp-pass1-b", pw1)
            p3 = link.download_ftp("ftp-pass2", pw2)
    finally:
        pw1 = ""
        pw2 = ""
    report = inspect_ftpset([p1, p2, p3], [("same_password", 0, 1), ("different_password", 0, 2)])
    report["ftp_properties"] = ftp_props
    write_json(out, report)
    report["report_path"] = str(out)
    report["_props_printed"] = True
    return report


def _decrypt_live(args) -> dict:
    """Download one FTPSET snapshot read-only with an ephemeral password and inspect decrypted payload framing."""
    root = paths.run_root(args.camera)
    run = Run(args.run, root=root)
    out = run.dir / "ftp_decrypt_inspect.json"
    pw = _ephemeral_password()
    try:
        with Link(run, ip=args.ip, usb=args.usb) as link:
            snap = link.download_ftp("ftp-decrypt-check", pw)
        raw = snap.read_bytes()
        payload = ftpset.decrypt_case(raw, pw)
        reencrypted = ftpset.encrypt_case(payload, pw)
        roundtrip_ok = ftpset.decrypt_case(reencrypted, pw) == payload
    finally:
        pw = ""
    summary = summarize_inner_payload(payload)
    summary["source_file"] = snap.name
    summary["encrypted_bytes"] = len(raw)
    summary["roundtrip_ok"] = roundtrip_ok
    write_json(out, summary)
    summary["report_path"] = str(out)
    return summary


def _decrypt_file(path: Path) -> dict:
    """Prompt interactively for password and summarize decrypted FTPSET container structure."""
    data = path.read_bytes()
    pw = getpass.getpass("FTPSET password: ")
    try:
        payload = ftpset.decrypt_case(data, pw)
    finally:
        pw = ""
    summary = summarize_inner_payload(payload)
    summary["source_file"] = path.name
    summary["encrypted_bytes"] = len(data)
    return summary


def _verify_upload_roundtrip(args) -> dict:
    """Download unmodified FTPSET.DAT, upload that exact file back, re-download, and verify zero record diffs."""
    root = paths.run_root(args.camera)
    run = Run(args.run, root=root)
    out = run.dir / "ftp_roundtrip_check.json"
    pw = _ephemeral_password()
    camera_restarted = False
    after = None
    link: Link | None = Link(run, ip=args.ip, usb=args.usb)
    try:
        link.open()
        before = link.download_ftp("ftp-roundtrip-before", pw)
        before_raw = before.read_bytes()
        before_payload = ftpset.decrypt_case(before_raw, pw)
        cs_before = camset.parse(before_payload, check=True, name="before_ftpset")
        t0 = time.monotonic()
        upload_reply = link.upload_ftp(before, pw)
        upload_ms = round((time.monotonic() - t0) * 1000)
        try:
            after = link.download_ftp("ftp-roundtrip-after", pw)
        except LinkError:
            camera_restarted = True
            with contextlib.suppress(Exception):
                link.close()
            link = None
            deadline = time.monotonic() + 90.0
            last_err: Exception | None = None
            while time.monotonic() < deadline:
                time.sleep(4.0)
                try:
                    with Link(run, ip=args.ip, usb=args.usb) as retry_link:
                        after = retry_link.download_ftp("ftp-roundtrip-after", pw)
                    break
                except LinkError as exc:
                    last_err = exc
            if after is None:
                raise RuntimeError(f"failed to re-download FTPSET.DAT after upload within 90 s: {last_err}") from last_err
        after_raw = after.read_bytes()
        after_payload = ftpset.decrypt_case(after_raw, pw)
        cs_after = camset.parse(after_payload, check=True, name="after_ftpset")
        diffs = camset.diff(cs_before, cs_after, include_volatile=True)
    finally:
        pw = ""
        if link is not None:
            with contextlib.suppress(Exception):
                link.close()
    report = {
        "before_file": before.name,
        "after_file": after.name,
        "before_bytes": len(before_raw),
        "after_bytes": len(after_raw),
        "before_summary": summarize_inner_payload(before_payload),
        "upload_ok": bool(upload_reply.get("ok")),
        "upload_result": upload_reply.get("result"),
        "upload_ms": upload_ms,
        "camera_restarted": camera_restarted,
        "diff_count": len(diffs),
        "diff_record_keys": [c.key for c in diffs],
    }
    write_json(out, report)
    report["report_path"] = str(out)
    return report


def _print_decrypt_summary(summary: dict) -> None:
    print(
        f"{summary.get('source_file')}: encrypted={summary.get('encrypted_bytes')} bytes -> "
        f"payload={summary['bytes']} bytes, inner_magic={summary.get('inner_magic')!r}, "
        f"camset_peek={summary.get('camset_peek')!r}, roundtrip_ok={summary.get('roundtrip_ok')}",
        flush=True,
    )
    print(f"head_hex: {summary.get('head_hex', '')[:96]}", flush=True)
    cp = summary.get("camset_parse")
    if cp:
        sample_ids = [r["id"] for sec in cp["sections"] for r in sec["records"]][:8]
        print(
            f"camset_parse: section_counts={cp['section_counts']}, header_ok={cp['header_ok']}, "
            f"trailer_ok={cp['trailer_ok']}, signature={cp['signature']}, sample_ids={sample_ids}",
            flush=True,
        )
    elif summary.get("camset_parse_error"):
        print(f"camset_parse_error: {summary['camset_parse_error']}", flush=True)
    fr = summary.get("framing")
    if fr:
        print(
            f"framing: header_len=0x{fr['header_len']:x}, trailer_bytes={fr['trailer_bytes']}, "
            f"sections={fr['section_count']}, records={fr['record_count']}",
            flush=True,
        )
        for sec in fr["sections"]:
            sample_ids = [r["id"] for r in sec["records"][:8]]
            print(f"  section {sec['index']}: {sec['record_count']} records (first={sample_ids})", flush=True)
    else:
        print(f"framing: none detected (peek_error={summary.get('peek_error')})", flush=True)
    if "report_path" in summary:
        print(f"wrote {summary['report_path']}", flush=True)


def _print_roundtrip_summary(report: dict) -> None:
    bs = report["before_summary"]
    cp = bs.get("camset_parse") or {}
    print(
        f"roundtrip: before={report['before_bytes']}B -> after={report['after_bytes']}B, "
        f"upload_ok={report['upload_ok']} ({report['upload_result']!r}, {report['upload_ms']} ms), "
        f"camera_restarted={report['camera_restarted']}, record_count={cp.get('record_count')}, "
        f"diff_count={report['diff_count']}, diff_keys={report['diff_record_keys']}",
        flush=True,
    )
    print(f"wrote {report['report_path']}", flush=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Inspect Sony FTPSET.DAT files offline or read-only via camlink.")
    ap.add_argument("files", nargs="*", type=Path, help="Offline FTPSET.DAT file paths to inspect/diff.")
    ap.add_argument("--live", action="store_true", help="Connect to the camera read-only and download test snapshots.")
    ap.add_argument("--decrypt-live", action="store_true",
                    help="Download one FTPSET snapshot read-only, verify CASE decryption, and write structural report.")
    ap.add_argument("--decrypt", type=Path, metavar="FILE",
                    help="Decrypt an offline FTPSET.DAT (prompts interactively for password) and show structure.")
    ap.add_argument("--verify-upload-roundtrip", action="store_true",
                    help="Download unmodified FTPSET.DAT, upload it back, re-download, and verify zero diffs.")
    ap.add_argument("--run", default=RUN, help=f"Run directory name for --live (default: {RUN}).")
    ap.add_argument("--ip", help="Camera IP address for LAN connection.")
    ap.add_argument("--usb", action="store_true", help="Connect over USB instead of LAN.")
    ap.add_argument("--camera", help="Camera folder (<model>_fw<fw>) under runs/.")
    args = ap.parse_args(argv)

    modes = sum([bool(args.live), bool(args.decrypt_live), bool(args.decrypt),
                 bool(args.verify_upload_roundtrip), bool(args.files)])
    if modes != 1:
        ap.error("choose exactly one mode: FILE..., --live, --decrypt-live, --decrypt FILE, or "
                 "--verify-upload-roundtrip")
        return 2

    if args.decrypt_live:
        _print_decrypt_summary(_decrypt_live(args))
        return 0
    if args.decrypt:
        _print_decrypt_summary(_decrypt_file(args.decrypt))
        return 0
    if args.verify_upload_roundtrip:
        report = _verify_upload_roundtrip(args)
        _print_roundtrip_summary(report)
        return 0 if report["upload_ok"] and report["diff_count"] == 0 else 1
    report = _live_inspect(args) if args.live else inspect_ftpset(args.files)

    printed = report.pop("_props_printed", False)
    for item in report["files"]:
        print(f"{item['file']}: {item['bytes']} bytes, hint={item['container_hint']}, "
              f"entropy={item['entropy_bpb']:.4f} bpb, head={item['head_hex'][:32]}...")
    for label, d in report["diffs"].items():
        print(f"diff[{label}]: equal={d['equal']}, diff_count={d['diff_count']}, "
              f"common_prefix={d['common_prefix_len']}, common_suffix={d['common_suffix_len']}, "
              f"first_offsets={d['first_diff_offsets'][:8]}")
    if "ftp_properties" in report and not printed:
        _print_ftp_props(report["ftp_properties"])
    if "report_path" in report:
        print(f"wrote {report['report_path']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
