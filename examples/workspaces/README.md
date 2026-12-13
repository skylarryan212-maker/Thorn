# Two repositories, one signed telemetry library

Run this from the root of a clean checkout on Linux x86-64:

```sh
cargo build --locked -p thorn
THORN_CC=gcc python3 examples/workspaces/verify.py --thorn target/debug/thorn
```

Python 3.10+, Git, curl with TLS and OpenSSL 3 with Ed25519 must be on PATH.
The replay creates two **temporary local Git repositories**, throws away its
test keys and uses a server bound to loopback only. No account, public
package, global configuration change, or external publisher is required.

- **Timing** stages the [Phase 14 telemetry library](../telemetry), including
  its private C packet decoder, as version 1.0.0.
- **Client** has [two apps and an editable relay library](client). The report
  app uses `telemetry` directly. The display uses `relay`, which uses
  `telemetry`. Client publishes its own versioned `relay` under a different
  key. Timing checks that an isolated display can consume both signed
  releases through a transitive dependency.
- The test stages 1.9.0, 1.10.0 and 2.0.0 in the temporary Timing repo.
  Only 1.10.0 and later also understand an L2 prefix. Client's `^1.0.0`
  constraints select 1.10.0. Its original lock still restores the old
  decoder even after all three newer releases exist.

For the L1 packet `L1:011701011CC3011170`, the display prints `70000`
and the report prints `{"laps":3,"best_ms":70000,"mean_ms":71441}`.
For the same lap times with an L2 prefix, the old decoder returns `0` and
`invalid` through the two applications; the newer one returns the L1
results. The replay shuts the publisher down, builds in a new location
with no previous executables or compiler cache, and checks the outputs
again before and after rollback and redo.

## Try just the local commands

From the checkout root with the same prerequisites, in Bash:

```bash
export PATH="$PWD/target/debug:$PATH"
work=$(mktemp -d)
cp -R examples/telemetry "$work/timing"
cp -R examples/workspaces/client "$work/client"
cd "$work"
openssl genpkey -algorithm Ed25519 -out trial.pem
(cd timing && thorn workspace publish ../releases ../trial.pem)
# Derive the trusted public key from the disposable local signer, not from
# unsigned downloads. Do not put a private key in source or release files.
pub=$(openssl pkey -in trial.pem -pubout -outform DER | python3 -c 'import sys; print(sys.stdin.buffer.read()[-32:].hex())')
cd client
sed "s/REPLACE_WITH_PUBLISHER_PUBLIC_KEY/$pub/" initialize > thorn.workspace
thorn workspace search telemetry
thorn workspace update
thorn workspace deps
thorn workspace inspect telemetry ../review
```

Review `../review`, including `native/bridge.c` and `native/lapdecode.h`.
Only after deciding to trust that code:

```bash
thorn workspace build --allow-native telemetry
thorn workspace test --allow-native telemetry
./display/target/display
./summary/target/summary
```

Keep the trial key private and dispose of the temporary trial directory
when done. Use the [project guide](../../docs/projects.md#release-workspaces)
for the trust model, exact restore, and rollback commands.
