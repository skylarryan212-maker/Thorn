"""Exercise the actual CLI, not a model of the resolver. Only ephemeral local
keys, disposable repository fixtures, and a loopback HTTPS origin are used."""
import argparse
from contextlib import contextmanager
from functools import partial
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import ssl
import subprocess
import tempfile
import threading

HERE = Path(__file__).resolve().parent
PACKET = "011701011CC3011170"
REPORT = '{"laps":3,"best_ms":70000,"mean_ms":71441}'
ALLOW = ["--allow-native", "telemetry"]


def cmd(cwd, *args, fail=None, env=None):
    p = subprocess.run(args, cwd=cwd, capture_output=True, text=True,
                       timeout=90, env=env, stdin=subprocess.DEVNULL)
    if fail is not None:
        if p.returncode == 0 or fail not in p.stderr:
            raise AssertionError((args, "expected failure:", fail, p.returncode, p.stdout, p.stderr))
    elif p.returncode != 0:
        raise AssertionError((cwd, args, p.returncode, p.stdout, p.stderr))
    return p.stdout


def signer(root, name):
    key = root / (name + ".pem")
    cmd(root, "openssl", "genpkey", "-algorithm", "Ed25519", "-out", key)
    der = subprocess.check_output(["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"])
    assert der[:-32].hex() == "302a300506032b6570032100"
    return key, der[-32:].hex()


@contextmanager
def origin(root, public):
    """Serve only staging assets; never expose any signing or TLS keys."""
    ca, key = root / "ca.pem", root / "server.pem"
    cmd(root, "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
        "-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1",
        "-days", "1", "-keyout", key, "-out", ca)
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(ca, key)
    requests = []

    class Handler(SimpleHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            requests.append(self.path)
            super().do_GET()

    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Handler, directory=str(public))) as server:
        server.socket = tls.wrap_socket(server.socket, server_side=True)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"https://127.0.0.1:{server.server_port}", requests, dict(
                os.environ, CURL_CA_BUNDLE=str(ca), NO_PROXY="*", no_proxy="*")
        finally:
            server.shutdown()
            thread.join()


def write(file, text):
    file.write_text(text, encoding="utf-8", newline="\n")


def output(repo, app, packet):
    path = repo / app / "target" / (app + (".exe" if os.name == "nt" else ""))
    return cmd(repo, path, packet).strip()


def expect(repo, upgraded=False):
    old = [output(repo, app, "L1:" + PACKET) for app in ("display", "summary")]
    new = [output(repo, app, "L2:" + PACKET) for app in ("display", "summary")]
    assert old == ["70000", REPORT], old
    assert new == (old if upgraded else ["0", "invalid"]), new
    return old + new


def exercise(root, thorn):
    # Repo A publishes the unmodified Phase 14 library. Repo B publishes
    # relay, uses it as an editable member, and consumes A. A third app
    # in repo A consumes the signed relay release rather than B's source.
    public = root / "public"
    public.mkdir()
    a, b = root / "timing", root / "client"
    shutil.copytree(HERE.parent / "telemetry", a / "telemetry",
                    ignore=shutil.ignore_patterns("target"))
    shutil.copytree(HERE / "client", b, ignore=shutil.ignore_patterns("target"))
    shutil.copytree(b / "display", a / "display")
    for repo in (a, b):
        cmd(repo, "git", "init", "-q", "--template=")
    issuer, pub = signer(root, "timing")
    issuer_b, pub_b = signer(root, "client")
    telemetry, relay = a / "telemetry", b / "relay"
    # Unrelated files never become build commands.
    write(telemetry / "build.py", "raise SystemExit('not part of the package')\n")
    write(telemetry / "build.rs", 'compile_error!("not part of the package");\n')
    local = dict(os.environ)

    def ws(repo, *args, fail=None, env=None):
        return cmd(repo, thorn, "workspace", *args, fail=fail, env=env or local)

    manifest = telemetry / "thorn.toml"
    initial = manifest.read_text()
    write(manifest, initial + 'build = "build.py"\n')
    ws(telemetry, "publish", public, issuer, fail="expected [package]")
    write(manifest, initial)
    assert pub in ws(telemetry, "publish", public, issuer)
    assert pub_b in ws(relay, "publish", public, issuer_b)
    ws(telemetry, "publish", public, issuer, fail="refusing to replace")
    ws(telemetry, "publish", public, issuer_b, fail="publisher key or name mismatch")
    assert all(b"not part of the package" not in f.read_bytes() for f in public.glob("*.threl"))
    # Check the producer's detached signature independently of the compiler.
    body, signature = (public / "telemetry.index").read_bytes().rsplit(b"ed25519 ", 1)
    (root / "index.body").write_bytes(body)
    (root / "index.sig").write_bytes(bytes.fromhex(signature.decode().strip()))
    cmd(root, "openssl", "pkey", "-in", issuer, "-pubout", "-out", "verifier.pem")
    cmd(root, "openssl", "pkeyutl", "-verify", "-pubin", "-inkey", "verifier.pem",
        "-rawin", "-in", "index.body", "-sigfile", "index.sig")
    lock = b / "thorn.workspace.lock"
    vendor = b / "thorn.vendor"
    history = b / "thorn.history"
    settings = b / "thorn.workspace"
    # No user account, external service, proxy or platform trust-store edits.
    with origin(root, public) as (base, requests, local):
        cfg = (b / "initialize").read_text().replace("REPLACE_WITH_PUBLISHER_PUBLIC_KEY", pub)
        cfg = cfg.replace("../releases", base)
        write(settings, cfg)
        write(a / "thorn.workspace", "thorn-workspace-v1\nmember display\n"
              f"publisher relay {pub_b} {base}\npublisher telemetry {pub} {base}\n")
        assert "telemetry@1.0.0" in ws(b, "search", "telemetry")
        ws(b, "update")
        previous = lock.read_bytes()
        old_id = sha256(previous).hexdigest()
        assert (history / (old_id + ".lock")).read_bytes() == previous
        assert b"release telemetry 1.0.0 " in previous
        cmd(b / "summary", thorn, "build", fail="versioned dependencies require thorn workspace")
        review = root / "review"
        ws(b, "inspect", "telemetry", review)
        assert (review / "native/lapdecode.h").read_text() == (telemetry / "native/lapdecode.h").read_text()
        assert not (review / "build.py").exists() and not (review / "build.rs").exists()
        ws(b, "inspect", "telemetry", review, fail="fresh directory")
        ws(b, "build", fail="--allow-native telemetry")
        ws(b, "build", "--allow-native", "relay", fail="--allow-native telemetry")
        requests_before_build = len(requests)
        ws(b, "build", *ALLOW)
        baseline = expect(b)
        ws(b, "test", *ALLOW)
        assert old_id in ws(b, "deps")
        assert len(requests) == requests_before_build
        local_cfg = cfg.replace(base, str(public))
        write(settings, local_cfg)
        ws(b, "update")
        assert lock.read_bytes() == previous
        write(settings, cfg.replace("member display\nmember relay", "member relay\nmember display"))
        ws(b, "update")
        assert lock.read_bytes() == previous
        # A transitive, independently signed relay -> telemetry graph.
        assert "release telemetry 1.0.0" in ws(a, "update")
        ws(a, "build", *ALLOW)
        assert output(a, "display", "L1:" + PACKET) == "70000"
        # A fresh workspace with *only* the reviewed lock restores by
        # immutable identity, not by resolving the current version again.
        restored = root / "restored"
        shutil.copytree(b, restored, ignore=shutil.ignore_patterns("target", "thorn.vendor"))
        ws(restored, "build", *ALLOW, fail="workspace restore")
        print("verified signed releases, two repositories, direct and transitive consumers")
        # A newer compatible decoder additionally understands L2. Publish
        # 1.9 then 1.10 to catch string order; 2.0.0 must not be selected.
        decoder = telemetry / "native/lapdecode.h"
        old = decoder.read_text()
        for version in ("1.9.0", "1.10.0", "2.0.0"):
            write(manifest, initial.replace("1.0.0", version))
            if version == "1.10.0":
                write(decoder, old.replace("data[1] != '1'", "(data[1] != '1' && data[1] != '2')"))
            ws(telemetry, "publish", public, issuer)
        assert ws(b, "search", "telemetry").splitlines()[0].startswith("telemetry@2.0.0")
        before = len(requests)
        ws(restored, "restore")
        assert len(requests) == before + 2
        assert all(not x.endswith(".index") for x in requests[before:])
        assert (restored / lock.name).read_bytes() == previous
        ws(restored, "build", *ALLOW)
        assert expect(restored) == baseline
        # A new relay asks for 2.x; A keeps its exact 1.0.0 pin at first.
        relay_manifest = relay / "thorn.toml"
        relay_base = relay_manifest.read_text()
        write(relay_manifest, relay_base.replace("1.0.0", "1.1.0", 1).replace("^1.0.0", "^2.0.0"))
        ws(relay, "publish", public, issuer_b)
        write(relay_manifest, relay_base)
        # Numeric ordering and backtracking: prefer newest relay, but
        # reject it once the second member asks for telemetry 1.x.
        c = root / "restricted"
        shutil.copytree(a / "display", c / "display", ignore=shutil.ignore_patterns("target"))
        shutil.copytree(b / "summary", c / "summary", ignore=shutil.ignore_patterns("target"))
        write(c / "thorn.workspace", (a / "thorn.workspace").read_text() + "member summary\n")
        direct = c / "display/thorn.toml"
        write(direct, direct.read_text().replace("=1.0.0", "^1.0.0"))
        pinned = ws(c, "update")
        assert "release relay 1.0.0 " in pinned and "release telemetry 1.10.0 " in pinned
        ws(c, "build", *ALLOW)
        expect(c, True)
        # Explicitly incompatible direct vs transitive constraints.
        write(direct, direct.read_text().replace("^1.0.0", "=1.1.0"))
        before = (c / lock.name).read_bytes()
        ws(c, "update", fail="relay requires telemetry ^2.0.0; summary requires telemetry ^1.0.0")
        assert (c / lock.name).read_bytes() == before
        ws(c, "build", *ALLOW, fail="workspace resolution failed")
        # A compatible relay update introduces a second native adapter.
        # Reject this before switching locks; the old graph must still build.
        write(direct, direct.read_text().replace("=1.1.0", "^1.0.0"))
        alternate = a / "alternate"
        shutil.copytree(telemetry, alternate)
        write(alternate / "thorn.toml", initial.replace('"telemetry"', '"alternate"'))
        ws(alternate, "publish", public, issuer)
        write(relay_manifest, relay_base.replace("1.0.0", "1.2.0", 1) + 'alternate = "^1.0.0"\n')
        ws(relay, "publish", public, issuer_b)
        write(relay_manifest, relay_base)
        config = c / "thorn.workspace"
        write(config, config.read_text() + f"publisher alternate {pub} {base}\n")
        ws(c, "update", fail="only one library-v1 native release")
        assert (c / lock.name).read_bytes() == before
        ws(c, "build", *ALLOW)
        expect(c, True)
        # Wrong signer, modified index and corrupted archive all fail
        # before replacing a consumer's last good lock.
        write(settings, cfg.replace(pub, pub_b))
        ws(b, "update", fail="publisher key or name mismatch")
        ws(b, "build", *ALLOW, fail="publisher key changed")
        write(settings, cfg)
        index = public / "telemetry.index"
        healthy = index.read_bytes()
        index.write_bytes(healthy.replace(b"1.10.0 ", b"1.11.0 "))
        ws(b, "update", fail="publisher signature verification")
        index.write_bytes(healthy)
        archive = next(line.split()[1] for line in healthy.decode().splitlines() if line.startswith("1.10.0 "))
        source = public / (archive + ".threl")
        original = source.read_bytes()
        source.write_bytes(original + b"!")
        ws(b, "update", fail="SHA-256 mismatch")
        source.write_bytes(original)
        assert lock.read_bytes() == previous
        ws(b, "update")
        current = lock.read_bytes()
        new_id = sha256(current).hexdigest()
        assert b"release telemetry 1.10.0 " in current
        assert (history / (old_id + ".lock")).read_bytes() == previous
        ws(b, "build", *ALLOW)
        upgraded = expect(b, True)
        ws(b, "test", *ALLOW)
        print("verified exact lock restore, conflict/backtracking, upgrade, signer and archive checks")

    # The publisher is now physically stopped. Build in another directory
    # with a clean native cache and no previous executables.
    local["THORN_CACHE"] = str(root / "fresh cache")
    offline = root / "offline"
    shutil.copytree(b, offline, ignore=shutil.ignore_patterns("target"))
    ws(offline, "build", *ALLOW)
    ws(offline, "test", *ALLOW)
    assert expect(offline, True) == upgraded
    ws(b, "update", fail="publisher unavailable")
    assert lock.read_bytes() == current
    rollback_copy = offline / history.name / (old_id + ".lock")
    rollback_copy.write_bytes(previous.replace(b"release telemetry 1.0.0 ", b"release telemetry 1.0.1 "))
    ws(offline, "rollback", old_id, fail="saved lock SHA-256 mismatch")
    assert (offline / lock.name).read_bytes() == current
    rollback_copy.write_bytes(previous)
    ws(offline, "rollback", old_id)
    assert (offline / lock.name).read_bytes() == previous
    ws(offline, "build", *ALLOW)
    assert expect(offline) == baseline
    ws(offline, "rollback", new_id)
    assert (offline / lock.name).read_bytes() == current
    ws(offline, "build", *ALLOW)
    assert expect(offline, True) == upgraded
    restored_vendor = offline / vendor.name / source.name
    restored_vendor.write_bytes(original + b"!")
    ws(offline, "build", *ALLOW, fail="SHA-256 mismatch")
    restored_vendor.write_bytes(original)
    cmd(offline, thorn, "workspace", "deps", env=dict(local, PATH=""), fail="openssl 3")
    # Ordinary projects and local-only workspaces never need OpenSSL.
    cmd(root, thorn, "new", "plain")
    cmd(root / "plain", thorn, "deps", env=dict(local, PATH=""))
    write(root / "thorn.workspace", "thorn-workspace-v1\nmember plain\n")
    ws(root, "update", env=dict(local, PATH=""))
    ws(root, "deps", env=dict(local, PATH=""))
    ws(root, "build")
    write(root / "plain/thorn.toml", (root / "plain/thorn.toml").read_text() +
          '\n[dependencies]\nplain = "=0.1.0"\n')
    ws(root, "update", fail="cycle")
    # A dependency's private adapter cannot be imported by a consumer.
    write(b / "display/src/main.th", "use native\nprint(native.decode(\"L1:011701\")?)\n")
    ws(b, "build", *ALLOW, fail="native bridge is private")
    print("verified unavailable origin, clean offline outputs, rollback/redo and native opt-in")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thorn", default="thorn")
    args = parser.parse_args()
    thorn = shutil.which(args.thorn)
    if not thorn:
        parser.error("provide a built Thorn compiler via --thorn")
    with tempfile.TemporaryDirectory(prefix="thorn releases ") as tmp:
        exercise(Path(tmp), Path(thorn).resolve())


if __name__ == "__main__":
    main()
