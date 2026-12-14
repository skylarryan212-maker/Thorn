"""Offline trial helpers; use a fresh directory and an unprivileged user."""
import argparse
import os
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
SOCKET = "thorn-http.sock"


def issue(folder):
    """Create throwaway local identities. Private keys stay outside the kit."""
    folder.mkdir(mode=0o700)
    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=folder, check=True, timeout=30,
                       stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    for issuer in ("servers", "clients"):
        openssl("req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
                "-nodes", "-days", "2", "-subj", "/CN=trial-" + issuer,
                "-addext", "basicConstraints=critical,CA:TRUE",
                "-addext", "keyUsage=critical,keyCertSign,cRLSign",
                "-keyout", issuer + ".key", "-out", issuer + ".crt")
    for actor in ("server", "red", "blue", "observer", "ops", "unassigned"):
        kind = "servers" if actor == "server" else "clients"
        purpose = "serverAuth\nsubjectAltName=IP:127.0.0.1" if actor == "server" else "clientAuth"
        (folder / "leaf.ext").write_text("basicConstraints=critical,CA:FALSE\n"
                                          "extendedKeyUsage=" + purpose + "\n")
        openssl("req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
                "-nodes", "-subj", "/CN=" + actor, "-keyout", actor + ".key", "-out", "leaf.csr")
        openssl("x509", "-req", "-in", "leaf.csr", "-days", "1", "-extfile", "leaf.ext",
                "-CA", kind + ".crt", "-CAkey", kind + ".key", "-CAcreateserial",
                "-out", actor + ".crt")
    for item in ("leaf.csr", "leaf.ext", "servers.key", "clients.key"):
        (folder / item).unlink()


def configure(run, pki, port, *, trial_port=None):
    if not 1024 <= port <= 65535:
        raise ValueError("choose an unprivileged port")
    if run.stat().st_uid != os.geteuid() or run.stat().st_mode & 0o777 != 0o700:
        raise ValueError("run directory must be owned and mode 0700")
    sock = str(run / SOCKET)
    for path in (str(pki), sock):
        if not re.fullmatch(r"[-_./a-zA-Z0-9]+", path):
            raise ValueError("use simple, absolute private paths without spaces")
    if len(sock) > 107:
        raise ValueError("socket path exceeds the Linux limit")
    config = (HERE / "proxy.conf.in").read_text()
    upstream = "unix:" + sock if trial_port is None else f"127.0.0.1:{trial_port}"
    config = config.replace("@PKI@", str(pki)).replace("@SOCKET@", upstream).replace("@PORT@", str(port))
    with (run / "nginx.conf").open("x") as f:
        f.write(config)


if __name__ == "__main__":
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("trial-pki").add_argument("directory", type=Path)
    conf = sub.add_parser("configure")
    conf.add_argument("run", type=Path)
    conf.add_argument("pki", type=Path)
    conf.add_argument("port", type=int)
    args = parser.parse_args()
    if args.command == "trial-pki":
        issue(args.directory.resolve())
    else:
        configure(args.run.resolve(), args.pki.resolve(), args.port)
